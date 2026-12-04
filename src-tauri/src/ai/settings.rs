//! AI settings: CLI paths, role configuration and RemNote (spec §3.7).
//!
//! Stored as JSON in the `settings` table. The RemNote token is the exception: it lives in the
//! OS keychain only (see [`super::secrets`]), so it can't reach the database, logs or exports.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::Agent;
use super::catalog::{CatalogCache, ensure_listed};
use super::discovery::{self, CliStatus};
use super::pi_extensions;
use super::roles::{Role, RoleConfig, RoleSettings};
use super::runner::{JobSpec, RemNoteAccess, is_valid_tool_name, is_write_like};
use super::secrets::Secrets;
use crate::db::{Database, SettingKey, get_setting, set_setting};
use crate::error::{AppError, AppResult};
use crate::paths::AppPaths;

const MAX_MODEL: usize = 200;
const MAX_PATH: usize = 1_000;
const MAX_URL: usize = 2_000;

/// Optional overrides for where the CLIs are. `None` means "detect automatically".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CliPaths {
    pub claude: Option<String>,
    pub codex: Option<String>,
    pub pi: Option<String>,
}

impl CliPaths {
    pub fn get(&self, agent: Agent) -> Option<&str> {
        match agent {
            Agent::Claude => self.claude.as_deref(),
            Agent::Codex => self.codex.as_deref(),
            Agent::Pi => self.pi.as_deref(),
        }
    }
}

/// Executables discovered by the caller. A missing executable only fails a task that uses it.
pub struct ResolvedClis {
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
    pi: Option<PathBuf>,
    /// Pi's private agent folder, which every Pi run uses.
    pi_agent_dir: Option<PathBuf>,
}

impl ResolvedClis {
    pub fn new(claude: Option<PathBuf>, codex: Option<PathBuf>) -> Self {
        Self {
            claude,
            codex,
            pi: None,
            pi_agent_dir: None,
        }
    }

    pub fn with_pi(self, pi: Option<PathBuf>, agent_dir: PathBuf) -> Self {
        Self {
            pi,
            pi_agent_dir: Some(agent_dir),
            ..self
        }
    }

    fn require(&self, agent: Agent) -> AppResult<&Path> {
        match agent {
            Agent::Claude => self.claude.as_deref(),
            Agent::Codex => self.codex.as_deref(),
            Agent::Pi => self.pi.as_deref(),
        }
        .ok_or_else(|| {
            AppError::Invalid(format!(
                "O {} não foi encontrado. Confira Configurações › Agentes.",
                agent.label()
            ))
        })
    }
}

/// How RemNote reaches the agents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RemNoteMode {
    #[default]
    Off,
    /// URL and token set here (token in the keychain).
    Server,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemNoteSettings {
    pub mode: RemNoteMode,
    pub url: String,
    /// Exact names of the read-only RemNote tools agents may call (an allowlist). Chosen from
    /// what "Testar" finds on the server. Empty means agents get no RemNote tools.
    #[serde(default)]
    pub tools: Vec<String>,
}

/// What Configurações edits (no secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiSettingsInput {
    pub cli_paths: CliPaths,
    pub roles: RoleSettings,
    pub remnote: RemNoteSettings,
}

/// What Configurações shows: the settings plus whether a token is saved (never the token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiSettings {
    pub cli_paths: CliPaths,
    pub roles: RoleSettings,
    pub remnote: RemNoteSettings,
    pub has_remnote_token: bool,
}

/// Just the CLI path overrides (no defaults written, no keychain access).
pub fn load_cli_paths(conn: &Connection) -> AppResult<CliPaths> {
    Ok(get_setting(conn, SettingKey::CliPaths)?.unwrap_or_default())
}

/// The role configuration: the saved one, or the defaults. Roles saved for Claude Code or Codex
/// are converted to Pi and written back once, so run this inside the caller's transaction when
/// there is one. Nothing is written when there is nothing to convert, and no keychain is used.
pub fn load_roles(conn: &Connection) -> AppResult<RoleSettings> {
    let Some(saved) = get_setting::<RoleSettings>(conn, SettingKey::AiRoles)? else {
        return Ok(RoleSettings::default());
    };
    let (roles, converted) = saved.converted_to_pi();
    if converted {
        set_setting(conn, SettingKey::AiRoles, &roles)?;
    }
    Ok(roles)
}

/// Loads the settings, writing the defaults the first time (spec §7: set on first run).
pub fn load(conn: &Connection, secrets: &Secrets) -> AppResult<AiSettings> {
    let roles = if get_setting::<RoleSettings>(conn, SettingKey::AiRoles)?.is_some() {
        load_roles(conn)?
    } else {
        let defaults = RoleSettings::default();
        set_setting(conn, SettingKey::AiRoles, &defaults)?;
        defaults
    };
    Ok(AiSettings {
        cli_paths: get_setting(conn, SettingKey::CliPaths)?.unwrap_or_default(),
        roles,
        remnote: load_remnote(conn)?,
        // Best effort: a locked or missing keychain must not break every AI feature.
        has_remnote_token: secrets.remnote_token().ok().flatten().is_some(),
    })
}

/// Saves settings and reads back the persisted values in one transaction.
pub(crate) fn save_and_reload(
    db: &Database,
    secrets: &Secrets,
    catalog: &CatalogCache,
    input: AiSettingsInput,
) -> AppResult<AiSettings> {
    let (saved, paths_changed) = db.transaction(|tx| {
        let paths_changed = save_input(tx, input, Some(catalog))?;
        Ok((load(tx, secrets)?, paths_changed))
    })?;
    if paths_changed {
        catalog.clear();
    }
    Ok(saved)
}

/// Tests the configured executable, or the discovered one if there is no override.
pub(crate) fn test_cli(
    db: &Database,
    secrets: &Secrets,
    paths: &AppPaths,
    agent: Agent,
) -> AppResult<CliStatus> {
    let settings = db.with(|conn| load(conn, secrets))?;
    Ok(discovery::cli_test(
        agent,
        settings.cli_paths.get(agent).map(Path::new),
        &paths.pi_agent_dir(),
    ))
}

/// Installs the pinned Pi extensions into the app's Pi folder, then tests Pi again.
pub(crate) fn install_pi_extensions(
    db: &Database,
    secrets: &Secrets,
    paths: &AppPaths,
) -> AppResult<CliStatus> {
    let settings = db.with(|conn| load(conn, secrets))?;
    let custom = settings.cli_paths.get(Agent::Pi).map(Path::new);
    let pi_agent_dir = paths.pi_agent_dir();
    let cli = discovery::find_cli(Agent::Pi, custom)
        .ok_or_else(|| invalid("O Pi não foi encontrado. Confira Configurações › Agentes."))?;
    pi_extensions::install(&cli, &pi_agent_dir)?;
    Ok(discovery::cli_test(Agent::Pi, custom, &pi_agent_dir))
}

fn load_remnote(conn: &Connection) -> AppResult<RemNoteSettings> {
    let Some(saved) = get_setting::<serde_json::Value>(conn, SettingKey::RemNote)? else {
        return Ok(RemNoteSettings::default());
    };
    // The retired mode never used the saved URL or tools. Require explicit setup before using them.
    if saved["mode"] == "codexConfig" {
        return Ok(RemNoteSettings::default());
    }
    Ok(serde_json::from_value(saved)?)
}

use super::invalid;

fn clean_path(value: &Option<String>, what: &str) -> AppResult<Option<String>> {
    let Some(text) = value.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > MAX_PATH {
        return Err(AppError::Invalid(format!(
            "O caminho do {what} é longo demais."
        )));
    }
    Ok(Some(text.to_owned()))
}

/// Trims and checks a role's model name. A model starting with `-`, or holding whitespace or
/// control characters, could be read as another CLI option, so it is refused.
pub fn validate_role_config(config: &mut RoleConfig, label: &str) -> AppResult<()> {
    config.model = config.model.trim().to_owned();
    if config.model.is_empty() {
        return Err(AppError::Invalid(format!("Informe o modelo de “{label}”.")));
    }
    if config.model.chars().count() > MAX_MODEL {
        return Err(AppError::Invalid(format!(
            "O nome do modelo de “{label}” é longo demais."
        )));
    }
    if config.model.starts_with('-')
        || config
            .model
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(AppError::Invalid(format!(
            "O nome do modelo de “{label}” é inválido."
        )));
    }
    if !config.agent.supports_effort(config.effort) {
        return Err(AppError::Invalid(format!(
            "Os níveis Desligado e Mínimo só existem no Pi. Escolha outro esforço para “{label}”."
        )));
    }
    Ok(())
}

#[cfg(test)]
pub fn save(conn: &Connection, input: AiSettingsInput) -> AppResult<()> {
    save_input(conn, input, None).map(|_| ())
}

/// Nothing is written unless the settings are valid, including any available model lists.
fn save_input(
    conn: &Connection,
    input: AiSettingsInput,
    cache: Option<&CatalogCache>,
) -> AppResult<bool> {
    let roles = validated_roles(input.roles)?;
    let cli_paths = CliPaths {
        claude: clean_path(&input.cli_paths.claude, "Claude Code")?,
        codex: clean_path(&input.cli_paths.codex, "Codex")?,
        pi: clean_path(&input.cli_paths.pi, "Pi")?,
    };
    let remnote = validated_remnote(input.remnote)?;
    let previous = load_cli_paths(conn)?;
    if let Some(cache) = cache {
        let saved_roles = load_roles(conn)?;
        cache
            .with_cached(&previous, |catalog| {
                roles
                    .all_roles()
                    .filter(|(role, config)| {
                        // A saved role can go stale without preventing unrelated settings edits.
                        // An edited executable path has no matching list until it is loaded.
                        *config != saved_roles.get(*role)
                            && previous.get(config.agent) == cli_paths.get(config.agent)
                    })
                    .try_for_each(|(role, config)| ensure_listed(catalog, config, role.label()))
            })
            .unwrap_or(Ok(()))?;
    }
    set_setting(conn, SettingKey::AiRoles, &roles)?;
    set_setting(conn, SettingKey::CliPaths, &cli_paths)?;
    set_setting(conn, SettingKey::RemNote, &remnote)?;
    Ok(cli_paths != previous)
}

fn validated_roles(mut roles: RoleSettings) -> AppResult<RoleSettings> {
    for role in Role::ALL {
        let config = match role {
            Role::Generate => &mut roles.generate,
            Role::BlindCheck => &mut roles.blind_check,
            Role::Recheck => &mut roles.recheck,
            Role::Explain => &mut roles.explain,
        };
        validate_role_config(config, role.label())?;
    }
    Ok(roles)
}

fn validated_remnote(input: RemNoteSettings) -> AppResult<RemNoteSettings> {
    let url = input.url.trim().to_owned();
    if input.mode == RemNoteMode::Server
        && (!(url.starts_with("https://") || url.starts_with("http://"))
            || url.chars().count() > MAX_URL
            || url.contains(char::is_whitespace))
    {
        return Err(invalid(
            "Informe o endereço do RemNote começando com https:// (ou http://).",
        ));
    }
    let mut tools: Vec<String> = Vec::new();
    for tool in &input.tools {
        let tool = tool.trim();
        if !is_valid_tool_name(tool) {
            return Err(invalid("Há um nome de ferramenta do RemNote inválido."));
        }
        if is_write_like(tool) {
            return Err(AppError::Invalid(format!(
                "A ferramenta “{tool}” do RemNote parece alterar dados, e só ferramentas de leitura são permitidas."
            )));
        }
        if !tools.iter().any(|t| t == tool) {
            tools.push(tool.to_owned());
        }
    }
    Ok(RemNoteSettings {
        mode: input.mode,
        url,
        tools,
    })
}

/// RemNote access for a run, or an error if it's switched on but incomplete.
fn remnote_access(settings: &AiSettings, secrets: &Secrets) -> AppResult<Option<RemNoteAccess>> {
    match settings.remnote.mode {
        RemNoteMode::Off => Ok(None),
        RemNoteMode::Server => {
            let token = secrets.remnote_token()?.ok_or_else(|| {
                invalid("O RemNote está ligado, mas falta o token. Informe-o em Configurações › RemNote.")
            })?;
            if settings.remnote.tools.is_empty() {
                return Err(invalid(
                    "Aprove ao menos uma ferramenta de leitura do RemNote em Configurações (use “Testar conexão”).",
                ));
            }
            Ok(Some(RemNoteAccess {
                url: settings.remnote.url.clone(),
                token,
                tools: settings.remnote.tools.clone(),
            }))
        }
    }
}

/// Sources a job may use, chosen per run (spec §3.2).
#[derive(Debug, Clone, Copy, Default)]
pub struct Sources {
    pub remnote: bool,
    pub web: bool,
}

/// Builds the runner spec for `config` (a role's settings, or the user's override of them).
pub fn job_spec(
    settings: &AiSettings,
    secrets: &Secrets,
    clis: &ResolvedClis,
    config: &RoleConfig,
    schema: serde_json::Value,
    sources: Sources,
    attachments: Vec<PathBuf>,
) -> AppResult<JobSpec> {
    let cli = clis.require(config.agent)?.to_path_buf();
    let remnote = if sources.remnote {
        remnote_access(settings, secrets)?
    } else {
        None
    };
    let spec = JobSpec::new(
        config.agent,
        cli,
        config.model.clone(),
        config.effort,
        schema,
    )
    .with_sources(attachments, sources.web, remnote)
    .with_fast(config.fast);
    Ok(match (config.agent, &clis.pi_agent_dir) {
        (Agent::Pi, Some(agent_dir)) => spec.with_agent_dir(agent_dir.clone()),
        _ => spec,
    })
}

#[cfg(test)]
mod tests;
