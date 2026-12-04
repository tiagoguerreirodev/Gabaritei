use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use crate::ai::roles::RoleConfig;
use crate::ai::settings::CliPaths;

/// A source that counts how often it is asked and answers with a fixed catalog.
struct FakeSource {
    agent: Agent,
    loads: Arc<AtomicUsize>,
    delay: Duration,
    result: AgentCatalog,
}

impl CatalogSource for FakeSource {
    fn agent(&self) -> Agent {
        self.agent
    }

    fn load(&self, _cli_paths: &CliPaths) -> AgentCatalog {
        self.loads.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.delay);
        self.result.clone()
    }
}

fn ready(agent: Agent, id: &str) -> AgentCatalog {
    AgentCatalog {
        agent,
        status: CatalogStatus::Ready,
        models: vec![ModelOption {
            id: id.to_owned(),
            label: id.to_owned(),
            efforts: vec![Effort::Low, Effort::High],
            supports_fast: false,
        }],
    }
}

fn cache_with(result: AgentCatalog, delay: Duration) -> (CatalogCache, Arc<AtomicUsize>) {
    let loads = Arc::new(AtomicUsize::new(0));
    let source = FakeSource {
        agent: result.agent,
        loads: Arc::clone(&loads),
        delay,
        result,
    };
    (CatalogCache::new(vec![Box::new(source)]), loads)
}

#[test]
fn get_loads_each_source_once() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    let first = cache.get(&CliPaths::default());
    let second = cache.get(&CliPaths::default());
    assert_eq!(first, second);
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    assert_eq!(first.agents[0].models[0].id, "m1");
}

#[test]
fn refresh_loads_again() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    cache.get(&CliPaths::default());
    cache.refresh(&CliPaths::default());
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[test]
fn concurrent_refreshes_share_one_load() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::from_millis(150));
    let cache = Arc::new(cache);
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let cache = Arc::clone(&cache);
            std::thread::spawn(move || cache.refresh(&CliPaths::default()))
        })
        .collect();
    let results: Vec<Catalog> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    assert_eq!(results[0], results[1]);
}

#[test]
fn unavailable_source_is_kept_in_the_result_not_an_error() {
    let unavailable = AgentCatalog {
        agent: Agent::Pi,
        status: CatalogStatus::Unavailable {
            reason: "O Pi não informa a lista de modelos; digite o nome.".to_owned(),
        },
        models: Vec::new(),
    };
    let (cache, _) = cache_with(unavailable.clone(), Duration::ZERO);
    let catalog = cache.get(&CliPaths::default());
    assert_eq!(catalog.agents, vec![unavailable]);
}

#[test]
fn catalog_reloads_only_when_asked() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    let paths = CliPaths::default();
    catalog(&cache, &paths, false);
    catalog(&cache, &paths, false);
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    catalog(&cache, &paths, true);
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

// ---- ensure_listed ------------------------------------------------------------------------

fn role(agent: Agent, model: &str, effort: Effort) -> RoleConfig {
    RoleConfig {
        agent,
        model: model.to_owned(),
        effort,
        fast: false,
    }
}

fn catalog_of(agent_catalog: AgentCatalog) -> Catalog {
    Catalog {
        agents: vec![agent_catalog],
    }
}

#[test]
fn run_is_allowed_for_a_listed_model_and_effort() {
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "m1", Effort::High);
    assert!(ensure_listed(&catalog, &config, "Gerar questões").is_ok());
}

#[test]
fn run_is_blocked_for_a_model_the_catalog_no_longer_lists() {
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "gone", Effort::Low);
    let error = ensure_listed(&catalog, &config, "Gerar questões").unwrap_err();
    let message = error.to_string();
    assert!(message.contains("gone"), "{message}");
    assert!(message.contains("não está mais disponível"), "{message}");
}

#[test]
fn run_is_blocked_for_an_effort_the_model_does_not_support() {
    // `ready` offers Low and High only.
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "m1", Effort::Max);
    let error = ensure_listed(&catalog, &config, "Gerar questões").unwrap_err();
    assert!(error.to_string().contains("esforço"), "{error}");
}

#[test]
fn run_is_allowed_for_any_model_when_the_catalog_is_unavailable() {
    let unavailable = AgentCatalog {
        agent: Agent::Pi,
        status: CatalogStatus::Unavailable {
            reason: "x".to_owned(),
        },
        models: Vec::new(),
    };
    let config = role(Agent::Pi, "qualquer-modelo", Effort::Max);
    assert!(ensure_listed(&catalog_of(unavailable), &config, "Gerar questões").is_ok());
}

#[test]
fn a_model_listed_without_efforts_accepts_any_effort() {
    let mut agent_catalog = ready(Agent::Pi, "m1");
    agent_catalog.models[0].efforts.clear();
    let config = role(Agent::Pi, "m1", Effort::Max);
    assert!(ensure_listed(&catalog_of(agent_catalog), &config, "Gerar questões").is_ok());
}

#[test]
fn run_is_allowed_when_the_agent_is_missing_from_the_catalog() {
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "m1", Effort::High);
    assert!(ensure_listed(&catalog, &config, "Gerar questões").is_ok());
}

#[test]
fn cached_is_empty_until_the_lists_are_loaded() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    assert!(cache.cached(&CliPaths::default()).is_none());
    assert_eq!(loads.load(Ordering::SeqCst), 0);
    cache.get(&CliPaths::default());
    assert!(cache.cached(&CliPaths::default()).is_some());
}

#[test]
fn loaded_lists_block_a_stale_role_and_unloaded_ones_never_load_anything() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    let stale = role(Agent::Pi, "gone", Effort::Low);
    let listed = role(Agent::Pi, "m1", Effort::Low);

    // Nothing loaded yet: no check, and no CLI call from a command that must not block.
    assert!(
        ensure_cached_listed(&cache, &CliPaths::default(), &[(&stale, "Gerar questões")]).is_ok()
    );
    assert_eq!(loads.load(Ordering::SeqCst), 0);

    cache.get(&CliPaths::default());
    assert!(
        ensure_cached_listed(&cache, &CliPaths::default(), &[(&listed, "Gerar questões")]).is_ok()
    );
    let error = ensure_cached_listed(
        &cache,
        &CliPaths::default(),
        &[
            (&listed, "Gerar questões"),
            (&stale, "Conferência às cegas"),
        ],
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("Conferência às cegas"),
        "{error}"
    );
}

#[test]
fn cached_does_not_wait_for_a_load_in_progress() {
    let (cache, _) = cache_with(ready(Agent::Pi, "m1"), Duration::from_millis(400));
    let cache = Arc::new(cache);
    let loading = {
        let cache = Arc::clone(&cache);
        std::thread::spawn(move || cache.get(&CliPaths::default()))
    };
    std::thread::sleep(Duration::from_millis(80));
    let started = std::time::Instant::now();
    assert!(cache.cached(&CliPaths::default()).is_none());
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "cached() waited {:?} for the load",
        started.elapsed()
    );
    loading.join().unwrap();
    assert!(cache.cached(&CliPaths::default()).is_some());
}

#[test]
fn clear_forgets_the_lists_so_the_next_get_reads_them_again() {
    let (cache, loads) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    cache.get(&CliPaths::default());
    cache.clear();
    assert!(cache.cached(&CliPaths::default()).is_none());
    cache.get(&CliPaths::default());
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

fn fast_catalog(supports_fast: bool) -> Catalog {
    let mut agent_catalog = ready(Agent::Pi, "m1");
    agent_catalog.models[0].supports_fast = supports_fast;
    catalog_of(agent_catalog)
}

#[test]
fn fast_is_refused_for_a_listed_model_without_a_fast_tier() {
    let mut config = role(Agent::Pi, "m1", Effort::Low);
    config.fast = true;
    let error = ensure_listed(&fast_catalog(false), &config, "Gerar questões").unwrap_err();
    assert!(error.to_string().contains("modo rápido"), "{error}");
}

#[test]
fn fast_is_allowed_for_a_model_with_a_fast_tier() {
    let mut config = role(Agent::Pi, "m1", Effort::Low);
    config.fast = true;
    assert!(ensure_listed(&fast_catalog(true), &config, "Gerar questões").is_ok());
}

#[test]
fn fast_is_allowed_when_the_list_is_unavailable() {
    let mut config = role(Agent::Pi, "opus", Effort::Low);
    config.fast = true;
    let unavailable = AgentCatalog {
        agent: Agent::Pi,
        status: CatalogStatus::Unavailable {
            reason: "x".to_owned(),
        },
        models: Vec::new(),
    };
    assert!(ensure_listed(&catalog_of(unavailable), &config, "Gerar questões").is_ok());
}

#[test]
fn a_catalog_for_an_old_cli_path_does_not_supply_editor_choices() {
    let (cache, _) = cache_with(ready(Agent::Pi, "m1"), Duration::ZERO);
    cache.get(&CliPaths::default());
    let changed = CliPaths {
        pi: Some("/opt/new-pi".into()),
    };
    let config = role(Agent::Pi, "new-model", Effort::Low);

    assert_eq!(
        cache.role_options(&changed, &config),
        Catalog::default().role_options(&config)
    );
}

#[test]
fn fallback_efforts_offer_every_effort() {
    assert_eq!(fallback_efforts(), Effort::ALL);
}

#[test]
fn fast_stays_hidden_because_pi_has_no_fast_tier() {
    let config = role(Agent::Pi, "m1", Effort::Low);

    assert!(!Catalog::default().role_options(&config).show_fast);
}

#[test]
fn a_model_with_no_efforts_offers_other_models_efforts_in_rank_order() {
    let mut list = ready(Agent::Pi, "bare");
    list.models[0].efforts.clear();
    list.models.extend([
        ModelOption {
            id: "a".into(),
            label: "A".into(),
            efforts: vec![Effort::Max, Effort::Medium],
            supports_fast: false,
        },
        ModelOption {
            id: "b".into(),
            label: "B".into(),
            efforts: vec![Effort::High, Effort::Medium],
            supports_fast: false,
        },
    ]);
    let config = role(Agent::Pi, "bare", Effort::Max);

    assert_eq!(
        catalog_of(list).role_options(&config).efforts,
        [Effort::Medium, Effort::High, Effort::Max]
    );
}

#[test]
fn model_switch_keeps_a_supported_effort() {
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "old", Effort::High);
    let next = catalog.change_role(&config, &RoleChange::Model { model: "m1".into() });

    assert_eq!(next, role(Agent::Pi, "m1", Effort::High));
}

#[test]
fn an_equidistant_effort_switch_chooses_the_higher_effort() {
    let catalog = catalog_of(ready(Agent::Pi, "m1"));
    let config = role(Agent::Pi, "old", Effort::Medium);
    let next = catalog.change_role(&config, &RoleChange::Model { model: "m1".into() });

    assert_eq!(next.effort, Effort::High);
}

#[test]
fn agent_switch_without_a_list_leaves_the_model_for_the_user_to_type() {
    let config = role(Agent::Pi, "m1", Effort::Max);
    let next = Catalog::default().change_role(&config, &RoleChange::Agent { agent: Agent::Pi });

    assert_eq!(next, role(Agent::Pi, "", Effort::Max));
}

#[test]
fn a_model_typed_without_a_list_keeps_its_effort() {
    let catalog = Catalog::default();
    let config = role(Agent::Pi, "old", Effort::Max);

    let next = catalog.change_role(
        &config,
        &RoleChange::Model {
            model: "new".into(),
        },
    );
    assert_eq!(next, role(Agent::Pi, "new", Effort::Max));
}
