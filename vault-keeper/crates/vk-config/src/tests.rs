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
    assert_eq!(p.version, 1);
    assert_eq!(p.vaults[0].id, "a");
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
