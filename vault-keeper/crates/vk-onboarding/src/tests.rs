use super::*;
use std::path::PathBuf;

fn presets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets")
}

fn q() -> Questionnaire {
    let yaml = std::fs::read_to_string(presets().join("questionnaire.yaml")).unwrap();
    Questionnaire::parse(&yaml).unwrap()
}

fn choice(ids: &[&str]) -> Answer {
    Answer::Choices(ids.iter().map(|s| s.to_string()).collect())
}

#[test]
fn shipped_questionnaire_is_valid_and_presets_exist() {
    let q = q();
    assert!(q.validate(Some(&presets())).is_empty(), "{:?}", q.validate(Some(&presets())));
    assert!(q.questions.len() >= 10);
    assert_eq!(q.questions.last().unwrap().id, CUSTOM_NEEDS_ID);
}

#[test]
fn every_preset_parses_and_merges_into_valid_profile() {
    for dir in ["profiles", "providers"] {
        for e in std::fs::read_dir(presets().join(dir)).unwrap().flatten() {
            let t = std::fs::read_to_string(e.path()).unwrap();
            let frag: toml::Value = toml::from_str(&t).unwrap_or_else(|x| panic!("{}: {x}", e.path().display()));
            let mut base = toml::Value::try_from(Profile::default()).unwrap();
            set_path(&mut base, "vaults.main.path", toml::Value::String("/tmp/v".into())).unwrap();
            merge(&mut base, frag);
            Profile::parse(&toml::to_string(&base).unwrap()).unwrap_or_else(|x| panic!("{}: {x}", e.path().display()));
        }
    }
}

#[test]
fn branching_and_only_if() {
    let q = q();
    let mut a = Answers::new();
    a.insert("llm_mode".into(), choice(&["api"]));
    assert_eq!(q.next_after(Some("llm_mode"), &a).unwrap().id, "api_provider");
    a.insert("api_provider".into(), choice(&["anthropic"]));
    assert_eq!(q.next_after(Some("api_provider"), &a).unwrap().id, "sensitivity");
    // sans « agent », la question agent_choice est sautée dans l'ordre linéaire
    let mut b = Answers::new();
    b.insert("llm_mode".into(), choice(&["none"]));
    assert_eq!(q.next_after(Some("llm_mode"), &b).unwrap().id, "sensitivity");
    assert_eq!(q.next_after(None, &b).unwrap().id, "vault_path");
}

#[test]
fn full_run_builds_expected_profile() {
    let q = q();
    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/MonCoffre".into()));
    a.insert("usage".into(), choice(&["cours", "perso"]));
    a.insert("structure".into(), choice(&["keep"]));
    a.insert("llm_mode".into(), choice(&["local"]));
    a.insert("local_model".into(), Answer::Free("llama3.2:3b".into()));
    a.insert("sensitivity".into(), choice(&["private"]));
    a.insert("automation".into(), choice(&["auto"]));
    a.insert("file_types".into(), choice(&["office"]));
    a.insert("watch_dir".into(), Answer::Free("/tmp/inbox".into()));
    a.insert("language".into(), choice(&["fr"]));
    a.insert("budget".into(), Answer::Free("3,5".into()));
    let p = q.build_profile(&a, &presets(), None).unwrap();
    let v = p.vault("main").unwrap();
    assert_eq!(v.path, "/tmp/MonCoffre");
    assert!(v.folders.contains_key("01-Cours") && v.folders.contains_key("21-Administratif"));
    assert_eq!(v.sensitivity_of("21-Administratif/x"), vk_types::Sensitivity::Secret);
    assert_eq!(v.policy, vk_types::ReviewPolicy::Auto);
    assert_eq!(p.llm.policy, vk_config::LlmPolicy::LocalOnly);
    assert_eq!(p.provider("ollama").unwrap().model_fast.as_deref(), Some("llama3.2:3b"));
    assert_eq!(p.watchers[0].include.len(), 5);
    assert_eq!(p.llm.monthly_budget, Some(3.5));
    assert!(p.routing.rules.len() >= 2);
}

#[test]
fn empty_watch_dir_means_no_watcher() {
    let q = q();
    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
    a.insert("file_types".into(), choice(&["pdf"]));
    let p = q.build_profile(&a, &presets(), None).unwrap();
    assert!(p.watchers.is_empty());
}

#[test]
fn rejects_unknown_option_and_traversal_preset() {
    let q = q();
    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
    a.insert("usage".into(), choice(&["hack"]));
    assert!(q.build_profile(&a, &presets(), None).is_err());
    let bad = Questionnaire::parse(
        "- id: x\n  question: q\n  kind: single\n  options:\n    - { id: a, label: a, effects: [{ preset: ../../etc/passwd }] }\n",
    )
    .unwrap();
    assert!(!bad.validate(Some(&presets())).is_empty());
    let mut a = Answers::new();
    a.insert("x".into(), choice(&["a"]));
    assert!(bad.build_profile(&a, &presets(), None).is_err());
}

#[test]
fn invalid_yaml_structures_rejected() {
    assert!(Questionnaire::parse("- id: a\n  question: q\n  kind: single\n").is_err(), "single sans option");
    assert!(Questionnaire::parse("- id: a\n  question: q\n  kind: text\n- id: a\n  question: q\n  kind: text\n").is_err(), "doublon");
    assert!(Questionnaire::parse("- id: a\n  question: q\n  kind: single\n  options: [{id: o, label: o}]\n  next: {o: zzz}\n").is_err());
}

#[test]
fn custom_needs_is_anonymised() {
    let mut p = Profile::default();
    p.vaults.push(toml::from_str("id='main'\npath='/Users/moi/Secret/Coffre'\n").unwrap());
    let docs = extending_index(&presets().join("../docs/extending"));
    let md = custom_needs_md("Je veux importer des .epub", &p, &docs);
    assert!(!md.contains("/Users/moi"));
    assert!(md.contains("Je veux importer des .epub"));
    assert!(md.contains("## Prompt à coller"));
    if !docs.is_empty() {
        assert!(md.contains("add-converter.md"));
    }
}

#[test]
fn rerun_preserves_existing_vaults_and_remaps_non_main() {
    let q = q();
    let mut base = Profile::default();
    base.vaults.push(toml::from_str("id='AgentMemory'\npath='/tmp/mem'\n").unwrap());
    base.vaults.push(toml::from_str("id='PersonalVault'\npath='/tmp/perso'\n").unwrap());
    base.default_vault = Some("PersonalVault".into());
    base.routing.rules.push(toml::from_str("pattern='custom-rule'\naction='inbox'").unwrap());

    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/perso".into()));
    a.insert("usage".into(), choice(&["cours"]));
    a.insert("llm_mode".into(), choice(&["none"]));

    let p = q.build_profile(&a, &presets(), Some(&base)).unwrap();
    assert_eq!(p.vaults.len(), 2, "aucun doublon 'main' créé");
    assert!(p.vault("AgentMemory").is_some(), "coffre secondaire conservé");
    assert!(p.vault("PersonalVault").unwrap().folders.contains_key("01-Cours"));
    assert!(p.routing.rules.iter().any(|r| r.pattern == "custom-rule"), "règle existante conservée");
    assert!(p.routing.rules.iter().any(|r| r.vault.as_deref() == Some("PersonalVault")));
}

#[test]
fn anonymize_profile_blocks_all_canaries_and_keeps_diagnostics() {
    use vk_config::{
        BudgetCfg, BudgetMode, FolderCfg, GraphGroup, LlmPolicy, LlmRoute, NoteTypeCfg, ProviderCfg, RouteReview, RouteWhen, RoutingRule,
        VaultCfg, WatcherCfg,
    };
    use vk_types::{ProviderKind, ReviewPolicy, Sensitivity};

    let mut p = Profile { default_vault: Some("CANARY_VAULT_TWO".into()), ..Profile::default() };
    p.llm.policy = LlmPolicy::CloudFirst;
    p.llm.monthly_budget = Some(12.5);

    let mut v1_folders = BTreeMap::new();
    v1_folders.insert(
        "CANARY_FOLDER_ALPHA".into(),
        FolderCfg {
            color: Some("#38bdf8".into()),
            default_type: Some("CANARY_DEFAULT_TYPE".into()),
            sensitivity: Some(Sensitivity::Secret),
            desc: Some("CANARY_FOLDER_DESC".into()),
        },
    );
    let mut v1_routing = BTreeMap::new();
    v1_routing.insert("distill".into(), "CANARY_PROV_API".into());
    let mut v1_note_types = BTreeMap::new();
    v1_note_types.insert("CANARY_VAULT_NOTETYPE".into(), NoteTypeCfg { required: vec!["CANARY_REQ_FIELD".into()] });

    p.vaults.push(VaultCfg {
        id: "CANARY_VAULT_ONE".into(),
        path: "/Users/CANARY_USER/Documents/CANARY_PATH_ONE".into(),
        archive_dir: "CANARY_ARCHIVE_DIR".into(),
        inbox_dir: "CANARY_INBOX_DIR".into(),
        sensitivity: Sensitivity::Private,
        policy: ReviewPolicy::Review,
        auto_threshold: 0.85,
        git_snapshot: true,
        git_backup: false,
        git_push: false,
        desc: Some("CANARY_VAULT_DESC".into()),
        gardened: true,
        folders: v1_folders,
        graph_groups: vec![GraphGroup { query: "path:CANARY_GRAPH_QUERY".into(), color: "#112233".into() }],
        llm_policy: Some(LlmPolicy::LocalOnly),
        llm_routing: v1_routing,
        note_types: v1_note_types,
    });
    p.vaults.push(VaultCfg {
        id: "CANARY_VAULT_TWO".into(),
        path: "/Users/CANARY_USER/CANARY_PATH_TWO".into(),
        archive_dir: "99-Archives".into(),
        inbox_dir: "00-Inbox".into(),
        sensitivity: Sensitivity::Public,
        policy: ReviewPolicy::Auto,
        auto_threshold: 0.8,
        git_snapshot: false,
        git_backup: false,
        git_push: false,
        desc: None,
        gardened: true,
        folders: BTreeMap::new(),
        graph_groups: vec![],
        llm_policy: None,
        llm_routing: BTreeMap::new(),
        note_types: BTreeMap::new(),
    });

    p.watchers.push(WatcherCfg {
        id: "CANARY_WATCHER_ID".into(),
        path: "/Users/CANARY_USER/CANARY_WATCH_PATH".into(),
        vault: "CANARY_VAULT_ONE".into(),
        pipeline: "CANARY_PIPELINE".into(),
        policy: Some(ReviewPolicy::Review),
        sensitivity: Some(Sensitivity::Private),
        folder: Some("CANARY_WATCHER_FOLDER".into()),
        write_action: None,
        include: vec!["*CANARY_INCLUDE*.pdf".into()],
        exclude: vec!["*CANARY_EXCLUDE*.tmp".into()],
        paused: false,
        mirror: false,
    });

    p.providers.push(ProviderCfg {
        id: "CANARY_PROV_API".into(),
        kind: ProviderKind::Api,
        flavor: Some("anthropic".into()),
        base_url: Some("https://CANARY_INTERNAL_HOST.corp/v1".into()),
        model_fast: Some("claude-haiku-4-5".into()),
        model_smart: Some("claude-sonnet-4-6".into()),
        command: None,
        adapter: None,
        budget: Some(BudgetCfg { daily_tokens: Some(50_000), monthly_cost: Some(7.5), mode: BudgetMode::Hard }),
        timeout_s: 90,
        enabled: true,
        priority: 10,
    });
    p.providers.push(ProviderCfg {
        id: "CANARY_PROV_AGENT".into(),
        kind: ProviderKind::Agent,
        flavor: None,
        base_url: None,
        model_fast: Some("agent-fast".into()),
        model_smart: None,
        command: Some("/Users/CANARY_USER/bin/CANARY_AGENT_BIN".into()),
        adapter: Some("claude-code".into()),
        budget: None,
        timeout_s: 120,
        enabled: false,
        priority: 50,
    });

    p.llm.routing.insert("distill".into(), "CANARY_PROV_API".into());
    p.llm.classifier.provider = Some("CANARY_PROV_API".into());
    p.llm.routes.push(LlmRoute {
        name: "CANARY_ROUTE_NAME".into(),
        when: RouteWhen::default(),
        provider: "CANARY_PROV_API".into(),
        model: Some("claude-sonnet-4-6".into()),
        action: None,
        review: Some(RouteReview { provider: "CANARY_PROV_AGENT".into(), model: None, mode: Default::default() }),
    });

    p.routing.rules.push(RoutingRule {
        pattern: "CANARY_RULE_PATTERN".into(),
        on: "name".into(),
        action: "route".into(),
        vault: Some("CANARY_VAULT_TWO".into()),
        folder: Some("CANARY_RULE_FOLDER".into()),
        note_type: Some("CANARY_RULE_NOTETYPE".into()),
        write_action: None,
    });

    p.redact.extra_patterns.push("CANARY_REDACT_PAT".into());
    p.app.whisper_model = Some("/Users/CANARY_USER/models/CANARY_WHISPER.bin".into());
    p.app.default_pipeline = "CANARY_DEFAULT_PIPELINE".into();

    p.capture.vault = Some("CANARY_VAULT_ONE".into());
    p.capture.prefs_vault = Some("CANARY_VAULT_TWO".into());
    p.capture.prefs_note = "CANARY_PREFS_NOTE".into();
    p.capture.projects_dir = "CANARY_PROJECTS_DIR".into();
    p.capture.sessions_dir = "CANARY_SESSIONS_DIR".into();
    p.capture.runbooks_dir = "CANARY_RUNBOOKS_DIR".into();
    p.capture.architecture_dir = "CANARY_ARCH_DIR".into();
    p.capture.index_note = "CANARY_INDEX_NOTE".into();
    p.capture.milestone_patterns = vec!["CANARY_MILESTONE".into()];

    p.graph.extra_groups.push(GraphGroup { query: "tag:#CANARY_GLOBAL_GRAPH".into(), color: "#aabbcc".into() });
    p.note_types.insert("CANARY_GLOBAL_NOTETYPE".into(), NoteTypeCfg { required: vec!["CANARY_GLOBAL_FIELD".into()] });

    let anon = anonymize_profile_for_export(&p);
    let toml_out = anon.to_toml().unwrap();
    let md = custom_needs_md("Besoin de test export", &p, &[]);

    assert!(!toml_out.contains("CANARY_"), "fuite de canari dans le TOML anonymisé :\n{toml_out}");
    assert!(!md.contains("CANARY_"), "fuite de canari dans CUSTOM_NEEDS.md :\n{md}");

    // Pseudonymisation cohérente.
    assert_eq!(anon.vaults[0].id, "vault-1");
    assert_eq!(anon.vaults[1].id, "vault-2");
    assert_eq!(anon.default_vault.as_deref(), Some("vault-2"));
    assert_eq!(anon.watchers[0].id, "watcher-1");
    assert_eq!(anon.watchers[0].vault, "vault-1");
    assert_eq!(anon.routing.rules[0].vault.as_deref(), Some("vault-2"));
    assert_eq!(anon.routing.rules[0].pattern, "<masqué>");
    assert_eq!(anon.capture.vault.as_deref(), Some("vault-1"));
    assert_eq!(anon.capture.prefs_vault.as_deref(), Some("vault-2"));
    assert_eq!(anon.providers[0].id, "provider-1");
    assert_eq!(anon.providers[1].id, "provider-2");
    assert_eq!(anon.llm.routing.get("distill").map(String::as_str), Some("provider-1"));
    assert_eq!(anon.vaults[0].llm_routing.get("distill").map(String::as_str), Some("provider-1"));
    assert_eq!(anon.llm.classifier.provider.as_deref(), Some("provider-1"));
    assert_eq!(anon.llm.routes[0].provider, "provider-1");
    assert_eq!(anon.llm.routes[0].review.as_ref().unwrap().provider, "provider-2");

    // Métadonnées diagnostiques conservées.
    assert_eq!(anon.app.whisper_model.as_deref(), Some("<configuré>"));
    assert_eq!(anon.providers[0].kind, ProviderKind::Api);
    assert_eq!(anon.providers[0].flavor.as_deref(), Some("anthropic"));
    assert_eq!(anon.providers[0].model_fast.as_deref(), Some("claude-haiku-4-5"));
    assert_eq!(anon.providers[0].model_smart.as_deref(), Some("claude-sonnet-4-6"));
    assert!(anon.providers[0].enabled);
    assert_eq!(anon.providers[0].priority, 10);
    assert_eq!(anon.providers[0].budget.as_ref().unwrap().monthly_cost, Some(7.5));
    assert!(!anon.providers[1].enabled);
    assert_eq!(anon.providers[1].priority, 50);

    // En-tête Markdown explicite sur ce qui est inclus et absence de secrets.
    assert!(md.contains("Confidentialité"), "{md}");
    assert!(md.contains("Aucun secret"), "{md}");
    assert!(md.contains("Besoin de test export"), "{md}");
}

#[test]
fn active_questions_ignores_abandoned_branches_and_preserves_base_providers() {
    let q = q();
    let mut base = Profile::default();
    base.vaults.push(toml::from_str("id='main'\npath='/tmp/v'\n").unwrap());
    base.providers.push(
        toml::from_str("id='ollama'\nkind='local'\nflavor='ollama'\nbase_url='http://127.0.0.1:11434'\nmodel_fast='qwen2.5:7b'\n").unwrap(),
    );

    // Cas 1 : l'utilisateur a d'abord choisi `agent` (`claude`), puis bascule vers `api` (`anthropic`)
    // en laissant `agent_choice` périmé dans `answers`.
    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
    a.insert("llm_mode".into(), choice(&["api"]));
    a.insert("api_provider".into(), choice(&["anthropic"]));
    a.insert("agent_choice".into(), choice(&["claude"]));
    a.insert("local_model".into(), Answer::Free("stale-model".into()));

    let active_ids: Vec<&str> = q.active_questions(&a).into_iter().map(|x| x.id.as_str()).collect();
    assert!(active_ids.contains(&"api_provider"));
    assert!(!active_ids.contains(&"agent_choice"));
    assert!(!active_ids.contains(&"local_model"));

    let p = q.build_profile(&a, &presets(), Some(&base)).unwrap();
    assert!(p.provider("ollama").is_some(), "fournisseur existant conservé");
    assert_eq!(p.provider("ollama").unwrap().model_fast.as_deref(), Some("qwen2.5:7b"), "local_model périmé non appliqué");
    assert!(p.provider("anthropic").is_some(), "branche active appliquée");
    assert!(p.provider("claude-cli").is_none(), "branche abandonnée agent_choice ne doit pas être appliquée");

    // Cas 2 : inverse `api -> agent` avec `api_provider` périmé dans `answers`.
    let mut b = Answers::new();
    b.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
    b.insert("llm_mode".into(), choice(&["agent"]));
    b.insert("agent_choice".into(), choice(&["claude"]));
    b.insert("api_provider".into(), choice(&["anthropic"]));

    let p2 = q.build_profile(&b, &presets(), Some(&base)).unwrap();
    assert!(p2.provider("ollama").is_some(), "fournisseur existant conservé");
    assert!(p2.provider("claude-cli").is_some(), "branche active agent appliquée");
    assert!(p2.provider("anthropic").is_none(), "branche abandonnée api_provider ne doit pas être appliquée");
}

#[test]
fn active_questions_handles_cycles_safely() {
    let cyclic = Questionnaire::parse(
        "- id: a\n  question: q1\n  kind: single\n  options: [{id: go, label: go}]\n  next: {go: b}\n\
         - id: b\n  question: q2\n  kind: single\n  options: [{id: back, label: back}]\n  next: {back: a}\n",
    )
    .unwrap();
    let mut a = Answers::new();
    a.insert("a".into(), choice(&["go"]));
    a.insert("b".into(), choice(&["back"]));
    let active: Vec<&str> = cyclic.active_questions(&a).into_iter().map(|q| q.id.as_str()).collect();
    assert_eq!(active, vec!["a", "b"]);
}

#[test]
fn multi_select_array_effects_compute_order_independent_union_and_wildcard() {
    let q = q();

    let run = |file_types: &[&str]| {
        let mut a = Answers::new();
        a.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
        a.insert("watch_dir".into(), Answer::Free("/tmp/inbox".into()));
        a.insert("file_types".into(), choice(file_types));
        q.build_profile(&a, &presets(), None).unwrap().watchers[0].include.clone()
    };

    let ow = run(&["office", "web"]);
    let wo = run(&["web", "office"]);
    assert_eq!(ow, wo, "l'union doit être indépendante de l'ordre de sélection");
    assert_eq!(ow, vec!["*.pdf", "*.docx", "*.odt", "*.md", "*.txt", "*.html", "*.htm"]);

    assert_eq!(run(&["office", "all"]), vec!["*"]);
    assert_eq!(run(&["all", "web"]), vec!["*"]);

    // Même si l'option `all` est déclarée AVANT `web` dans le YAML, `["all", "web"]` reste `["*"]`.
    let custom = Questionnaire::parse(
        r#"
- id: vault_path
  question: v
  kind: path
  effects: [{ set: { "vaults.main.path": "{{value}}" } }]
- id: watch_dir
  question: w
  kind: path
  effects: [{ set: { "watchers.inbox.path": "{{value}}", "watchers.inbox.vault": "main" } }]
- id: ft
  question: ft
  kind: multi
  options:
    - { id: all, label: all, effects: [{ set: { "watchers.inbox.include": ["*"] } }] }
    - { id: web, label: web, effects: [{ set: { "watchers.inbox.include": ["*.html", "*.pdf"] } }] }
"#,
    )
    .unwrap();
    let mut a = Answers::new();
    a.insert("vault_path".into(), Answer::Free("/tmp/v".into()));
    a.insert("watch_dir".into(), Answer::Free("/tmp/inbox".into()));
    a.insert("ft".into(), choice(&["all", "web"]));
    let p = custom.build_profile(&a, &presets(), None).unwrap();
    assert_eq!(p.watchers[0].include, vec!["*"]);
}
