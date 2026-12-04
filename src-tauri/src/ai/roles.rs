//! The four AI roles and the agent, model and effort each one uses (spec §2 decision 2, §4.1).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{Agent, Effort};
use super::catalog::{self, CatalogCache};
use super::generate::GenerateRequest;
use super::settings;
use crate::db::Database;
use crate::error::AppResult;

/// Model every role starts with (the owner's choice: GPT-6.2-Sol on Pi, extra-high thinking).
pub const DEFAULT_MODEL: &str = "gpt-6.2-sol";

/// What an AI job is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Role {
    Generate,
    BlindCheck,
    Recheck,
    Explain,
}

impl Role {
    pub const ALL: [Role; 4] = [
        Role::Generate,
        Role::BlindCheck,
        Role::Recheck,
        Role::Explain,
    ];

    /// pt-BR name shown in Configurações.
    pub fn label(self) -> &'static str {
        match self {
            Self::Generate => "Gerar questões",
            Self::BlindCheck => "Conferência às cegas",
            Self::Recheck => "Revisão sob demanda",
            Self::Explain => "Explicação sob demanda",
        }
    }
}

/// Agent, model and effort for one role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoleConfig {
    pub agent: Agent,
    pub model: String,
    pub effort: Effort,
    /// Run in the agent's Fast Mode. Roles saved before this existed load as `false`.
    #[serde(default)]
    pub fast: bool,
}

impl RoleConfig {
    pub(crate) fn default_config() -> Self {
        Self {
            agent: Agent::Pi,
            model: DEFAULT_MODEL.to_owned(),
            effort: Effort::Xhigh,
            fast: false,
        }
    }
}

/// The configuration of every role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoleSettings {
    pub generate: RoleConfig,
    pub blind_check: RoleConfig,
    pub recheck: RoleConfig,
    pub explain: RoleConfig,
}

impl Default for RoleSettings {
    /// Every role starts on Pi with `gpt-6.2-sol` at extra-high thinking.
    fn default() -> Self {
        Self {
            generate: RoleConfig::default_config(),
            blind_check: RoleConfig::default_config(),
            recheck: RoleConfig::default_config(),
            explain: RoleConfig::default_config(),
        }
    }
}

impl RoleSettings {
    pub fn get(&self, role: Role) -> &RoleConfig {
        match role {
            Role::Generate => &self.generate,
            Role::BlindCheck => &self.blind_check,
            Role::Recheck => &self.recheck,
            Role::Explain => &self.explain,
        }
    }

    pub(crate) fn resolve<'a>(
        &'a self,
        role: Role,
        override_config: Option<&'a RoleConfig>,
    ) -> &'a RoleConfig {
        override_config.unwrap_or_else(|| self.get(role))
    }

    pub fn all_roles(&self) -> impl Iterator<Item = (Role, &RoleConfig)> {
        Role::ALL.into_iter().map(|role| (role, self.get(role)))
    }
}

/// Roles as an older build saved them, when Claude Code and Codex were agents too.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredRoleSettings {
    generate: StoredRoleConfig,
    blind_check: StoredRoleConfig,
    recheck: StoredRoleConfig,
    explain: StoredRoleConfig,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredRoleConfig {
    agent: StoredAgent,
    model: String,
    effort: Effort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum StoredAgent {
    Claude,
    Codex,
    Pi,
}

impl StoredRoleSettings {
    /// Moves the roles onto Pi. A Codex role keeps its model and effort (Pi has no Fast Mode); a
    /// Claude role has no OpenAI model, so it gets the default. The flag says whether any role
    /// was not on Pi yet.
    pub(crate) fn into_pi(self) -> (RoleSettings, bool) {
        let roles = [
            &self.generate,
            &self.blind_check,
            &self.recheck,
            &self.explain,
        ];
        let changed = roles.iter().any(|role| role.agent != StoredAgent::Pi);
        let settings = RoleSettings {
            generate: self.generate.into_pi(),
            blind_check: self.blind_check.into_pi(),
            recheck: self.recheck.into_pi(),
            explain: self.explain.into_pi(),
        };
        (settings, changed)
    }
}

impl StoredRoleConfig {
    fn into_pi(self) -> RoleConfig {
        match self.agent {
            StoredAgent::Claude => RoleConfig::default_config(),
            StoredAgent::Codex | StoredAgent::Pi => RoleConfig {
                agent: Agent::Pi,
                model: self.model,
                effort: self.effort,
                fast: false,
            },
        }
    }
}

/// Validates a generation form and the models it selected before its worker starts.
pub(crate) fn validate_generation(
    db: &Database,
    cache: &CatalogCache,
    request: &mut GenerateRequest,
) -> AppResult<()> {
    request.validate()?;
    validate_roles(
        db,
        cache,
        &[
            (Role::Generate, request.generator.as_ref()),
            (Role::BlindCheck, request.checker.as_ref()),
        ],
    )
}

pub(crate) fn validate_saved_role(
    db: &Database,
    cache: &CatalogCache,
    role: Role,
) -> AppResult<()> {
    validate_roles(db, cache, &[(role, None)])
}

/// Uses lists that are already loaded, so pre-checks never start a CLI.
fn validate_roles(
    db: &Database,
    cache: &CatalogCache,
    choices: &[(Role, Option<&RoleConfig>)],
) -> AppResult<()> {
    let (cli_paths, saved) =
        db.with(|conn| Ok((settings::load_cli_paths(conn)?, settings::load_roles(conn)?)))?;
    let configs: Vec<_> = choices
        .iter()
        .map(|&(role, choice)| (saved.resolve(role, choice), role.label()))
        .collect();
    catalog::ensure_cached_listed(cache, &cli_paths, &configs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_defaults_to_pi_gpt_6_2_sol_at_extra_high() {
        let settings = RoleSettings::default();
        for (role, config) in settings.all_roles() {
            assert_eq!(config.agent, Agent::Pi, "{role:?}");
            assert_eq!(config.model, "gpt-6.2-sol", "{role:?}");
            assert_eq!(config.effort, Effort::Xhigh, "{role:?}");
        }
    }

    #[test]
    fn old_saved_roles_without_fast_load_as_false() {
        let config: RoleConfig =
            serde_json::from_str(r#"{"agent":"codex","model":"m","effort":"low"}"#).unwrap();
        assert!(!config.fast);
        assert!(!RoleConfig::default_config().fast);
    }

    #[test]
    fn roles_serialize_as_snake_case_keys() {
        assert_eq!(
            serde_json::to_value(Role::BlindCheck).unwrap(),
            "blind_check"
        );
        let json = serde_json::to_value(RoleSettings::default()).unwrap();
        assert!(json.get("blindCheck").is_some());
    }
}
