//! Runner tests use fake CLI executables (shell scripts) that print canned output: no real AI
//! calls. The fake scripts need `sh`, so these tests run on Unix only; argument building is
//! covered on every platform.

#![cfg_attr(not(unix), allow(dead_code, unused_imports))] // fake CLIs need `sh`

use super::*;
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
    spec.agent_dir = Some(PathBuf::from("/pi-agent"));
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

/// A fake `pi`: finds `--json-output`, reads the prompt from stdin, writes the answer there.
#[cfg(unix)]
fn fake_pi(dir: &Path, answer_json: &str) -> PathBuf {
    write_script(
        dir,
        "pi",
        &format!(
            r#"out=""
while [ $# -gt 0 ]; do case "$1" in --json-output) out="$2"; shift;; esac; shift; done
cat > /dev/null
echo '{{"type":"agent_start"}}'
echo '{{"type":"message_update","assistantMessageEvent":{{"type":"text_delta","delta":"SEGREDO-DO-MODELO"}}}}'
cat > "$out" <<'JSON'
{answer_json}
JSON
echo '{{"type":"agent_settled","aborted":false}}'"#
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

    fn successful_pi_run() -> (JobOutput, Vec<Progress>) {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_pi(dir.path(), r#"{"answer":"pong"}"#);
        let (result, events) = run(&spec(Agent::Pi, cli));
        (result.unwrap(), events)
    }

    #[test]
    fn pi_success_returns_the_output_file() {
        let (output, _) = successful_pi_run();
        assert_eq!(output.value, json!({ "answer": "pong" }));
        assert_eq!(output.cost_usd, None);
    }

    #[test]
    fn pi_progress_reports_fixed_labels() {
        let (_, events) = successful_pi_run();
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
            "pi",
            r#"out=""; all=$(echo "$*" | tr -d '"\\')
while [ $# -gt 0 ]; do case "$1" in --json-output) out="$2"; shift;; esac; shift; done
input=$(cat | tr '\n' ' ')
printf '{"args":"%s","stdin":"%s"}' "$all" "$input" > "$out""#,
        );
        let mut job = spec(Agent::Pi, cli);
        job.prompt = "GABARITO-SECRETO".into();
        let value = run(&job).0.unwrap().value;
        assert!(!value["args"].as_str().unwrap().contains("GABARITO-SECRETO"));
        let stdin = value["stdin"].as_str().unwrap();
        assert!(stdin.contains("GABARITO-SECRETO") && stdin.contains("instruções"));
    }

    #[test]
    fn invalid_json_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_pi(dir.path(), "isto não é json");
        assert!(matches!(
            run(&spec(Agent::Pi, cli)).0,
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
        let cli = fake_pi(dir.path(), r#"{"answer":"a","extra":1}"#);
        let output = run(&spec(Agent::Pi, cli)).0.unwrap();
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
            "pi",
            "cat >/dev/null\necho 'ENUNCIADO-SECRETO e gabarito B' >&2\nexit 3",
        );
        match run(&spec(Agent::Pi, cli)).0 {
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
            "pi",
            "cat >/dev/null\necho 'Usage limit reached. ENUNCIADO-SECRETO' >&2\nexit 1",
        );
        match run(&spec(Agent::Pi, cli)).0 {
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
            "pi",
            "cat >/dev/null\necho 'No API key found for openai-codex.'\nexit 1",
        );
        assert_eq!(run(&spec(Agent::Pi, cli)).0, Err(RunError::NotLoggedIn));
    }

    #[test]
    fn a_missing_executable_is_a_spawn_error() {
        let result = run(&spec(Agent::Pi, PathBuf::from("/no/such/pi"))).0;
        assert!(matches!(result, Err(RunError::Spawn(_))));
    }

    #[test]
    fn timeout_stops_the_process_tree() {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("child.pid");
        let cli = write_script(
            dir.path(),
            "pi",
            &format!(
                "sleep 60 &\necho $! > '{}'\ncat >/dev/null\nsleep 60",
                pidfile.display()
            ),
        );
        let mut job = spec(Agent::Pi, cli);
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
            "pi",
            "trap '' INT\ncat >/dev/null\nwhile true; do sleep 1; done",
        );
        let job = spec(Agent::Pi, cli);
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
            "pi",
            r#"out=""
while [ $# -gt 0 ]; do case "$1" in --json-output) out="$2"; shift;; esac; shift; done
cat >/dev/null
printf '{"cwd":"%s","files":"%s"}' "$(pwd)" "$(ls . anexos | tr '\n' ' ')" > "$out""#,
        );
        let mut job = spec(Agent::Pi, cli);
        job.attachments = vec![attachment.clone()];
        let value = run(&job).0.unwrap().value;
        (attachment, value)
    }

    #[test]
    fn an_attachment_job_stages_inputs_in_the_run_directory() {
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
        let dir = tempfile::tempdir().unwrap();
        let (_, value) = run_with_one_attachment(dir.path());
        let cwd = Path::new(value["cwd"].as_str().unwrap());
        assert!(!cwd.exists(), "the run folder must be deleted");
    }

    #[test]
    fn a_missing_attachment_fails_before_any_spawn() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_pi(dir.path(), "{}");
        let mut job = spec(Agent::Pi, cli);
        job.attachments = vec![dir.path().join("sumiu.pdf")];
        assert!(matches!(run(&job).0, Err(RunError::Workspace(_))));
    }

    #[test]
    fn debug_output_redacts_sensitive_inputs() {
        let mut job = spec(Agent::Pi, "pi".into());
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
    fn a_pi_cmd_shim_writes_its_answer_file() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "pi",
            r#"set "out="
:next
if "%~1"=="" goto done
if "%~1"=="--json-output" set "out=%~2"
shift
goto next
:done
more >nul
echo {"type":"agent_start"}
echo {"answer":"pong"}> "%out%"
echo {"type":"agent_settled","aborted":false}"#,
        );
        let (result, events) = run(&spec(Agent::Pi, cli));
        assert_eq!(result.unwrap().value, json!({ "answer": "pong" }));
        assert_eq!(events.first().unwrap().kind, ProgressKind::Started);
    }

    #[test]
    fn timeout_ends_the_whole_process_tree() {
        let dir = tempfile::tempdir().unwrap();
        let cli = write_cmd(
            dir.path(),
            "pi",
            "start /b ping -n 4242 127.0.0.1 >nul\nmore >nul\nping -n 4243 127.0.0.1 >nul",
        );
        let mut job = spec(Agent::Pi, cli);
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
        let cli = write_cmd(dir.path(), "pi", "more >nul\nping -n 4244 127.0.0.1 >nul");
        let job = spec(Agent::Pi, cli);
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
