//! Pi (`pi`): arguments and output parsing. Flags are verified in `docs/ai-cli.md`.
//!
//! Every run uses the app's own agent folder (`JobSpec::agent_dir`), never `~/.pi`.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::REMNOTE_SERVER;
use super::agent::Effort;
use super::runner::{
    JobSpec, Parser, Plan, Progress, ProgressKind, RemNoteAccess, RunError, Workdir,
    read_only_tools,
};

/// Environment variable that makes Pi use a private agent folder.
pub(super) const AGENT_DIR_ENV: &str = "PI_CODING_AGENT_DIR";
/// Environment variable that carries the RemNote token. `mcp.json` refers to it by name.
pub(super) const TOKEN_ENV: &str = "REMNOTE_TOKEN";

const PROVIDER: &str = "openai-codex";
const READ_TOOLS: &[&str] = &["read", "grep", "find", "ls"];
const WEB_TOOLS: &[&str] = &["web_search", "url_context"];

/// Where the run folder keeps its project MCP file, read because the run passes `--approve`.
pub(super) const MCP_CONFIG_PATH: &str = ".pi/mcp.json";

pub(super) fn plan(spec: &JobSpec, work: &Workdir) -> Result<Plan, RunError> {
    let agent_dir = spec
        .agent_dir
        .as_ref()
        .ok_or_else(|| RunError::Spawn("Pi needs its agent folder".to_owned()))?;
    let mut tools: Vec<String> = READ_TOOLS.iter().map(|tool| (*tool).to_owned()).collect();
    let mut args: Vec<String> = [
        "--mode",
        "json",
        "--no-session",
        // Nothing from the user's own setup: no AGENTS.md, skills or prompt templates.
        "--no-context-files",
        "--no-skills",
        "--no-prompt-templates",
        "--offline",
        "--provider",
        PROVIDER,
    ]
    .map(Into::into)
    .to_vec();
    args.extend([
        "--model".into(),
        spec.model.clone(),
        "--thinking".into(),
        thinking_level(spec.effort).into(),
    ]);
    if spec.web {
        tools.extend(WEB_TOOLS.iter().map(|tool| (*tool).to_owned()));
    } else {
        args.extend(["--exclude-tools".into(), WEB_TOOLS.join(",")]);
    }
    let mut env = vec![(AGENT_DIR_ENV.to_owned(), path_text(agent_dir))];
    match &spec.remnote {
        Some(RemNoteAccess {
            token,
            tools: approved,
            ..
        }) if work.has_pi_mcp_config() => {
            tools.extend(
                read_only_tools(approved)
                    .into_iter()
                    .map(|tool| mcp_tool_name(tool)),
            );
            // The run folder's `.pi/mcp.json` is a project file: Pi reads it only when trusted.
            args.push("--approve".into());
            env.push((TOKEN_ENV.to_owned(), token.clone()));
        }
        _ => args.extend(["--no-approve".into(), "--no-mcp".into()]),
    }
    args.extend([
        "--tools".into(),
        tools.join(","),
        "--json-schema".into(),
        spec.schema.to_string(),
        "--json-output".into(),
        path_text(work.output()),
        "--json-fallback".into(),
        "force".into(),
    ]);
    Ok(Plan {
        executable: spec.cli.clone(),
        args: args.into_iter().map(Into::into).collect(),
        env,
    })
}

/// The project `mcp.json` that reaches only the approved read-only RemNote tools. The token is
/// a `${REMNOTE_TOKEN}` reference that Pi reads from the environment.
pub(super) fn mcp_config(url: &str, tools: &[&String]) -> String {
    let exposure: serde_json::Map<String, Value> = tools
        .iter()
        .map(|tool| ((*tool).clone(), json!("direct")))
        .collect();
    let config = json!({
        "mcpServers": {
            REMNOTE_SERVER: {
                "url": url,
                "headers": { "Authorization": format!("Bearer ${{{TOKEN_ENV}}}") },
                "exposure": "hidden",
                "toolExposure": exposure,
            }
        }
    });
    serde_json::to_string_pretty(&config).expect("a JSON value serializes")
}

/// Pi names MCP tools `mcp__<server>__<tool>`, every other character becoming `_`.
fn mcp_tool_name(tool: &str) -> String {
    let tool: String = tool
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("mcp__{REMNOTE_SERVER}__{tool}")
}

fn thinking_level(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::Xhigh => "xhigh",
        // Pi's scale stops at `max`.
        Effort::Max | Effort::Ultra => "max",
    }
}

fn path_text(path: impl Into<PathBuf>) -> String {
    path.into().to_string_lossy().into_owned()
}

/// Reads Pi's JSONL events. The answer is the file `--json-output` writes.
#[derive(Default)]
pub(super) struct PiParser {
    cost_usd: Option<f64>,
    error: Option<String>,
}

impl Parser for PiParser {
    fn feed(&mut self, line: &str) -> Option<Progress> {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            // Pi prints a plain line when it can't start, such as `No API key found ...`.
            self.error.get_or_insert_with(|| line.to_owned());
            return None;
        };
        match event.get("type")?.as_str()? {
            "agent_start" => Some(Progress::from_kind(ProgressKind::Started)),
            "message_update" => Self::update_progress(&event["assistantMessageEvent"]),
            "tool_execution_start" => Self::tool_progress(event["toolName"].as_str()?),
            "message_end" => {
                self.read_assistant_message(&event["message"]);
                None
            }
            "auto_retry_end" if event["success"] == false => {
                self.error = event["finalError"].as_str().map(str::to_owned);
                None
            }
            _ => None,
        }
    }

    fn finish(&mut self, work: &Workdir) -> Result<(Value, Option<f64>), RunError> {
        let text = std::fs::read_to_string(work.output())
            .ok()
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| RunError::InvalidOutput("no output file".into()))?;
        let value = serde_json::from_str(text.trim())
            .map_err(|error| RunError::InvalidOutput(error.to_string()))?;
        Ok((value, self.cost_usd))
    }

    fn error_text(&self) -> Option<String> {
        self.error.clone()
    }
}

impl PiParser {
    fn update_progress(event: &Value) -> Option<Progress> {
        let kind = event["type"].as_str()?;
        if kind.starts_with("thinking_") {
            Some(Progress::from_kind(ProgressKind::Thinking))
        } else if kind.starts_with("text_") {
            Some(Progress::from_kind(ProgressKind::Writing))
        } else {
            None
        }
    }

    fn tool_progress(tool: &str) -> Option<Progress> {
        if READ_TOOLS.contains(&tool) {
            Some(Progress::from_kind(ProgressKind::Reading))
        } else if WEB_TOOLS.contains(&tool) {
            Some(Progress::from_kind(ProgressKind::Searching))
        } else if tool.starts_with("mcp__") {
            Some(Progress::consulting_remnote())
        } else {
            None
        }
    }

    /// Adds the message's cost, and keeps the failure text of a message that ended in error.
    fn read_assistant_message(&mut self, message: &Value) {
        if message["role"] != "assistant" {
            return;
        }
        if let Some(cost) = message["usage"]["cost"]["total"].as_f64() {
            *self.cost_usd.get_or_insert(0.0) += cost;
        }
        if matches!(message["stopReason"].as_str(), Some("error" | "aborted")) {
            self.error = message["errorMessage"].as_str().map(str::to_owned);
        }
    }
}

#[cfg(test)]
mod tests;
