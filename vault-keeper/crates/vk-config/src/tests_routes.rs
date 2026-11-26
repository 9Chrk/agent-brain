//! Tests de la configuration du routage par contenu (D2).

use super::*;

const BASE: &str = r##"
version = 2

[[vaults]]
id = "main"
path = "~/Obsidian/Main"

[[watchers]]
id = "cours"
path = "~/Documents/Cours"
vault = "main"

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
"##;

const ROUTES: &str = r#"
[llm.classifier]
mode = "llm"
provider = "ollama"
max_input_chars = 3000

[[llm.routes]]
name = "cours-fr-long"
when = { kind = ["cours"], lang = "fr", length = ["medium", "long"] }
provider = "anthropic"
model = "claude-sonnet-5-5"
action = "split"
review = { provider = "ollama", mode = "vote" }

[[llm.routes]]
name = "code"
when = { has_code = true }
provider = "ollama"
action = "tag_link"
"#;

#[test]
fn routes_roundtrip_and_valid() {
    let p = Profile::parse(&format!("{BASE}{ROUTES}")).unwrap();
    assert_eq!(p.llm.routes.len(), 2);
    assert_eq!(p.llm.classifier.mode, ClassifierMode::Llm);
    let r = &p.llm.routes[0];
    assert_eq!(r.when.lang, Some(OneOrMany::One("fr".into())));
    assert_eq!(r.review.as_ref().unwrap().mode, ReviewMode::Vote);
    assert_eq!(p.llm.routes[1].when.has_code, Some(true));
    assert!(p.validate().is_empty(), "{:?}", p.validate());
    let again = Profile::parse(&p.to_toml().unwrap()).unwrap();
    assert_eq!(again, p);
}

#[test]
fn routes_defaults() {
    let p = Profile::parse(BASE).unwrap();
    assert!(p.llm.routes.is_empty());
    assert_eq!(p.llm.classifier, ClassifierCfg::default());
    assert_eq!(p.llm.classifier.max_input_chars, 4000);
}

#[test]
fn bad_routes_rejected() {
    let bad = r#"
[llm.classifier]
provider = "nope"
max_input_chars = 10

[[llm.routes]]
name = "a"
when = { kind = "zzz", lang = "FR", sensitivity = "top", length = ["huge"] }
provider = "ghost"
action = "fly"
review = { provider = "ghost2" }

[[llm.routes]]
name = "a"
provider = "ollama"
"#;
    let p: Profile = toml::from_str(&format!("{BASE}{bad}")).unwrap();
    let e = p.validate().join("\n");
    for needle in [
        "classifier.provider",
        "max_input_chars",
        "kind inconnu",
        "lang invalide",
        "sensibilité inconnue",
        "length inconnue",
        "fournisseur inconnu ghost",
        "relecteur inconnu",
        "action inconnue",
        "en double",
    ] {
        assert!(e.contains(needle), "manque « {needle} » dans :\n{e}");
    }
}

#[test]
fn model_starting_with_dash_is_rejected() {
    let bad = r#"
[[llm.routes]]
name = "r"
provider = "ollama"
model = "--evil"
review = { provider = "ollama", model = " -x" }
"#;
    let p: Profile = toml::from_str(&format!("{BASE}{bad}")).unwrap();
    let e = p.validate().join("\n");
    assert!(e.contains("route r : model ne doit pas"), "{e}");
    assert!(e.contains("model du relecteur"), "{e}");
    let mut p: Profile = toml::from_str(BASE).unwrap();
    p.providers[0].model_fast = Some("--config=x".into());
    p.providers[0].model_smart = Some("-y".into());
    let e = p.validate().join("\n");
    assert!(e.contains("model_fast") && e.contains("model_smart"), "{e}");
}

#[test]
fn write_action_validated() {
    let mut p = Profile::parse(BASE).unwrap();
    p.watchers[0].write_action = Some("split".into());
    assert!(p.validate().is_empty());
    p.watchers[0].write_action = Some("nope".into());
    assert!(p.validate().iter().any(|m| m.contains("write_action")));
}
