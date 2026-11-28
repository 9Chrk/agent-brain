use super::*;

const SAMPLE: &str = r##"
version = 1

[[vaults]]
id = "main"
path = "~/Obsidian/Main"
  [vaults.folders."01-Cours"]
  color = "#38bdf8"
  default_type = "fiche"
  [vaults.folders."04-Administratif"]
  sensitivity = "secret"

[[watchers]]
id = "cours"
path = "~/Documents/Cours"
vault = "main"
policy = "review"
include = ["*.pdf", "*.md"]
exclude = ["*.tmp"]

[[providers]]
id = "ollama"
kind = "local"
base_url = "http://127.0.0.1:11434"
model_fast = "qwen2.5:7b"

[[providers]]
id = "anthropic"
kind = "api"
flavor = "anthropic"
model_fast = "m-fast"
budget = { monthly_cost = 5.0, mode = "hard" }

[llm]
policy = "local_first"
routing = { classify = "ollama", distill = "anthropic" }

[[routing.rules]]
pattern = "(facture|invoice)"
action = "route"
vault = "main"
folder = "04-Administratif"
"##;

#[test]
fn parses_sample_and_roundtrips() {
    let p = Profile::parse(SAMPLE).unwrap();
    assert_eq!(p.vaults[0].inbox_dir, "00-Inbox");
    assert_eq!(p.vaults[0].policy, ReviewPolicy::Review);
    let back = Profile::parse(&p.to_toml().unwrap()).unwrap();
    assert_eq!(p, back);
}

#[test]
fn sensitivity_is_max_of_vault_and_folder() {
    let p = Profile::parse(SAMPLE).unwrap();
    let v = &p.vaults[0];
    assert_eq!(v.sensitivity_of("04-Administratif/x.md"), Sensitivity::Secret);
    assert_eq!(v.sensitivity_of("01-Cours/x.md"), Sensitivity::Private);
}

#[test]
fn watcher_globs() {
    let p = Profile::parse(SAMPLE).unwrap();
    let w = &p.watchers[0];
    assert!(w.matches("cours/algebre.PDF"));
    assert!(!w.matches("x.tmp"));
    assert!(!w.matches("x.docx"));
}

#[test]
fn rejects_remote_local_provider_and_http_api() {
    let bad = SAMPLE.replace("http://127.0.0.1:11434", "http://evil.example:11434");
    assert!(Profile::parse(&bad).is_err());
    let bad = SAMPLE.replace("flavor = \"anthropic\"", "flavor = \"anthropic\"\nbase_url = \"http://api.x.com\"");
    assert!(Profile::parse(&bad).is_err());
}

#[test]
fn rejects_secret_in_profile() {
    let bad = SAMPLE.replace("model_fast = \"m-fast\"", "model_fast = \"sk-ant-abcdefghijklmnopqrstuvwxyz0123\"");
    let err = Profile::parse(&bad).unwrap_err().to_string();
    assert!(err.contains("trousseau"), "{err}");
}

#[test]
fn rejects_route_to_unknown_folder() {
    let bad = SAMPLE.replace("folder = \"04-Administratif\"", "folder = \"../../etc\"");
    assert!(Profile::parse(&bad).is_err());
}

#[test]
fn rejects_traversal_folder_names() {
    let bad = SAMPLE.replace("[vaults.folders.\"01-Cours\"]", "[vaults.folders.\"../x\"]");
    assert!(Profile::parse(&bad).is_err());
}

#[test]
fn migrates_v0() {
    let v0 = r#"
[[vault]]
id = "a"
path = "/tmp/a"
"#;
    let p = Profile::parse(v0).unwrap();
    assert_eq!(p.version, PROFILE_VERSION);
    assert_eq!(p.vaults[0].id, "a");
}

#[test]
fn migrates_v1_to_v2_defaults() {
    let v1 = r#"
version = 1
[[vaults]]
id = "a"
path = "/tmp/a"
[[providers]]
id = "p"
kind = "local"
flavor = "ollama"
base_url = "http://127.0.0.1:11434"
"#;
    let p = Profile::parse(v1).unwrap();
    assert_eq!(p.version, 2);
    assert!(p.providers[0].enabled);
    assert_eq!(p.providers[0].priority, 100);
    let p2 = Profile::parse(&v1.replace("flavor", "priority = 5\nenabled = false\nflavor")).unwrap();
    assert!(!p2.providers[0].enabled);
    assert_eq!(p2.providers[0].priority, 5);
}

#[test]
fn refuses_future_version() {
    assert!(Profile::parse("version = 99").is_err());
}

#[test]
fn save_and_load() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("cfg/profile.toml");
    let p = Profile::parse(SAMPLE).unwrap();
    p.save(&path).unwrap();
    assert_eq!(Profile::load(&path).unwrap(), p);
}

#[test]
fn loopback_detection() {
    assert!(is_loopback_url("http://127.0.0.1:1234"));
    assert!(is_loopback_url("http://[::1]:1234/v1"));
    assert!(is_loopback_url("http://localhost:11434"));
    assert!(!is_loopback_url("http://127.0.0.1.evil.com"));
    assert!(!is_loopback_url("http://localhost.evil.com"));
}

#[test]
fn thermal_mode_roundtrips_and_defaults_to_balanced() {
    use vk_types::system::ThermalMode;
    // Ancien profil sans le champ : équilibré.
    let old = Profile::parse("version = 1\n[app]\nlanguage = \"fr\"\n").unwrap();
    assert_eq!(old.app.thermal_mode, ThermalMode::Balanced);
    assert_eq!(Profile::default().app.thermal_mode, ThermalMode::Balanced);
    // Valeur explicite, puis aller-retour TOML.
    let p = Profile::parse("version = 1\n[app]\nthermal_mode = \"quiet\"\n").unwrap();
    assert_eq!(p.app.thermal_mode, ThermalMode::Quiet);
    let text = toml::to_string(&p).unwrap();
    assert!(text.contains("thermal_mode = \"quiet\""), "{text}");
    assert_eq!(Profile::parse(&text).unwrap().app.thermal_mode, ThermalMode::Quiet);
}

#[test]
fn capture_defaults_and_validation() {
    let p = Profile::default();
    assert!(p.capture.enabled && !p.capture.active());
    assert!(p.capture.inactive_reason().unwrap().contains("coffre de mémoire"));
    assert_eq!(p.capture.min_new_user_turns, 3);
    assert!(p.validate().is_empty());
    let mut p = Profile::default();
    p.capture.vault = Some("fantome".into());
    assert!(p.validate().iter().any(|e| e.contains("coffre inconnu")));
    let mut p = Profile::default();
    p.capture.runbooks_dir = "../x".into();
    assert!(p.validate().iter().any(|e| e.contains("runbooks_dir")));
    // un profil sans section [capture] se charge avec les défauts
    let t: Profile = toml::from_str("version = 1\n").unwrap();
    assert_eq!(t.capture, CaptureCfg::default());
}

#[test]
fn git_backup_et_push_par_defaut_desactives() {
    let p = Profile::parse(SAMPLE).unwrap();
    assert!(!p.vaults[0].git_backup && !p.vaults[0].git_push);
}

#[test]
fn git_push_exige_git_backup() {
    let ok = SAMPLE.replace("path = \"~/Obsidian/Main\"", "path = \"~/Obsidian/Main\"\ngit_backup = true\ngit_push = true");
    assert!(Profile::parse(&ok).is_ok());
    let bad = SAMPLE.replace("path = \"~/Obsidian/Main\"", "path = \"~/Obsidian/Main\"\ngit_push = true");
    assert!(Profile::parse(&bad).is_err());
}

#[test]
fn watcher_overlapping_vault_is_rejected() {
    let sub = SAMPLE.replace("path = \"~/Documents/Cours\"", "path = \"~/Obsidian/Main/00-Inbox\"");
    let err = Profile::parse(&sub).unwrap_err().to_string();
    assert!(err.contains("chevauche le coffre"), "{err}");

    let sup = SAMPLE.replace("path = \"~/Documents/Cours\"", "path = \"~/Obsidian\"");
    let err2 = Profile::parse(&sup).unwrap_err().to_string();
    assert!(err2.contains("chevauche le coffre"), "{err2}");
}

#[test]
fn f32_fields_serialize_cleanly_in_toml() {
    let p = Profile::parse(SAMPLE).unwrap();
    let out = p.to_toml().unwrap();
    assert!(out.contains("auto_threshold = 0.8\n"), "TOML bruyant :\n{out}");
    assert!(!out.contains("0.8000000"), "bruit f32->f64 détecté :\n{out}");
    assert!(out.contains("min_confidence = 0.7\n"), "TOML bruyant :\n{out}");
}
