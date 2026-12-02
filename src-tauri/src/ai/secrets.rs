//! Where the RemNote token lives: the OS keychain, never SQLite, logs or exports.

#[cfg(test)]
use std::collections::HashMap;
#[cfg(test)]
use std::sync::Mutex;

use crate::error::{AppError, AppResult};

const SERVICE: &str = "gabaritei";
const REMNOTE_TOKEN: &str = "remnote-token";
const CHATGPT_LOGIN: &str = "chatgpt-login";
/// Windows Credential Manager refuses values over 2560 bytes (1280 UTF-16 units), and a ChatGPT
/// sign-in is bigger than that, so it is stored in parts of this many characters.
const CHATGPT_LOGIN_PART_CHARS: usize = 500;

/// A place to keep secrets. The app uses the OS keychain; tests use memory.
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> AppResult<Option<String>>;
    fn set(&self, name: &str, value: &str) -> AppResult<()>;
    fn delete(&self, name: &str) -> AppResult<()>;
}

fn keychain_error(error: &keyring::Error) -> AppError {
    AppError::Invalid(format!(
        "Não foi possível acessar o chaveiro do sistema para guardar o token ({error})."
    ))
}

/// The operating system's credential store (Windows Credential Manager, macOS Keychain).
pub struct Keychain;

impl SecretStore for Keychain {
    fn get(&self, name: &str) -> AppResult<Option<String>> {
        let entry = keyring::Entry::new(SERVICE, name).map_err(|e| keychain_error(&e))?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(keychain_error(&error)),
        }
    }

    fn set(&self, name: &str, value: &str) -> AppResult<()> {
        keyring::Entry::new(SERVICE, name)
            .and_then(|entry| entry.set_password(value))
            .map_err(|e| keychain_error(&e))
    }

    fn delete(&self, name: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(SERVICE, name).map_err(|e| keychain_error(&e))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(keychain_error(&error)),
        }
    }
}

/// An in-memory store for tests.
#[cfg(test)]
#[derive(Default)]
struct MemorySecrets(Mutex<HashMap<String, String>>);

#[cfg(test)]
impl SecretStore for MemorySecrets {
    fn get(&self, name: &str) -> AppResult<Option<String>> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }

    fn set(&self, name: &str, value: &str) -> AppResult<()> {
        self.0
            .lock()
            .unwrap()
            .insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, name: &str) -> AppResult<()> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

/// Tauri-managed handle to the secret store.
pub struct Secrets(pub Box<dyn SecretStore>);

impl Secrets {
    pub fn keychain() -> Self {
        Self(Box::new(Keychain))
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        Self(Box::<MemorySecrets>::default())
    }

    pub fn remnote_token(&self) -> AppResult<Option<String>> {
        self.0.get(REMNOTE_TOKEN)
    }

    /// Saves or clears the token and returns whether it is stored.
    pub fn set_remnote_token(&self, token: Option<&str>) -> AppResult<bool> {
        match token.map(str::trim).filter(|t| !t.is_empty()) {
            Some(token) => self.0.set(REMNOTE_TOKEN, token),
            None => self.0.delete(REMNOTE_TOKEN),
        }?;
        Ok(self.remnote_token()?.is_some())
    }

    /// The ChatGPT sign-in (tokens as JSON), kept by [`super::pi_auth`]. The entry named
    /// `chatgpt-login` holds the number of parts; part `n` is `chatgpt-login-n`.
    pub(super) fn chatgpt_login(&self) -> AppResult<Option<String>> {
        let Some(count) = self.0.get(CHATGPT_LOGIN)? else {
            return Ok(None);
        };
        let Ok(count) = count.parse::<usize>() else {
            return Ok(None);
        };
        let mut json = String::new();
        for index in 0..count {
            match self.0.get(&chatgpt_login_part(index))? {
                Some(part) => json.push_str(&part),
                None => return Ok(None),
            }
        }
        Ok(Some(json))
    }

    pub(super) fn set_chatgpt_login(&self, json: &str) -> AppResult<()> {
        self.clear_chatgpt_login()?;
        let chars: Vec<char> = json.chars().collect();
        let parts: Vec<String> = chars
            .chunks(CHATGPT_LOGIN_PART_CHARS)
            .map(|part| part.iter().collect())
            .collect();
        for (index, part) in parts.iter().enumerate() {
            self.0.set(&chatgpt_login_part(index), part)?;
        }
        self.0.set(CHATGPT_LOGIN, &parts.len().to_string())
    }

    pub(super) fn clear_chatgpt_login(&self) -> AppResult<()> {
        let count = self
            .0
            .get(CHATGPT_LOGIN)?
            .and_then(|count| count.parse::<usize>().ok())
            .unwrap_or(0);
        for index in 0..count {
            self.0.delete(&chatgpt_login_part(index))?;
        }
        self.0.delete(CHATGPT_LOGIN)
    }
}

fn chatgpt_login_part(index: usize) -> String {
    format!("{CHATGPT_LOGIN}-{index}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store that refuses values Windows Credential Manager would refuse.
    #[derive(Default)]
    struct LimitedSecrets(MemorySecrets);

    impl SecretStore for LimitedSecrets {
        fn get(&self, name: &str) -> AppResult<Option<String>> {
            self.0.get(name)
        }

        fn set(&self, name: &str, value: &str) -> AppResult<()> {
            if value.encode_utf16().count() * 2 > 2560 {
                return Err(AppError::Invalid("value too big".into()));
            }
            self.0.set(name, value)
        }

        fn delete(&self, name: &str) -> AppResult<()> {
            self.0.delete(name)
        }
    }

    #[test]
    fn a_large_chatgpt_login_fits_a_store_with_a_value_limit() {
        let secrets = Secrets(Box::<LimitedSecrets>::default());
        let json = "é".repeat(4000);

        secrets.set_chatgpt_login(&json).unwrap();

        assert_eq!(secrets.chatgpt_login().unwrap(), Some(json));
    }

    #[test]
    fn clearing_the_chatgpt_login_removes_every_part() {
        let secrets = Secrets(Box::<LimitedSecrets>::default());
        secrets.set_chatgpt_login(&"x".repeat(4000)).unwrap();
        secrets.set_chatgpt_login("short").unwrap();

        secrets.clear_chatgpt_login().unwrap();

        assert_eq!(secrets.chatgpt_login().unwrap(), None);
        assert_eq!(secrets.0.get("chatgpt-login-1").unwrap(), None);
    }
}
