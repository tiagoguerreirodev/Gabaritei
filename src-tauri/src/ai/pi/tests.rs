use super::*;
use crate::ai::agent::Agent;
use crate::ai::agent::Effort;

fn schema() -> Value {
    json!({ "type": "object", "properties": { "answer": { "type": "string" } } })
}

fn pi_spec(cli: PathBuf) -> JobSpec {
    let mut spec = JobSpec::new(Agent::Pi, cli, "modelo-x".into(), Effort::Xhigh, schema())
        .with_input("instruções".into(), "pergunta".into())
        .with_agent_dir(PathBuf::from("/dados/pi-agent"));
    spec.timeout = std::time::Duration::from_secs(20);
    spec
}

fn remnote() -> RemNoteAccess {
    RemNoteAccess {
        url: "http://127.0.0.1:7788/mcp".into(),
        token: "TOKEN-SECRETO".into(),
        tools: vec!["search_docs".into(), "create_note".into()],
    }
}

fn plan_of(spec: &JobSpec) -> Plan {
    let work = Workdir::prepare(spec).unwrap();
    plan(spec, &work).unwrap()
}

fn args_of(plan: &Plan) -> Vec<String> {
    plan.args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn value_after<'a>(args: &'a [String], flag: &str) -> &'a str {
    let index = args.iter().position(|arg| arg == flag).unwrap();
    &args[index + 1]
}

#[test]
fn pi_plan_is_read_only() {
    let args = args_of(&plan_of(&pi_spec("pi".into())));

    let tools: Vec<&str> = value_after(&args, "--tools").split(',').collect();

    assert_eq!(tools, ["read", "grep", "find", "ls"]);
    for tool in ["bash", "edit", "write"] {
        assert!(!args.iter().any(|arg| arg.contains(tool)));
    }
}

#[test]
fn pi_plan_uses_the_app_agent_dir_and_the_chatgpt_provider() {
    let plan = plan_of(&pi_spec("pi".into()));
    let args = args_of(&plan);

    assert_eq!(value_after(&args, "--provider"), "openai-codex");
    assert_eq!(value_after(&args, "--model"), "modelo-x");
    assert_eq!(value_after(&args, "--thinking"), "xhigh");
    assert_eq!(
        plan.env,
        [(AGENT_DIR_ENV.to_owned(), "/dados/pi-agent".to_owned())]
    );
}

#[test]
fn pi_plan_without_an_agent_dir_is_refused() {
    let mut spec = pi_spec("pi".into());
    spec.agent_dir = None;
    let work = Workdir::prepare(&spec).unwrap();

    assert!(matches!(plan(&spec, &work), Err(RunError::Spawn(_))));
}

#[test]
fn pi_plan_without_web_disables_web_search() {
    let args = args_of(&plan_of(&pi_spec("pi".into())));

    assert_eq!(
        value_after(&args, "--exclude-tools"),
        "web_search,url_context"
    );
    assert!(!value_after(&args, "--tools").contains("web_search"));
}

#[test]
fn pi_plan_with_web_allows_web_search() {
    let spec = pi_spec("pi".into()).with_sources(Vec::new(), true, None);
    let args = args_of(&plan_of(&spec));

    assert!(value_after(&args, "--tools").ends_with("web_search,url_context"));
    assert!(!args.contains(&"--exclude-tools".to_owned()));
}

#[test]
fn pi_plan_without_remnote_turns_mcp_off() {
    let args = args_of(&plan_of(&pi_spec("pi".into())));

    assert!(args.contains(&"--no-mcp".to_owned()));
    assert!(!args.contains(&"--approve".to_owned()));
}

#[test]
fn pi_plan_with_remnote_passes_the_token_only_in_env() {
    let spec = pi_spec("pi".into()).with_sources(Vec::new(), false, Some(remnote()));
    let work = Workdir::prepare(&spec).unwrap();

    let plan = plan(&spec, &work).unwrap();
    let args = args_of(&plan);

    assert!(
        plan.env
            .contains(&(TOKEN_ENV.to_owned(), "TOKEN-SECRETO".to_owned()))
    );
    assert!(!args.iter().any(|arg| arg.contains("TOKEN-SECRETO")));
    let config = std::fs::read_to_string(work.path().join(MCP_CONFIG_PATH)).unwrap();
    assert!(!config.contains("TOKEN-SECRETO"));
    assert!(config.contains("Bearer ${REMNOTE_TOKEN}"));
}

#[test]
fn pi_plan_with_remnote_reaches_only_the_read_only_tools() {
    let spec = pi_spec("pi".into()).with_sources(Vec::new(), false, Some(remnote()));
    let work = Workdir::prepare(&spec).unwrap();

    let args = args_of(&plan(&spec, &work).unwrap());

    assert_eq!(
        value_after(&args, "--tools"),
        "read,grep,find,ls,mcp__remnote__search_docs"
    );
    assert!(args.contains(&"--approve".to_owned()));
    let config = std::fs::read_to_string(work.path().join(MCP_CONFIG_PATH)).unwrap();
    assert!(config.contains("search_docs"));
    assert!(!config.contains("create_note"));
}

#[test]
fn pi_plan_asks_for_the_json_output_file() {
    let spec = pi_spec("pi".into());
    let work = Workdir::prepare(&spec).unwrap();

    let args = args_of(&plan(&spec, &work).unwrap());

    assert_eq!(value_after(&args, "--json-schema"), schema().to_string());
    assert_eq!(
        value_after(&args, "--json-output"),
        work.output().to_string_lossy()
    );
    assert_eq!(value_after(&args, "--json-fallback"), "force");
}

#[test]
fn pi_progress_never_carries_model_text() {
    let mut parser = PiParser::default();
    let lines = [
        r#"{"type":"agent_start"}"#,
        r#"{"type":"message_update","assistantMessageEvent":{"type":"thinking_delta","delta":"SEGREDO"}}"#,
        r#"{"type":"message_update","assistantMessageEvent":{"type":"text_delta","delta":"SEGREDO"}}"#,
        r#"{"type":"tool_execution_start","toolName":"read","args":{"path":"SEGREDO"}}"#,
        r#"{"type":"tool_execution_start","toolName":"web_search","args":{"query":"SEGREDO"}}"#,
        r#"{"type":"tool_execution_start","toolName":"mcp__remnote__search_docs","args":{}}"#,
    ];

    let labels: Vec<String> = lines
        .iter()
        .filter_map(|line| parser.feed(line))
        .map(|progress| progress.label)
        .collect();

    assert_eq!(
        labels,
        [
            "Iniciando…",
            "Raciocinando…",
            "Redigindo a resposta…",
            "Lendo as fontes…",
            "Pesquisando na web…",
            "Consultando o RemNote…",
        ]
    );
}

#[test]
fn pi_parser_adds_up_the_cost_of_assistant_messages() {
    let mut parser = PiParser::default();
    let message = |cost: f64| {
        format!(
            r#"{{"type":"message_end","message":{{"role":"assistant","stopReason":"stop","usage":{{"cost":{{"total":{cost}}}}}}}}}"#
        )
    };
    parser.feed(&message(0.25));
    parser.feed(&message(0.5));
    parser.feed(r#"{"type":"message_end","message":{"role":"user"}}"#);

    let spec = pi_spec("pi".into());
    let work = Workdir::prepare(&spec).unwrap();
    std::fs::write(work.output(), r#"{"answer":"ok"}"#).unwrap();

    assert_eq!(
        parser.finish(&work).unwrap(),
        (json!({"answer": "ok"}), Some(0.75))
    );
}

#[test]
fn pi_parser_reports_the_failure_of_an_assistant_message() {
    let mut parser = PiParser::default();
    parser.feed(
        r#"{"type":"message_end","message":{"role":"assistant","stopReason":"error","errorMessage":"429 rate limit"}}"#,
    );

    assert_eq!(parser.error_text().as_deref(), Some("429 rate limit"));
}

#[cfg(unix)]
mod fake_cli {
    use super::*;
    use crate::ai::runner::tests::write_script;
    use crate::ai::runner::{CancelToken, run_job};

    /// A fake `pi`: finds `--json-output`, drains stdin and writes the answer there.
    fn fake_pi(dir: &std::path::Path, answer: &str) -> PathBuf {
        write_script(
            dir,
            "pi",
            &format!(
                r#"out=""
while [ $# -gt 0 ]; do case "$1" in --json-output) out="$2"; shift;; esac; shift; done
cat > /dev/null
echo '{{"type":"agent_start"}}'
echo '{{"type":"message_update","assistantMessageEvent":{{"type":"text_delta","delta":"SEGREDO"}}}}'
{answer}
echo '{{"type":"agent_settled","aborted":false}}'"#
            ),
        )
    }

    fn run(spec: &JobSpec) -> Result<crate::ai::JobOutput, RunError> {
        run_job(spec, &CancelToken::new(), &mut |_| {})
    }

    #[test]
    fn pi_run_returns_the_json_output_file() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_pi(dir.path(), r#"echo '{"answer":"pong"}' > "$out""#);

        let output = run(&pi_spec(cli)).unwrap();

        assert_eq!(output.value, json!({"answer": "pong"}));
    }

    #[test]
    fn pi_run_without_output_file_fails_as_bad_format() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_pi(dir.path(), "true");

        let error = run(&pi_spec(cli)).unwrap_err();

        assert!(matches!(error, RunError::InvalidOutput(_)));
    }

    #[test]
    fn pi_not_logged_in_fails_with_the_login_message() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "pi",
            "cat > /dev/null\necho 'No API key found for openai-codex.'\nexit 1",
        );

        let error = run(&pi_spec(cli)).unwrap_err();

        assert_eq!(error, RunError::NotLoggedIn);
    }

    #[test]
    fn pi_run_gets_the_instructions_and_prompt_on_stdin_and_the_agent_dir_in_env() {
        let dir = tempfile::tempdir().unwrap();
        let record = dir.path().join("gravado");
        let cli = write_script(
            dir.path(),
            "pi",
            &format!(
                r#"out=""
while [ $# -gt 0 ]; do case "$1" in --json-output) out="$2"; shift;; esac; shift; done
{{ cat; echo "$PI_CODING_AGENT_DIR"; }} > '{}'
echo '{{}}' > "$out""#,
                record.display()
            ),
        );

        run(&pi_spec(cli)).unwrap();

        assert_eq!(
            std::fs::read_to_string(record).unwrap(),
            "instruções\n\npergunta/dados/pi-agent\n"
        );
    }
}
