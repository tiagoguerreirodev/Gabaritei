//! Pi's catalog source: `pi --list-models openai-codex`, run with the app's own agent folder.
//!
//! Pi prints a table (`provider model context max-out thinking images`), one model per line.
//! The columns are found from the header line, and rows of other providers are skipped, because
//! the argument is a fuzzy search and not a provider filter (`docs/ai-cli.md`). Pi 1.7 has no
//! Fast tier.

use std::path::PathBuf;
use std::time::Duration;

use super::{AgentCatalog, CatalogSource, CatalogStatus, ModelOption};
use crate::ai::agent::{Agent, Effort};
use crate::ai::discovery;
use crate::ai::settings::CliPaths;

const PROVIDER: &str = "openai-codex";
const MAX_OUTPUT: u64 = 1 << 20;
const TIMEOUT: Duration = Duration::from_secs(20);

/// Reads the model list from the `pi` CLI.
pub struct PiSource {
    agent_dir: PathBuf,
}

impl PiSource {
    pub fn new(agent_dir: PathBuf) -> Self {
        Self { agent_dir }
    }
}

/// The models in `pi --list-models` output for the provider.
pub(super) fn parse_models(table: &str) -> Result<Vec<ModelOption>, String> {
    let mut lines = table.lines();
    let header: Vec<&str> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    let column = |name: &str| header.iter().position(|title| *title == name);
    let (Some(provider), Some(model)) = (column("provider"), column("model")) else {
        return Err("no header".to_owned());
    };
    let thinking = column("thinking");
    let models: Vec<ModelOption> = lines
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|cells| cells.get(provider) == Some(&PROVIDER))
        .filter_map(|cells| {
            let id = (*cells.get(model)?).to_owned();
            let reasons = thinking.and_then(|index| cells.get(index)) != Some(&"no");
            Some(ModelOption {
                label: id.clone(),
                id,
                // Listed explicitly: an empty list would borrow the efforts of other models.
                efforts: if reasons {
                    Effort::ALL.to_vec()
                } else {
                    vec![Effort::Off]
                },
                supports_fast: false,
            })
        })
        .collect();
    if models.is_empty() {
        return Err("no models".to_owned());
    }
    Ok(models)
}

impl CatalogSource for PiSource {
    fn agent(&self) -> Agent {
        Agent::Pi
    }

    fn load(&self, cli_paths: &CliPaths) -> AgentCatalog {
        let custom = cli_paths.get(Agent::Pi).map(std::path::Path::new);
        let Some(cli) = discovery::find_cli(Agent::Pi, custom) else {
            return unavailable("O Pi não foi encontrado. Confira Configurações › Agentes.");
        };
        let Some(output) = discovery::capture_with_env(
            &cli,
            &["--list-models", PROVIDER],
            &[(discovery::PI_AGENT_DIR_ENV, self.agent_dir.as_path())],
            MAX_OUTPUT,
            TIMEOUT,
        )
        .filter(|output| output.success) else {
            return unavailable("Não foi possível ler a lista de modelos do Pi.");
        };
        match parse_models(&output.stdout) {
            Ok(models) => AgentCatalog {
                agent: Agent::Pi,
                status: CatalogStatus::Ready,
                models,
            },
            Err(_) => unavailable(
                "O Pi não listou modelos. Entre com sua conta ChatGPT em Configurações › Agentes.",
            ),
        }
    }
}

fn unavailable(reason: &str) -> AgentCatalog {
    AgentCatalog {
        agent: Agent::Pi,
        status: CatalogStatus::Unavailable {
            reason: reason.to_owned(),
        },
        models: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::catalog::{Catalog, RoleChange};
    use crate::ai::roles::RoleConfig;

    const LISTING: &str = "provider      model          context  max-out  thinking  images\n\
        openai-codex  gpt-6.2-sol    400K     128K     yes       yes\n\
        openai-codex  gpt-mini       128K     16K      no        no\n\
        other-codex   gpt-other      128K     16K      yes       no\n";

    #[test]
    fn pi_catalog_parses_list_models() {
        let models = parse_models(LISTING).unwrap();
        assert_eq!(
            models,
            vec![
                ModelOption {
                    id: "gpt-6.2-sol".into(),
                    label: "gpt-6.2-sol".into(),
                    efforts: Effort::ALL.to_vec(),
                    supports_fast: false,
                },
                ModelOption {
                    id: "gpt-mini".into(),
                    label: "gpt-mini".into(),
                    efforts: vec![Effort::Off],
                    supports_fast: false,
                },
            ]
        );
    }

    #[test]
    fn pi_thinking_model_keeps_every_level_beside_a_model_without_thinking() {
        let catalog = Catalog {
            agents: vec![AgentCatalog {
                agent: Agent::Pi,
                status: CatalogStatus::Ready,
                models: parse_models(LISTING).unwrap(),
            }],
        };
        let config = RoleConfig {
            agent: Agent::Pi,
            model: "gpt-6.2-sol".to_owned(),
            effort: Effort::Xhigh,
            fast: false,
        };
        let change = RoleChange::Agent { agent: Agent::Pi };

        assert_eq!(catalog.role_options(&config).efforts, Effort::ALL.to_vec());
        assert_eq!(catalog.change_role(&config, &change).effort, Effort::Xhigh);
    }

    #[test]
    fn pi_catalog_refuses_output_without_models() {
        assert!(parse_models("No models available. Use /login ...").is_err());
        assert!(parse_models("").is_err());
    }
}
