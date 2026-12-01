//! Runner tests use fake CLI executables (shell scripts) that print canned output: no real AI
//! calls. The fake scripts need `sh`, so these tests run on Unix only; argument building is
//! covered on every platform.

#![cfg_attr(not(unix), allow(dead_code, unused_imports))] // fake CLIs need `sh`

use super::*;
use crate::ai::{claude, codex};
use serde_json::json;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn schema() -> Value {
    json!({ "type": "object", "required": ["answer"], "properties": { "answer": { "type": "string" } } })
}

fn spec(agent: Agent, cli: PathBuf) -> JobSpec {
    let mut spec = JobSpec::new(agent, cli, "modelo-x".into(), Effort::Xhigh, schema())
        .with_input("instruções".into(), "pergunta".into());
    spec.timeout = Duration::from_secs(20);
    spec.grace = Duration::from_millis(300);
    spec
}

fn run(spec: &JobSpec) -> (Result<JobOutput, RunError>, Vec<Progress>) {
    let mut events = Vec::new();
    let result = run_job(spec, &CancelToken::new(), &mut |p| events.push(p));
    (result, events)
}

#[cfg(unix)]
pub(crate) fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A fake `codex exec`: finds `-o`, reads the prompt from stdin, writes the answer there.
#[cfg(unix)]
fn fake_codex(dir: &Path, answer_json: &str) -> PathBuf {
    write_script(
        dir,
        "codex",
        &format!(
            r#"out=""
while [ $# -gt 0 ]; do case "$1" in -o) out="$2"; shift;; esac; shift; done
cat > /dev/null
echo '{{"type":"turn.started"}}'
echo '{{"type":"item.completed","item":{{"type":"reasoning","text":"SEGREDO-DO-MODELO"}}}}'
echo '{{"type":"item.completed","item":{{"type":"agent_message","text":"SEGREDO-DO-MODELO"}}}}'
cat > "$out" <<'JSON'
{answer_json}
JSON
echo '{{"type":"turn.completed","usage":{{}}}}'"#
        ),
    )
}

#[cfg(unix)]
fn pid_is_alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&output.stdout);
    let stat = stat.trim();
    !stat.is_empty() && !stat.starts_with('Z')
}

#[cfg(unix)]
mod fake_cli {
    use super::*;

    fn successful_codex_run() -> (JobOutput, Vec<Progress>) {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_codex(dir.path(), r#"{"answer":"pong"}"#);
        let (result, events) = run(&spec(Agent::Codex, cli));
        (result.unwrap(), events)
    }

    #[test]
    fn codex_success_returns_the_output_file() {
        let (output, _) = successful_codex_run();
        assert_eq!(output.value, json!({ "answer": "pong" }));
        assert_eq!(output.cost_usd, None);
    }

    #[test]
    fn codex_progress_reports_fixed_labels() {
        let (_, events) = successful_codex_run();
        assert_eq!(events.first().unwrap().kind, ProgressKind::Started);
        assert_eq!(events.last().unwrap().kind, ProgressKind::Writing);
        assert!(events.iter().all(|e| !e.label.contains("SEGREDO")));
    }

    #[test]
    fn the_prompt_goes_on_stdin_not_in_the_arguments() {
        let dir = tempfile::tempdir().unwrap();
        // Echo the arguments and stdin back as the answer.
        let cli = write_script(
            dir.path(),
            "codex",
            r#"out=""; all="$*"
while [ $# -gt 0 ]; do case "$1" in -o) out="$2"; shift;; esac; shift; done
input=$(cat | tr '\n' ' ')
printf '{"args":"%s","stdin":"%s"}' "$all" "$input" > "$out""#,
        );
        let mut job = spec(Agent::Codex, cli);
        job.prompt = "GABARITO-SECRETO".into();
        let value = run(&job).0.unwrap().value;
        assert!(!value["args"].as_str().unwrap().contains("GABARITO-SECRETO"));
        let stdin = value["stdin"].as_str().unwrap();
        assert!(stdin.contains("GABARITO-SECRETO") && stdin.contains("instruções"));
    }

    #[test]
    fn invalid_json_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_codex(dir.path(), "isto não é json");
        assert!(matches!(
            run(&spec(Agent::Codex, cli)).0,
            Err(RunError::InvalidOutput(_))
        ));
    }

    #[test]
    fn output_that_does_not_fit_the_typed_schema_is_rejected() {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        #[allow(dead_code)]
        struct Answer {
            answer: String,
        }
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_codex(dir.path(), r#"{"answer":"a","extra":1}"#);
        let output = run(&spec(Agent::Codex, cli)).0.unwrap();
        assert!(matches!(
            output.parse::<Answer>(),
            Err(RunError::InvalidOutput(_))
        ));
    }

    #[test]
    fn a_non_zero_exit_reports_the_code_with_safe_details() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "codex",
            "cat >/dev/null\necho 'ENUNCIADO-SECRETO e gabarito B' >&2\nexit 3",
        );
        match run(&spec(Agent::Codex, cli)).0 {
            Err(error @ RunError::Failed { .. }) => {
                let RunError::Failed { code, detail } = &error else {
                    unreachable!()
                };
                assert_eq!(code, "3");
                // The CLI's own text never reaches the message: it can hold question content.
                assert_eq!(detail, "");
                assert!(!error.to_string().contains("SECRETO"));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn a_usage_limit_gets_a_fixed_hint() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "claude",
            r#"cat >/dev/null
echo '{"type":"result","is_error":true,"result":"Usage limit reached. ENUNCIADO-SECRETO"}'
exit 1"#,
        );
        match run(&spec(Agent::Claude, cli)).0 {
            Err(error) => {
                let message = error.to_string();
                assert!(message.contains("limite de uso"), "{message}");
                assert!(!message.contains("SECRETO"));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn a_login_failure_is_reported_as_such() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "codex",
            "cat >/dev/null\necho '{\"type\":\"error\",\"message\":\"Not logged in. Run codex login\"}'\nexit 1",
        );
        assert_eq!(run(&spec(Agent::Codex, cli)).0, Err(RunError::NotLoggedIn));
    }

    #[test]
    fn a_missing_executable_is_a_spawn_error() {
        let result = run(&spec(Agent::Codex, PathBuf::from("/no/such/codex"))).0;
        assert!(matches!(result, Err(RunError::Spawn(_))));
    }

    #[test]
    fn timeout_stops_the_process_tree() {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("child.pid");
        let cli = write_script(
            dir.path(),
            "codex",
            &format!(
                "sleep 60 &\necho $! > '{}'\ncat >/dev/null\nsleep 60",
                pidfile.display()
            ),
        );
        let mut job = spec(Agent::Codex, cli);
        // The timeout counts from the spawn, and the first execution of a freshly built
        // script can be slow (macOS, a busy parallel test run). Try short timeouts first and
        // grow them until the script had time to record its child's pid; every attempt must
        // still end in a timeout.
        let mut pid = None;
        for timeout in [
            Duration::from_millis(500),
            Duration::from_secs(3),
            Duration::from_secs(15),
        ] {
            let _ = std::fs::remove_file(&pidfile);
            job.timeout = timeout;
            let started = Instant::now();
            assert_eq!(run(&job).0, Err(RunError::TimedOut));
            assert!(started.elapsed() < timeout + Duration::from_secs(10));
            pid = std::fs::read_to_string(&pidfile)
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok());
            if pid.is_some() {
                break;
            }
        }
        let pid = pid.expect("the script never recorded its child's pid, even with a long timeout");
        std::thread::sleep(Duration::from_millis(200));
        assert!(!pid_is_alive(pid), "the child process outlived the run");
    }

    #[test]
    fn cancel_stops_the_run_even_when_the_cli_ignores_sigint() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "codex",
            "trap '' INT\ncat >/dev/null\nwhile true; do sleep 1; done",
        );
        let job = spec(Agent::Codex, cli);
        let token = CancelToken::new();
        let canceller = token.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            canceller.cancel();
        });
        let started = Instant::now();
        let result = run_job(&job, &token, &mut |_| {});
        assert_eq!(result, Err(RunError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    fn run_with_one_attachment(dir: &Path) -> (PathBuf, Value) {
        let attachment = dir.join("Lei 8.112.md");
        std::fs::write(&attachment, "texto").unwrap();
        let cli = write_script(
            dir,
            "codex",
            r#"out=""
profile=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift;;
        default_permissions=*) profile="$1";;
        --sandbox|--disable) exit 14;;
    esac
    shift
done
[ -n "$profile" ] || exit 15
cat >/dev/null
printf '{"cwd":"%s","files":"%s"}' "$(pwd)" "$(ls . anexos | tr '\n' ' ')" > "$out""#,
        );
        let mut job = spec(Agent::Codex, cli);
        job.attachments = vec![attachment.clone()];
        let value = run(&job).0.unwrap().value;
        (attachment, value)
    }

    #[test]
    fn an_attachment_job_stages_inputs_in_the_run_directory() {
        if !codex::supports_attachment_profile() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let (attachment, value) = run_with_one_attachment(dir.path());
        let files = value["files"].as_str().unwrap();
        assert!(
            files.contains("schema.json") && files.contains("1-Lei_8.112.md"),
            "{files}"
        );
        assert!(attachment.exists(), "the original attachment is untouched");
    }

    #[test]
    fn an_attachment_job_cleans_up_its_run_directory() {
        if !codex::supports_attachment_profile() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let (_, value) = run_with_one_attachment(dir.path());
        let cwd = Path::new(value["cwd"].as_str().unwrap());
        assert!(!cwd.exists(), "the run folder must be deleted");
    }

    #[test]
    fn a_missing_attachment_fails_before_any_spawn() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_codex(dir.path(), "{}");
        let mut job = spec(Agent::Codex, cli);
        job.attachments = vec![dir.path().join("sumiu.pdf")];
        assert!(matches!(run(&job).0, Err(RunError::Workspace(_))));
    }

    fn fake_claude(dir: &Path, result_line: &str) -> PathBuf {
        write_script(
            dir,
            "claude",
            &format!(
                r#"cat >/dev/null
echo '{{"type":"system","subtype":"init","tools":["Read"]}}'
echo '{{"type":"assistant","message":{{"content":[{{"type":"tool_use","name":"Read","input":{{}}}}]}}}}'
echo '{{"type":"assistant","message":{{"content":[{{"type":"text","text":"SEGREDO-DO-MODELO"}}]}}}}'
cat <<'JSON'
{result_line}
JSON"#
            ),
        )
    }

    fn successful_claude_run() -> (JobOutput, Vec<Progress>) {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_claude(
            dir.path(),
            r#"{"type":"result","subtype":"success","is_error":false,"structured_output":{"answer":"pong"},"total_cost_usd":0.0273}"#,
        );
        let (result, events) = run(&spec(Agent::Claude, cli));
        (result.unwrap(), events)
    }

    #[test]
    fn claude_success_reads_structured_output() {
        let (output, _) = successful_claude_run();
        assert_eq!(output.value, json!({ "answer": "pong" }));
    }

    #[test]
    fn claude_success_reads_the_reported_cost() {
        let (output, _) = successful_claude_run();
        assert_eq!(output.cost_usd, Some(0.0273));
    }

    #[test]
    fn claude_reports_progress_for_reads() {
        let (_, events) = successful_claude_run();
        let kinds: Vec<_> = events.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [ProgressKind::Started, ProgressKind::Reading]);
    }

    #[test]
    fn claude_without_structured_output_is_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_claude(
            dir.path(),
            r#"{"type":"result","subtype":"success","is_error":false,"result":"texto solto"}"#,
        );
        assert!(matches!(
            run(&spec(Agent::Claude, cli)).0,
            Err(RunError::InvalidOutput(_))
        ));
    }

    #[test]
    fn claude_error_result_with_a_login_message_is_not_logged_in() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_script(
            dir.path(),
            "claude",
            r#"cat >/dev/null
echo '{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}'
exit 1"#,
        );
        assert_eq!(run(&spec(Agent::Claude, cli)).0, Err(RunError::NotLoggedIn));
    }
}

mod arguments {
    use super::*;

    fn plan_for(spec: &JobSpec) -> (Vec<String>, Vec<(String, String)>) {
        let work = Workdir::prepare(spec).unwrap();
        let plan = match spec.agent {
            Agent::Claude => claude::plan(spec, &work),
            Agent::Codex => codex::plan(spec, &work).unwrap(),
            Agent::Pi => unreachable!("Pi has no plan yet"),
        };
        (
            plan.args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            plan.env,
        )
    }

    fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
        args.windows(2).any(|w| w[0] == flag && w[1] == value)
    }

    #[test]
    fn claude_allows_only_read_tools_in_the_run_folder() {
        let (args, _) = plan_for(&spec(Agent::Claude, "claude".into()));
        assert!(has_pair(&args, "--tools", "Read,Grep,Glob"));
        assert!(has_pair(
            &args,
            "--allowedTools",
            "Read(./**),Grep(./**),Glob(./**)"
        ));
        assert!(has_pair(&args, "--permission-mode", "dontAsk"));
        for forbidden in ["Bash", "Edit", "Write", "NotebookEdit"] {
            assert!(!args.iter().any(|a| a.contains(forbidden)), "{forbidden}");
        }
    }

    #[test]
    fn claude_isolates_job_settings() {
        let (args, env) = plan_for(&spec(Agent::Claude, "claude".into()));
        assert!(has_pair(&args, "--setting-sources", ""));
        assert!(args.contains(&"--strict-mcp-config".to_owned()));
        assert!(args.contains(&"--no-session-persistence".to_owned()));
        assert!(env.is_empty());
    }

    #[test]
    fn claude_uses_the_subscription_login() {
        let (args, _) = plan_for(&spec(Agent::Claude, "claude".into()));
        assert!(
            !args.contains(&"--bare".to_owned()),
            "bare mode skips the login"
        );
    }

    #[test]
    fn claude_passes_the_requested_run_options() {
        let (args, _) = plan_for(&spec(Agent::Claude, "claude".into()));
        assert!(args.contains(&"--model=modelo-x".to_owned()));
        assert!(has_pair(&args, "--effort", "xhigh"));
        assert!(has_pair(&args, "--output-format", "stream-json"));
    }

    #[test]
    fn claude_gets_the_checker_schema_without_its_dialect_declaration() {
        let mut job = spec(Agent::Claude, "claude".into());
        job.schema =
            serde_json::from_str(include_str!("../../../schemas/checker.schema.json")).unwrap();
        let (args, _) = plan_for(&job);
        let sent = args
            .windows(2)
            .find(|pair| pair[0] == "--json-schema")
            .map(|pair| serde_json::from_str::<Value>(&pair[1]).unwrap())
            .expect("the JSON schema argument");

        let mut expected = job.schema;
        assert_eq!(
            expected.as_object_mut().unwrap().remove("$schema"),
            Some(json!("https://json-schema.org/draft/2020-12/schema"))
        );
        assert_eq!(sent, expected);
    }

    #[test]
    fn claude_fast_adds_the_fast_mode_setting() {
        let mut job = spec(Agent::Claude, "claude".into());
        job.fast = true;
        let (args, _) = plan_for(&job);
        assert!(has_pair(&args, "--settings", r#"{"fastMode":true}"#));
        // The isolation flags stay.
        assert!(has_pair(&args, "--setting-sources", ""));
    }

    #[test]
    fn codex_fast_adds_the_priority_service_tier() {
        let mut job = spec(Agent::Codex, "codex".into());
        job.fast = true;
        let (args, _) = plan_for(&job);
        assert!(has_pair(&args, "-c", r#"service_tier="priority""#));
    }

    #[test]
    fn fast_off_adds_no_arguments() {
        for agent in [Agent::Claude, Agent::Codex] {
            let (args, _) = plan_for(&spec(agent, "cli".into()));
            assert!(!args.iter().any(|a| a == "--settings"), "{agent:?}");
            assert!(
                !args.iter().any(|a| a.starts_with("service_tier")),
                "{agent:?}"
            );
        }
    }

    #[test]
    fn claude_gets_web_tools_only_when_asked() {
        let mut job = spec(Agent::Claude, "claude".into());
        job.web = true;
        let (args, _) = plan_for(&job);
        assert!(has_pair(
            &args,
            "--tools",
            "Read,Grep,Glob,WebSearch,WebFetch"
        ));
    }

    #[test]
    fn claude_remnote_token_lives_only_in_the_temporary_config_file() {
        let mut job = spec(Agent::Claude, "claude".into());
        job.remnote = Some(RemNoteAccess {
            url: "https://remnote.example/mcp".into(),
            token: "TOKEN-SECRETO".into(),
            tools: vec!["search".into(), "read_note".into()],
        });
        let work = Workdir::prepare(&job).unwrap();
        let plan = claude::plan(&job, &work);
        let args: Vec<String> = plan
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(!args.iter().any(|a| a.contains("TOKEN-SECRETO")));
        assert!(plan.env.iter().all(|(_, v)| v != "TOKEN-SECRETO"));
        let config = work.mcp_config().unwrap();
        let file = std::fs::read_to_string(config).unwrap();
        assert!(file.contains("TOKEN-SECRETO"));
        // Outside the working directory, so the agent's file tools (scoped to it) can't read it.
        assert!(!config.starts_with(work.path()));
        // Only the exact tools the user approved, never the whole server.
        assert!(has_pair(
            &args,
            "--allowedTools",
            "Read(./**),Grep(./**),Glob(./**),mcp__remnote__search,mcp__remnote__read_note"
        ));
        assert!(!args.iter().any(|a| a.contains("--disallowedTools")));
    }

    #[test]
    fn codex_without_attachments_disables_shell_tools() {
        let (args, _) = plan_for(&spec(Agent::Codex, "codex".into()));
        assert!(has_pair(&args, "--sandbox", "read-only"));
        assert!(has_pair(&args, "--disable", "shell_tool"));
        assert!(has_pair(&args, "--disable", "unified_exec"));
        assert!(!args.iter().any(|a| a.contains("dangerously")));
    }

    #[test]
    fn codex_isolates_job_settings() {
        let (args, _) = plan_for(&spec(Agent::Codex, "codex".into()));
        assert!(args.contains(&"--ignore-user-config".to_owned()));
        assert!(args.contains(&"--strict-config".to_owned()));
        assert!(args.contains(&"--ephemeral".to_owned()));
    }

    #[test]
    fn codex_passes_the_requested_run_options() {
        let (args, _) = plan_for(&spec(Agent::Codex, "codex".into()));
        assert!(args.contains(&"--model=modelo-x".to_owned()));
        assert!(has_pair(&args, "-c", "model_reasoning_effort=xhigh"));
        assert!(has_pair(&args, "-c", "web_search=disabled"));
        assert_eq!(args[..2], ["exec".to_owned(), "-".to_owned()]);
    }

    #[test]
    fn codex_attaches_files_through_a_scoped_profile() {
        if !codex::supports_attachment_profile() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let cli = dir.path().join("codex");
        std::fs::write(&cli, "fake CLI").unwrap();
        let mut job = spec(Agent::Codex, cli.clone());
        job.attachments = vec![file];
        job.web = true;
        let work = Workdir::prepare(&job).unwrap();
        let plan = codex::plan(&job, &work).unwrap();
        let args: Vec<_> = plan
            .args
            .iter()
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect();
        let run = work.path().canonicalize().unwrap();
        let profile = run.file_name().unwrap().to_str().unwrap();
        let cli = cli.canonicalize().unwrap();
        let scratch = if cfg!(target_os = "macos") {
            r#", "/private/tmp"="deny", "/private/var/tmp"="deny""#
        } else {
            ""
        };
        assert_eq!(plan.executable, cli);
        assert!(has_pair(
            &args,
            "-c",
            &format!("default_permissions={profile:?}")
        ));
        assert!(has_pair(
            &args,
            "-c",
            &format!(
                "permissions.{profile}.filesystem={{\":minimal\"=\"read\", {:?}=\"read\", {:?}=\"read\"{scratch}}}",
                cli.to_str().unwrap(),
                run.to_str().unwrap(),
            ),
        ));
        assert!(has_pair(
            &args,
            "-c",
            &format!("permissions.{profile}.network.enabled=false")
        ));
        assert!(has_pair(&args, "-c", r#"approval_policy="never""#));
        assert!(args.iter().any(|arg| arg == "--strict-config"));
        assert!(args.iter().any(|arg| arg == "--ignore-user-config"));
        assert!(
            args.iter()
                .all(|arg| !matches!(arg.as_str(), "--sandbox" | "--disable"))
        );
        // Web search is independent of the attachments (the owner decided so).
        assert!(has_pair(&args, "-c", "web_search=live"));
    }

    #[cfg(windows)]
    #[test]
    fn codex_on_windows_keeps_the_read_only_sandbox_with_attachments() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let mut job = spec(Agent::Codex, "codex.cmd".into());
        job.attachments = vec![file];
        let (args, _) = plan_for(&job);
        assert!(has_pair(&args, "--sandbox", "read-only"));
        assert!(
            !args
                .iter()
                .any(|arg| arg.starts_with("default_permissions="))
        );
        assert!(!args.iter().any(|arg| arg == "--disable"));
        assert!(args.iter().any(|arg| arg == "--ignore-user-config"));
        assert!(has_pair(&args, "-c", r#"approval_policy="never""#));
    }

    #[test]
    fn codex_gets_web_search_only_when_asked() {
        let mut job = spec(Agent::Codex, "codex".into());
        job.web = true;
        let (args, _) = plan_for(&job);
        assert!(has_pair(&args, "-c", "web_search=live"));
        assert!(has_pair(&args, "--disable", "shell_tool"));
    }

    #[test]
    fn remnote_with_no_approved_tools_gives_codex_no_server() {
        let mut job = spec(Agent::Codex, "codex".into());
        job.remnote = Some(RemNoteAccess {
            url: "https://remnote.example/mcp".into(),
            token: "t".into(),
            tools: Vec::new(),
        });
        let (args, env) = plan_for(&job);
        assert!(!args.iter().any(|a| a.contains("mcp_servers")));
        assert!(env.is_empty());
    }

    #[test]
    fn codex_remnote_token_travels_in_the_environment_only() {
        let mut job = spec(Agent::Codex, "codex".into());
        job.remnote = Some(RemNoteAccess {
            url: "https://remnote.example/mcp".into(),
            token: "TOKEN-SECRETO".into(),
            tools: vec!["search".into()],
        });
        let (args, env) = plan_for(&job);
        assert!(!args.iter().any(|a| a.contains("TOKEN-SECRETO")));
        assert!(args.contains(&"--ignore-user-config".to_owned()));
        assert_eq!(
            env,
            [(codex::TOKEN_ENV.to_owned(), "TOKEN-SECRETO".to_owned())]
        );
        assert!(
            args.iter()
                .any(|a| a.starts_with("mcp_servers.remnote.url="))
        );
    }

    #[test]
    fn debug_output_redacts_sensitive_inputs() {
        let mut job = spec(Agent::Claude, "claude".into());
        job.prompt = "GABARITO-SECRETO".into();
        job.remnote = Some(RemNoteAccess {
            url: "https://x".into(),
            token: "TOKEN-SECRETO".into(),
            tools: Vec::new(),
        });
        let shown = format!("{job:?}");
        assert!(!shown.contains("GABARITO-SECRETO") && !shown.contains("TOKEN-SECRETO"));
    }

    #[test]
    fn write_like_tool_names_are_recognised_by_whole_words() {
        for name in [
            "create_note",
            "createNote",
            "update-rem",
            "delete",
            "set_title",
            "AddTag",
        ] {
            assert!(is_write_like(name), "{name}");
        }
        for name in [
            "search",
            "read_note",
            "get_rem",
            "dataset_search",
            "list_tags",
            "offset",
        ] {
            assert!(!is_write_like(name), "{name}");
        }
    }

    #[test]
    fn tool_names_that_could_change_an_allowlist_entry_are_dropped() {
        for bad in [
            "search,Bash",
            "Bash(*)",
            "a*",
            "x:y",
            "",
            "has space",
            "../x",
        ] {
            assert!(!is_valid_tool_name(bad), "{bad:?}");
        }
        assert!(is_valid_tool_name("read_note") && is_valid_tool_name("get-rem"));

        let mut claude_job = spec(Agent::Claude, "claude".into());
        claude_job.remnote = Some(RemNoteAccess {
            url: "https://remnote.example/mcp".into(),
            token: "t".into(),
            tools: vec!["search,Bash".into(), "ok_tool".into()],
        });
        let (args, _) = plan_for(&claude_job);
        let allowed = args
            .windows(2)
            .find(|w| w[0] == "--allowedTools")
            .map(|w| w[1].clone())
            .unwrap();
        assert!(!allowed.contains("Bash"));
        assert!(allowed.ends_with("mcp__remnote__ok_tool"));
    }

    #[test]
    fn write_like_tools_are_dropped_from_the_plan_for_both_agents() {
        let remnote = Some(RemNoteAccess {
            url: "https://remnote.example/mcp".into(),
            token: "t".into(),
            tools: vec!["search".into(), "create_note".into()],
        });
        let mut claude_job = spec(Agent::Claude, "claude".into());
        claude_job.remnote = remnote.clone();
        let (args, _) = plan_for(&claude_job);
        assert!(args.iter().any(|a| a.ends_with("mcp__remnote__search")));
        assert!(!args.iter().any(|a| a.contains("create_note")));

        let mut codex_job = spec(Agent::Codex, "codex".into());
        codex_job.remnote = remnote;
        let (args, _) = plan_for(&codex_job);
        assert!(has_pair(
            &args,
            "-c",
            r#"mcp_servers.remnote.enabled_tools=["search"]"#
        ));
    }

    #[test]
    fn a_blind_check_run_puts_no_question_text_in_the_claude_arguments() {
        use crate::ai::prompts::{CheckerView, blind_check_instructions, blind_check_prompt};
        let view = CheckerView {
            id: "q1".into(),
            kind: crate::bank::QuestionType::Boolean,
            stem: "ENUNCIADO-SECRETO".into(),
            options: vec![("c".into(), "Certo".into()), ("e".into(), "Errado".into())],
        };
        let mut job = spec(Agent::Claude, "claude".into());
        job.instructions = blind_check_instructions();
        job.prompt = blind_check_prompt(&[view]);
        let (args, env) = plan_for(&job);
        // The questions travel on stdin only; arguments and environment never carry them.
        assert!(!args.iter().any(|a| a.contains("ENUNCIADO-SECRETO")));
        assert!(env.is_empty());
        assert!(job.prompt.contains("ENUNCIADO-SECRETO"));
        assert!(job.attachments.is_empty());
    }

    #[test]
    fn long_multi_line_instructions_travel_by_file_never_as_an_argument() {
        // Rust refuses newlines in `.cmd` arguments and `cmd.exe` caps the command line at
        // 8191 characters (issue #49), so the role instructions must not be an argument.
        let mut job = spec(Agent::Claude, "claude".into());
        job.instructions = format!("linha um\nlinha dois\r\n{}", "x".repeat(20_000));
        let work = Workdir::prepare(&job).unwrap();
        let plan = claude::plan(&job, &work);
        let args: Vec<String> = plan
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let file = work.instructions().expect("instructions file");
        assert!(has_pair(
            &args,
            "--append-system-prompt-file",
            &file.to_string_lossy()
        ));
        assert_eq!(std::fs::read_to_string(file).unwrap(), job.instructions);
        // Outside the run folder, so the agent's file tools can't list or cite it.
        assert!(!file.starts_with(work.path()));
        assert!(!args.iter().any(|a| a.contains("linha um")));
        assert!(!args.iter().any(|a| a.contains(['\n', '\r'])));
        assert!(args.iter().map(String::len).sum::<usize>() < 4_000);
    }
}

/// The same behaviors on Windows, where npm installs the CLIs as `.cmd` shims (issue #49).
/// The fakes are batch files; `ping -n` is the portable way to sleep in one.
#[cfg(windows)]
mod windows_cmd {
    use super::*;

    fn write_cmd(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(format!("{name}.cmd"));
        std::fs::write(
            &path,
            format!("@echo off\r\n{}\r\n", body.replace('\n', "\r\n")),
        )
        .unwrap();
        path
    }

    /// Counts running `ping.exe` processes whose command line holds `marker`.
    fn processes_with(marker: &str) -> usize {
        let script = format!(
            "(Get-CimInstance Win32_Process -Filter \"Name='ping.exe'\" | \
             Where-Object {{ $_.CommandLine -like '*{marker}*' }} | Measure-Object).Count"
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .unwrap()
    }

    /// Polls (a slow runner may need a moment) until no `ping.exe` matches any marker.
    fn gone_within_5s(markers: &[&str]) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if markers.iter().all(|m| processes_with(m) == 0) {
                return true;
            }
            if Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    #[test]
    fn a_claude_cmd_shim_accepts_large_instructions_by_file() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "claude",
            // Fails unless `--append-system-prompt-file` arrives followed by an existing file. (The
            // schema's quotes can't be echoed back reliably from batch code; Rust spawning at all
            // proves its escaping was accepted.)
            r#"more >nul
set "file="
set /a n=0
:next
set /a n+=1
if %n% GTR 40 goto done
if "%~1"=="--append-system-prompt-file" set "file=%~2"
shift
goto next
:done
if not exist "%file%" exit /b 7
echo {"type":"result","subtype":"success","is_error":false,"structured_output":{"answer":"pong"}}"#,
        );
        let mut job = spec(Agent::Claude, cli);
        job.instructions = "linha um\nlinha dois\n".repeat(2_000);
        let output = run(&job).0.unwrap();
        assert_eq!(output.value, json!({ "answer": "pong" }));
    }

    #[test]
    fn a_codex_cmd_shim_writes_its_answer_file() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "codex",
            r#"set "out="
:next
if "%~1"=="" goto done
if "%~1"=="-o" set "out=%~2"
shift
goto next
:done
more >nul
echo {"type":"turn.started"}
echo {"answer":"pong"}> "%out%"
echo {"type":"turn.completed","usage":{}}"#,
        );
        let (result, events) = run(&spec(Agent::Codex, cli));
        assert_eq!(result.unwrap().value, json!({ "answer": "pong" }));
        assert_eq!(events.first().unwrap().kind, ProgressKind::Started);
    }

    #[test]
    fn timeout_ends_the_whole_process_tree() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "codex",
            "start /b ping -n 4242 127.0.0.1 >nul\nmore >nul\nping -n 4243 127.0.0.1 >nul",
        );
        let mut job = spec(Agent::Codex, cli);
        job.timeout = Duration::from_secs(2);
        let started = Instant::now();
        assert_eq!(run(&job).0, Err(RunError::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(15));
        assert!(
            gone_within_5s(&["-n 4242", "-n 4243"]),
            "a process of the tree outlived the run"
        );
    }

    #[test]
    fn cancel_ends_the_run_quickly() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "codex",
            "more >nul\nping -n 4244 127.0.0.1 >nul",
        );
        let job = spec(Agent::Codex, cli);
        let token = CancelToken::new();
        let canceller = token.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            canceller.cancel();
        });
        let started = Instant::now();
        assert_eq!(run_job(&job, &token, &mut |_| {}), Err(RunError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(15));
        assert!(gone_within_5s(&["-n 4244"]), "the process outlived the run");
    }
}
