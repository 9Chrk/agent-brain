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
