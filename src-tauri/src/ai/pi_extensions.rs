//! The Pi extensions the app depends on, installed into the app's own Pi agent folder.
//!
//! Every extension is pinned to one version: `pi install` is always given the full spec, so a
//! newer release never replaces the one that was checked (`docs/ai-cli.md`, Pi §11).

use std::path::Path;
use std::time::Duration;

use super::discovery::{PI_AGENT_DIR_ENV, capture_with_env};
use crate::error::{AppError, AppResult};

/// Web search and structured output for Pi, with the versions that were verified.
pub const PI_EXTENSIONS: &[&str] = &["npm:pi-web-search@1.7.0", "npm:@nqbao/pi-json-schema@0.1.1"];

/// Shown when a run is asked for while an extension is missing.
pub const EXTENSIONS_MISSING_MESSAGE: &str =
    "Instale as extensões do Pi em Configurações › Agentes.";

const LIST_TIMEOUT: Duration = Duration::from_secs(30);
/// `pi install` runs `npm install`, which pulled 88 packages for `pi-json-schema`.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(600);
const OUTPUT_LIMIT: u64 = 1 << 20;

/// Installs every extension that `pi list` does not show, always at its pinned version.
pub fn install(cli: &Path, agent_dir: &Path) -> AppResult<()> {
    for spec in missing(cli, agent_dir)? {
        let installed = run_pi(cli, agent_dir, &["install", &spec], INSTALL_TIMEOUT)?;
        if !installed.success {
            return Err(AppError::Invalid(format!(
                "Não foi possível instalar a extensão do Pi {spec}. Confira a internet e o Node."
            )));
        }
    }
    Ok(())
}

/// The pinned extensions that are not installed yet, in the order of [`PI_EXTENSIONS`].
pub fn missing(cli: &Path, agent_dir: &Path) -> AppResult<Vec<String>> {
    let listed = run_pi(cli, agent_dir, &["list"], LIST_TIMEOUT)?;
    if !listed.success {
        return Err(AppError::Invalid(
            "Não foi possível listar as extensões do Pi.".to_owned(),
        ));
    }
    Ok(PI_EXTENSIONS
        .iter()
        .filter(|spec| !listed.stdout.lines().any(|line| line.trim() == **spec))
        .map(|spec| (*spec).to_owned())
        .collect())
}

/// Refuses a run while an extension is missing.
// Called by the Pi runner once Pi runs jobs; until then only tests use it.
#[allow(dead_code)]
pub fn ensure_installed(cli: &Path, agent_dir: &Path) -> AppResult<()> {
    if missing(cli, agent_dir)?.is_empty() {
        return Ok(());
    }
    Err(AppError::Invalid(EXTENSIONS_MISSING_MESSAGE.to_owned()))
}

fn run_pi(
    cli: &Path,
    agent_dir: &Path,
    args: &[&str],
    timeout: Duration,
) -> AppResult<super::discovery::Captured> {
    capture_with_env(
        cli,
        args,
        &[(PI_AGENT_DIR_ENV, agent_dir)],
        OUTPUT_LIMIT,
        timeout,
    )
    .ok_or_else(|| AppError::Invalid("Não foi possível executar o Pi.".to_owned()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::ai::runner::tests::write_script;

    /// A fake `pi` that keeps what was installed in `<agent dir>/installed`, one spec per line,
    /// and records each `install` call in `<agent dir>/calls`.
    fn fake_pi(dir: &Path) -> std::path::PathBuf {
        write_script(
            dir,
            "pi",
            r#"installed="$PI_CODING_AGENT_DIR/installed"
case "$1" in
  list) echo "User packages:"; [ -f "$installed" ] && sed 's/^/  /' "$installed"; exit 0;;
  install) echo "$2" >> "$installed"; echo "$*" >> "$PI_CODING_AGENT_DIR/calls";;
esac"#,
        )
    }

    fn agent_dir(root: &Path) -> std::path::PathBuf {
        let dir = root.join("agent");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_lists_extensions_not_installed() {
        let root = tempfile::tempdir().unwrap();
        let cli = fake_pi(root.path());
        let dir = agent_dir(root.path());
        std::fs::write(dir.join("installed"), "npm:pi-web-search@1.7.0\n").unwrap();

        assert_eq!(
            missing(&cli, &dir).unwrap(),
            vec!["npm:@nqbao/pi-json-schema@0.1.1".to_owned()]
        );
    }

    #[test]
    fn an_extension_at_another_version_counts_as_missing() {
        let root = tempfile::tempdir().unwrap();
        let cli = fake_pi(root.path());
        let dir = agent_dir(root.path());
        std::fs::write(dir.join("installed"), "npm:pi-web-search@1.6.0\n").unwrap();

        assert_eq!(missing(&cli, &dir).unwrap().len(), 2);
    }

    #[test]
    fn install_installs_each_pinned_version() {
        let root = tempfile::tempdir().unwrap();
        let cli = fake_pi(root.path());
        let dir = agent_dir(root.path());

        install(&cli, &dir).unwrap();

        let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
        assert_eq!(
            calls,
            "install npm:pi-web-search@1.7.0\ninstall npm:@nqbao/pi-json-schema@0.1.1\n"
        );
        assert!(missing(&cli, &dir).unwrap().is_empty());
    }

    #[test]
    fn install_skips_extensions_already_installed() {
        let root = tempfile::tempdir().unwrap();
        let cli = fake_pi(root.path());
        let dir = agent_dir(root.path());
        std::fs::write(dir.join("installed"), "npm:pi-web-search@1.7.0\n").unwrap();

        install(&cli, &dir).unwrap();

        let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
        assert_eq!(calls, "install npm:@nqbao/pi-json-schema@0.1.1\n");
    }

    #[test]
    fn a_failed_install_says_which_extension() {
        let root = tempfile::tempdir().unwrap();
        let cli = write_script(
            root.path(),
            "pi",
            r#"case "$1" in list) echo "User packages:";; install) exit 1;; esac"#,
        );

        let error = install(&cli, &agent_dir(root.path())).unwrap_err();

        assert_eq!(
            error.to_string(),
            "Não foi possível instalar a extensão do Pi npm:pi-web-search@1.7.0. \
             Confira a internet e o Node."
        );
    }

    #[test]
    fn a_run_is_refused_while_extensions_are_missing() {
        let root = tempfile::tempdir().unwrap();
        let cli = fake_pi(root.path());
        let dir = agent_dir(root.path());

        let error = ensure_installed(&cli, &dir).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Instale as extensões do Pi em Configurações › Agentes."
        );

        install(&cli, &dir).unwrap();
        ensure_installed(&cli, &dir).unwrap();
    }
}
