//! ChatGPT sign-in for Pi: the app's own OAuth (authorization code with PKCE and a loopback
//! redirect), as owner-approved in AGENTS.md rule 2 and spec §6. The tokens live in the OS
//! keychain through [`Secrets`], never in SQLite, logs, exports or backups.
//!
//! Refreshing the access token comes with the task that first calls the API.
//!
//! The browser is opened through a closure and the token endpoint sits behind a trait, so tests
//! run the whole flow without a network or a browser.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use super::secrets::Secrets;
use crate::error::{AppError, AppResult};

const AUTHORIZE_URL: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN_URL: &str = "https://auth.openai.com/api/accounts/oauth/token";
const ISSUER: &str = "https://auth.openai.com";
const RESOURCE: &str = "https://api.openai.com/v1";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// The authorization server registers a client for us and returns its id on the redirect.
const DYNAMIC_CLIENT_ID: &str = "dynamic_agent_client";
const AGENT_NAME_HINT: &str = "Gabaritei";
const CALLBACK_PATH: &str = "/auth/callback";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(180);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const REQUEST_READ_TIMEOUT: Duration = Duration::from_secs(5);
const TOKEN_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// What the app keeps after a sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredLogin {
    client_id: String,
    access_token: String,
    refresh_token: String,
    /// Unix seconds.
    expires_at: i64,
}

/// Posts a form to the token endpoint and returns the JSON reply.
pub trait TokenEndpoint {
    fn post_form(&self, fields: &[(&str, &str)]) -> AppResult<serde_json::Value>;
}

/// The real token endpoint.
pub struct HttpTokenEndpoint;

impl TokenEndpoint for HttpTokenEndpoint {
    fn post_form(&self, fields: &[(&str, &str)]) -> AppResult<serde_json::Value> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TOKEN_REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .into();
        let mut reply = agent
            .post(TOKEN_URL)
            .header("accept", "application/json")
            .send_form(fields.iter().copied())
            .map_err(|_| sign_in_failed("não foi possível falar com a OpenAI"))?;
        if !reply.status().is_success() {
            return Err(sign_in_failed("a OpenAI recusou o login"));
        }
        let body = reply
            .body_mut()
            .read_to_string()
            .map_err(|_| sign_in_failed("resposta inesperada da OpenAI"))?;
        serde_json::from_str(&body).map_err(|_| sign_in_failed("resposta inesperada da OpenAI"))
    }
}

/// Runs the sign-in: opens the browser, waits for the redirect, exchanges the code and saves
/// the tokens. Returns once signed in, cancelled (`cancel` set) or timed out.
pub fn login(
    secrets: &Secrets,
    endpoint: &dyn TokenEndpoint,
    open_url: &dyn Fn(&str) -> AppResult<()>,
    cancel: &AtomicBool,
    now: i64,
) -> AppResult<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
        .map_err(|_| sign_in_failed("não foi possível abrir a porta local"))?;
    let port = listener
        .local_addr()
        .map_err(|_| sign_in_failed("porta local"))?
        .port();
    let attempt = LoginAttempt::new(format!("http://127.0.0.1:{port}{CALLBACK_PATH}"));

    open_url(&attempt.authorize_url())?;
    let redirect = wait_for_redirect(&listener, &attempt, cancel)?;
    let login = attempt.exchange(endpoint, &redirect, now)?;
    secrets.set_chatgpt_login(&to_json(&login)?)
}

/// Allows one sign-in at a time and lets the UI cancel the one that is waiting.
#[derive(Default)]
pub struct LoginControl {
    running: AtomicBool,
    cancel: AtomicBool,
}

impl LoginControl {
    /// Runs `sign_in` unless another sign-in is waiting; it gets the cancel flag to poll.
    pub fn run(&self, sign_in: impl FnOnce(&AtomicBool) -> AppResult<()>) -> AppResult<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(AppError::Invalid(
                "Já existe um login do ChatGPT em andamento.".into(),
            ));
        }
        let _running = RunningGuard(&self.running);
        self.cancel.store(false, Ordering::SeqCst);
        sign_in(&self.cancel)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Marks the sign-in as finished even when it panics.
struct RunningGuard<'a>(&'a AtomicBool);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Forgets the sign-in on this computer. Tokens are not revoked remotely.
pub fn logout(secrets: &Secrets) -> AppResult<()> {
    secrets.clear_chatgpt_login()
}

/// An unreadable stored login counts as logged out and is cleared, so the user can sign in again.
pub fn is_logged_in(secrets: &Secrets) -> AppResult<bool> {
    match stored_login(secrets) {
        Ok(login) => Ok(login.is_some()),
        Err(_) => secrets.clear_chatgpt_login().map(|()| false),
    }
}

struct LoginAttempt {
    redirect_uri: String,
    verifier: String,
    state: String,
    nonce: String,
    host_id: String,
}

impl LoginAttempt {
    fn new(redirect_uri: String) -> Self {
        Self {
            redirect_uri,
            verifier: random_token(),
            state: random_token(),
            nonce: random_token(),
            host_id: format!("urn:uuid:{}", uuid_v4()),
        }
    }

    fn authorize_url(&self) -> String {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let mut url = Url::parse(AUTHORIZE_URL).expect("the authorize URL is a constant");
        url.query_pairs_mut()
            .append_pair("client_id", DYNAMIC_CLIENT_ID)
            .append_pair("agent_name_hint", AGENT_NAME_HINT)
            .append_pair("ext_agent_host_id", &self.host_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", SCOPES)
            .append_pair("resource", RESOURCE)
            .append_pair("state", &self.state)
            .append_pair("nonce", &self.nonce)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge);
        url.into()
    }

    fn exchange(
        &self,
        endpoint: &dyn TokenEndpoint,
        redirect: &Redirect,
        now: i64,
    ) -> AppResult<StoredLogin> {
        let reply = endpoint.post_form(&[
            ("grant_type", "authorization_code"),
            ("client_id", &redirect.client_id),
            ("code", &redirect.code),
            ("code_verifier", &self.verifier),
            ("redirect_uri", &self.redirect_uri),
            ("resource", RESOURCE),
        ])?;
        let id_token = text(&reply, "id_token").ok_or_else(|| sign_in_failed("sem id_token"))?;
        self.check_id_token(id_token, &redirect.client_id)?;
        tokens_from_reply(&redirect.client_id, &reply, now)
    }

    /// The id token came straight from the token endpoint over TLS, so its signature is not
    /// checked (OpenID Connect Core §3.1.3.7); its claims still must match this attempt.
    fn check_id_token(&self, id_token: &str, client_id: &str) -> AppResult<()> {
        let claims = id_token
            .split('.')
            .nth(1)
            .and_then(|payload| URL_SAFE_NO_PAD.decode(payload).ok())
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .ok_or_else(|| sign_in_failed("id_token inválido"))?;
        let audience_matches = match &claims["aud"] {
            serde_json::Value::String(aud) => aud == client_id,
            serde_json::Value::Array(auds) => auds.iter().any(|aud| aud == client_id),
            _ => false,
        };
        let valid =
            claims["iss"] == ISSUER && claims["nonce"] == self.nonce.as_str() && audience_matches;
        if valid {
            Ok(())
        } else {
            Err(sign_in_failed("não foi possível verificar a identidade"))
        }
    }
}

struct Redirect {
    code: String,
    client_id: String,
}

/// Accepts connections until one carries a valid redirect. Requests with a wrong state or path
/// get a 4xx and are ignored, so a stray local request can't end the sign-in.
fn wait_for_redirect(
    listener: &TcpListener,
    attempt: &LoginAttempt,
    cancel: &AtomicBool,
) -> AppResult<Redirect> {
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Invalid("Login cancelado.".into()));
        }
        if Instant::now() >= deadline {
            return Err(AppError::Invalid(
                "O login demorou demais. Tente novamente.".into(),
            ));
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(redirect) = read_redirect(stream, attempt)? {
                    return Ok(redirect);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(_) => return Err(sign_in_failed("porta local")),
        }
    }
}

/// `Ok(None)` for a request that is not this attempt's redirect.
fn read_redirect(mut stream: TcpStream, attempt: &LoginAttempt) -> AppResult<Option<Redirect>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(REQUEST_READ_TIMEOUT));
    let mut buffer = [0u8; 4096];
    let read = stream.read(&mut buffer).unwrap_or(0);
    let request = String::from_utf8_lossy(&buffer[..read]);
    let mut first_line = request
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let (method, target) = (first_line.next(), first_line.next());
    let url = match (method, target) {
        (Some("GET"), Some(target)) => Url::parse(&format!("http://127.0.0.1{target}")).ok(),
        _ => None,
    };
    let Some(url) = url.filter(|url| url.path() == CALLBACK_PATH) else {
        respond(&mut stream, "404 Not Found", "");
        return Ok(None);
    };
    let query = |name: &str| {
        let mut values = url.query_pairs().filter(|(key, _)| key == name);
        let first = values.next().map(|(_, value)| value.into_owned());
        // A repeated parameter is ambiguous: refuse it.
        if values.next().is_some() { None } else { first }
    };
    if query("state").as_deref() != Some(attempt.state.as_str()) {
        respond(
            &mut stream,
            "400 Bad Request",
            "Não foi possível verificar o login.",
        );
        return Ok(None);
    }
    respond(
        &mut stream,
        "200 OK",
        "Volte ao Gabaritei para ver o resultado do login. Você pode fechar esta aba.",
    );
    if let Some(error) = query("error") {
        let message = if error == "access_denied" {
            "Login cancelado."
        } else {
            "A OpenAI recusou o login."
        };
        return Err(AppError::Invalid(message.into()));
    }
    let client_id = query("client_id")
        .filter(|id| id != DYNAMIC_CLIENT_ID && !id.is_empty() && id.len() <= 512);
    match (query("code").filter(|code| !code.is_empty()), client_id) {
        (Some(code), Some(client_id)) => Ok(Some(Redirect { code, client_id })),
        _ => Err(sign_in_failed("redirecionamento incompleto")),
    }
}

fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
}

fn tokens_from_reply(
    client_id: &str,
    reply: &serde_json::Value,
    now: i64,
) -> AppResult<StoredLogin> {
    let access_token = text(reply, "access_token").filter(|token| !token.starts_with("sk-"));
    let refresh_token = text(reply, "refresh_token");
    let lifetime = reply["expires_in"].as_i64().filter(|seconds| *seconds > 0);
    let granted_scopes = text(reply, "scope").unwrap_or_default();
    let has_every_scope = SCOPES
        .split(' ')
        .all(|scope| granted_scopes.split(' ').any(|granted| granted == scope));
    match (access_token, refresh_token, lifetime) {
        (Some(access), Some(refresh), Some(lifetime)) if has_every_scope => Ok(StoredLogin {
            client_id: client_id.to_owned(),
            access_token: access.to_owned(),
            refresh_token: refresh.to_owned(),
            expires_at: now + lifetime,
        }),
        _ => Err(sign_in_failed(
            "a conta não liberou o uso do plano do ChatGPT",
        )),
    }
}

fn text<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value[key].as_str().filter(|text| !text.is_empty())
}

fn stored_login(secrets: &Secrets) -> AppResult<Option<StoredLogin>> {
    let Some(json) = secrets.chatgpt_login()? else {
        return Ok(None);
    };
    serde_json::from_str(&json).map(Some).map_err(|_| {
        AppError::Invalid("O login do ChatGPT guardado está corrompido. Entre de novo.".into())
    })
}

fn to_json(login: &StoredLogin) -> AppResult<String> {
    serde_json::to_string(login).map_err(|error| AppError::Internal(error.to_string()))
}

fn sign_in_failed(reason: &str) -> AppError {
    AppError::Invalid(format!("Não foi possível entrar com o ChatGPT: {reason}."))
}

fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn uuid_v4() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A token endpoint that records the forms it receives. After a sign-in starts it answers
    /// with an id token carrying that attempt's nonce, as the real server would.
    #[derive(Default)]
    struct FakeEndpoint {
        nonce: RefCell<String>,
        requests: RefCell<Vec<Vec<(String, String)>>>,
    }

    impl FakeEndpoint {
        fn field(&self, request: usize, name: &str) -> Option<String> {
            self.requests.borrow()[request]
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    impl TokenEndpoint for FakeEndpoint {
        fn post_form(&self, fields: &[(&str, &str)]) -> AppResult<serde_json::Value> {
            let owned = fields
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            self.requests.borrow_mut().push(owned);
            Ok(token_reply(&id_token(&self.nonce.borrow(), "client-1")))
        }
    }

    fn id_token(nonce: &str, client_id: &str) -> String {
        let claims = serde_json::json!({ "iss": ISSUER, "aud": client_id, "nonce": nonce });
        format!("h.{}.s", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    fn token_reply(id_token: &str) -> serde_json::Value {
        serde_json::json!({
            "access_token": "access-1",
            "refresh_token": "refresh-1",
            "id_token": id_token,
            "expires_in": 3600,
            "scope": SCOPES,
        })
    }

    fn query_of(url: &str, name: &str) -> String {
        Url::parse(url)
            .unwrap()
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
            .unwrap()
    }

    /// Plays the browser: requests the redirect URI with `query`; returns the status line.
    fn visit(redirect_uri: &str, query: &str) -> String {
        let url = Url::parse(redirect_uri).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", url.port().unwrap())).unwrap();
        write!(
            stream,
            "GET {}?{query} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            url.path()
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply.lines().next().unwrap_or_default().to_owned()
    }

    /// Signs in with a browser that first sends `stray_query` (if any), then the real redirect.
    /// The browser runs on its own thread: `open_url` returns before the server accepts.
    fn run_login(
        endpoint: &FakeEndpoint,
        secrets: &Secrets,
        stray_query: Option<&str>,
    ) -> (AppResult<()>, Vec<String>) {
        let browser = RefCell::new(None);
        let open = |url: &str| {
            *endpoint.nonce.borrow_mut() = query_of(url, "nonce");
            let redirect_uri = query_of(url, "redirect_uri");
            let state = query_of(url, "state");
            let mut queries: Vec<String> = stray_query.map(str::to_owned).into_iter().collect();
            queries.push(format!("code=code-1&client_id=client-1&state={state}"));
            *browser.borrow_mut() = Some(std::thread::spawn(move || {
                queries
                    .iter()
                    .map(|query| visit(&redirect_uri, query))
                    .collect::<Vec<_>>()
            }));
            Ok(())
        };
        let outcome = login(secrets, endpoint, &open, &AtomicBool::new(false), 1_000);
        let statuses = browser.take().unwrap().join().unwrap();
        (outcome, statuses)
    }

    fn saved_login(secrets: &Secrets) -> StoredLogin {
        stored_login(secrets).unwrap().unwrap()
    }

    #[test]
    fn authorize_url_carries_pkce_and_the_loopback_redirect() {
        let attempt = LoginAttempt::new("http://127.0.0.1:5555/auth/callback".into());
        let url = attempt.authorize_url();
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(attempt.verifier.as_bytes()));
        assert_eq!(query_of(&url, "code_challenge"), challenge);
        assert_eq!(query_of(&url, "code_challenge_method"), "S256");
        assert_eq!(
            query_of(&url, "redirect_uri"),
            "http://127.0.0.1:5555/auth/callback"
        );
        assert_eq!(query_of(&url, "state"), attempt.state);
        assert_eq!(query_of(&url, "scope"), SCOPES);
    }

    #[test]
    fn login_exchanges_the_code_and_saves_the_tokens() {
        let secrets = Secrets::memory();
        let endpoint = FakeEndpoint::default();

        let (outcome, statuses) = run_login(&endpoint, &secrets, None);

        outcome.unwrap();
        assert_eq!(statuses, ["HTTP/1.1 200 OK"]);
        assert_eq!(
            endpoint.field(0, "grant_type").as_deref(),
            Some("authorization_code")
        );
        assert_eq!(endpoint.field(0, "code").as_deref(), Some("code-1"));
        assert_eq!(endpoint.field(0, "client_id").as_deref(), Some("client-1"));
        assert!(endpoint.field(0, "code_verifier").is_some());
        assert_eq!(
            saved_login(&secrets),
            StoredLogin {
                client_id: "client-1".into(),
                access_token: "access-1".into(),
                refresh_token: "refresh-1".into(),
                expires_at: 4_600,
            }
        );
    }

    #[test]
    fn a_redirect_with_the_wrong_state_is_ignored() {
        let secrets = Secrets::memory();
        let endpoint = FakeEndpoint::default();

        let (outcome, statuses) = run_login(
            &endpoint,
            &secrets,
            Some("code=evil&client_id=x&state=wrong"),
        );

        outcome.unwrap();
        assert_eq!(statuses, ["HTTP/1.1 400 Bad Request", "HTTP/1.1 200 OK"]);
        assert_eq!(endpoint.requests.borrow().len(), 1);
        assert_eq!(saved_login(&secrets).client_id, "client-1");
    }

    #[test]
    fn an_id_token_for_another_attempt_is_rejected() {
        let attempt = LoginAttempt::new("http://127.0.0.1:1/auth/callback".into());
        let foreign = id_token("someone-elses-nonce", "client-1");
        assert!(attempt.check_id_token(&foreign, "client-1").is_err());
    }

    #[test]
    fn tokens_without_the_plan_scope_are_rejected() {
        let mut limited = token_reply("x");
        limited["scope"] = "openid profile".into();
        assert!(tokens_from_reply("client-1", &limited, 0).is_err());
    }

    #[test]
    fn an_api_key_is_never_accepted_as_an_access_token() {
        let mut key = token_reply("x");
        key["access_token"] = "sk-123".into();
        assert!(tokens_from_reply("client-1", &key, 0).is_err());
    }

    #[test]
    fn login_stops_when_cancelled() {
        let secrets = Secrets::memory();
        let cancel = AtomicBool::new(true);

        let outcome = login(&secrets, &FakeEndpoint::default(), &|_| Ok(()), &cancel, 0);

        assert_eq!(outcome.unwrap_err().to_string(), "Login cancelado.");
        assert!(!is_logged_in(&secrets).unwrap());
    }

    #[test]
    fn a_second_sign_in_is_refused_while_one_is_waiting() {
        let control = LoginControl::default();
        let outcome = control.run(|_| control.run(|_| Ok(())));
        assert_eq!(
            outcome.unwrap_err().to_string(),
            "Já existe um login do ChatGPT em andamento."
        );
        assert!(control.run(|_| Ok(())).is_ok());
    }

    #[test]
    fn cancel_reaches_the_waiting_sign_in() {
        let control = LoginControl::default();
        let seen = control.run(|cancel| {
            control.cancel();
            assert!(cancel.load(Ordering::SeqCst));
            Ok(())
        });
        assert!(seen.is_ok());
    }

    #[test]
    fn a_panicking_sign_in_does_not_block_the_next() {
        let control = LoginControl::default();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = control.run(|_| panic!("boom"));
        }));
        assert!(panicked.is_err());
        assert!(control.run(|_| Ok(())).is_ok());
    }

    #[test]
    fn a_corrupted_login_counts_as_logged_out_and_is_cleared() {
        let secrets = Secrets::memory();
        secrets.set_chatgpt_login("not json").unwrap();

        assert!(!is_logged_in(&secrets).unwrap());
        assert_eq!(secrets.chatgpt_login().unwrap(), None);
    }

    #[test]
    fn logout_forgets_the_login() {
        let secrets = Secrets::memory();
        secrets.set_chatgpt_login("{}").unwrap();

        logout(&secrets).unwrap();

        assert!(!is_logged_in(&secrets).unwrap());
    }
}
