use super::*;
use crate::merge;
use std::collections::BTreeSet;
use std::path::PathBuf;
use vk_config::Profile;

fn presets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets")
}

fn minimal() -> Profile {
    let mut p = Profile::default();
    p.vaults.push(toml::from_str("id='main'\npath='/tmp/v'\n").unwrap());
    p
}

fn all() -> Vec<PresetInfo> {
    list_usage_presets(&presets(), &minimal()).unwrap()
}

#[test]
fn eight_usage_presets_with_name_and_description() {
    let list = all();
    let ids: BTreeSet<&str> = list.iter().map(|p| p.id.as_str()).collect();
    for want in ["etudiant", "dev", "chercheur", "perso", "pro", "veille", "journal", "recettes"] {
        assert!(ids.contains(want), "preset manquant : {want}");
    }
    for p in &list {
        assert!(!p.name.trim().is_empty() && !p.summary.trim().is_empty() && !p.audience.trim().is_empty(), "{}", p.id);
        assert!(p.folders > 0 && p.rules > 0, "{} vide", p.id);
        assert!(!p.applied, "{} ne peut pas être déjà appliqué à un profil vide", p.id);
        let text = std::fs::read_to_string(presets().join(format!("profiles/{}.toml", p.id))).unwrap();
        assert!(text.starts_with('#'), "{} : en-tête de commentaire attendu", p.id);
    }
}

#[test]
fn usage_presets_hold_only_folders_and_rules_and_no_model_id() {
    for p in all() {
        let text = std::fs::read_to_string(presets().join(format!("profiles/{}.toml", p.id))).unwrap();
        let v: toml::Value = toml::from_str(&text).unwrap();
        for k in v.as_table().unwrap().keys() {
            assert!(["preset", "vaults", "routing"].contains(&k.as_str()), "{} : clé « {k} » interdite dans un preset d'usage", p.id);
        }
        assert!(!text.contains("model"), "{} : identifiant de modèle codé en dur", p.id);
        assert!(!text.contains("llm.routes"), "{} : une route exige un fournisseur déclaré", p.id);
    }
}

#[test]
fn each_preset_alone_is_valid_both_ways() {
    for p in all() {
        // Via le QCM : fusion profonde dans un profil minimal.
        let text = std::fs::read_to_string(presets().join(format!("profiles/{}.toml", p.id))).unwrap();
        let mut frag: toml::Value = toml::from_str(&text).unwrap();
        frag.as_table_mut().unwrap().remove("preset");
        let mut base = toml::Value::try_from(minimal()).unwrap();
        merge(&mut base, frag);
        Profile::parse(&toml::to_string(&base).unwrap()).unwrap_or_else(|x| panic!("{} (QCM) : {x}", p.id));
        // Via l'écran Règles.
        let (np, diff) = apply_usage_preset(&presets(), &minimal(), &p.id).unwrap_or_else(|x| panic!("{} (ajout) : {x}", p.id));
        assert!(np.validate().is_empty());
        assert_eq!(diff.added_folders.len() as u32, p.folders);
        assert_eq!(diff.added_rules.len() as u32, p.rules);
    }
}

#[test]
fn all_presets_together_are_valid_and_idempotent() {
    let mut p = minimal();
    for i in all() {
        p = apply_usage_preset(&presets(), &p, &i.id).unwrap().0;
    }
    assert!(p.validate().is_empty(), "{:?}", p.validate());
    let mut again = p.clone();
    for i in all() {
        let (np, diff) = apply_usage_preset(&presets(), &again, &i.id).unwrap();
        assert!(diff.is_empty(), "{} n'est pas idempotent", i.id);
        again = np;
    }
    assert_eq!(p, again);
    assert!(list_usage_presets(&presets(), &p).unwrap().iter().all(|i| i.applied));
    // Ordre : le profil sérialisé est identique (aucun doublon de dossier ni de règle).
    assert_eq!(p.to_toml().unwrap(), again.to_toml().unwrap());
}

#[test]
fn rule_patterns_are_unique_across_presets() {
    // `choose_action` retrouve la règle par son motif : deux règles de même motif seraient confondues.
    let mut seen = BTreeSet::new();
    for i in all() {
        for r in apply_usage_preset(&presets(), &minimal(), &i.id).unwrap().1.added_rules {
            assert!(seen.insert(r.pattern.clone()), "motif en double : {}", r.pattern);
        }
    }
}

#[test]
fn apply_never_overwrites_user_settings() {
    let mut p = minimal();
    let v = &mut p.vaults[0];
    v.folders.insert("01-Cours".into(), toml::from_str("color = '#123456'\ndesc = 'à moi'").unwrap());
    p.routing.rules.push(toml::from_str("pattern = 'mon-motif'\naction = 'inbox'").unwrap());
    let (np, diff) = apply_usage_preset(&presets(), &p, "etudiant").unwrap();
    let f = &np.vaults[0].folders["01-Cours"];
    assert_eq!(f.color.as_deref(), Some("#123456"));
    assert_eq!(f.desc.as_deref(), Some("à moi"));
    assert!(diff.kept_folders.contains(&"01-Cours".to_string()));
    assert_eq!(np.routing.rules[0].pattern, "mon-motif");
    assert!(np.routing.rules.len() > 1);
    // Le coffre n'est pas touché ailleurs.
    assert_eq!(np.vaults[0].path, p.vaults[0].path);
}

#[test]
fn rules_follow_the_first_vault_id() {
    let mut p = Profile::default();
    p.vaults.push(toml::from_str("id='perso'\npath='/tmp/v'\n").unwrap());
    let (np, _) = apply_usage_preset(&presets(), &p, "dev").unwrap();
    assert!(np.routing.rules.iter().all(|r| r.vault.as_deref() == Some("perso")));
    assert!(np.validate().is_empty());
}

#[test]
fn rules_and_folders_follow_default_vault_when_not_first() {
    let mut p = Profile::default();
    p.vaults.push(toml::from_str("id='AgentMemory'\npath='/tmp/mem'\n").unwrap());
    p.vaults.push(toml::from_str("id='PersonalVault'\npath='/tmp/perso'\n").unwrap());
    p.default_vault = Some("PersonalVault".into());
    let (np, diff) = apply_usage_preset(&presets(), &p, "etudiant").unwrap();
    assert!(!diff.added_folders.is_empty());
    assert!(!np.vault("AgentMemory").unwrap().folders.contains_key("01-Cours"));
    assert!(np.vault("PersonalVault").unwrap().folders.contains_key("01-Cours"));
    assert!(np.routing.rules.iter().all(|r| r.vault.as_deref() == Some("PersonalVault")));
    assert!(np.validate().is_empty());
}

#[test]
fn private_usages_stay_local_and_actions_are_valid() {
    let mut p = minimal();
    for id in ["perso", "journal"] {
        p = apply_usage_preset(&presets(), &p, id).unwrap().0;
    }
    let v = &p.vaults[0];
    for f in ["21-Administratif", "22-Sante", "23-Finances", "Journal", "Bilans"] {
        assert_eq!(v.sensitivity_of(f), vk_types::Sensitivity::Secret, "{f}");
    }
    let j = p.routing.rules.iter().find(|r| r.write_action.as_deref() == Some("journal")).unwrap();
    assert_eq!(j.folder.as_deref(), Some("Journal"), "l'action journal écrit dans « Journal »");
    let (dev, _) = apply_usage_preset(&presets(), &minimal(), "dev").unwrap();
    assert!(dev.routing.rules.iter().any(|r| r.write_action.as_deref() == Some("tag_link")));
    let (etu, _) = apply_usage_preset(&presets(), &minimal(), "etudiant").unwrap();
    assert!(etu.routing.rules.iter().any(|r| r.write_action.as_deref() == Some("split")));
}

#[test]
fn rejects_bad_ids_and_empty_profile() {
    assert!(preview_usage_preset(&presets(), &minimal(), "../questionnaire").is_err());
    assert!(preview_usage_preset(&presets(), &minimal(), "nope").is_err());
    assert!(preview_usage_preset(&presets(), &minimal(), "para").is_err(), "une structure n'est pas un preset d'usage");
    assert!(apply_usage_preset(&presets(), &Profile::default(), "dev").is_err(), "aucun coffre");
}

#[test]
fn questionnaire_usage_options_point_to_usage_presets() {
    let yaml = std::fs::read_to_string(presets().join("questionnaire.yaml")).unwrap();
    let q = crate::Questionnaire::parse(&yaml).unwrap();
    let usage = q.get("usage").unwrap();
    let ids: BTreeSet<String> = all().into_iter().map(|p| p.id).collect();
    let mut pointed = BTreeSet::new();
    for o in &usage.options {
        for e in &o.effects {
            if let crate::Effect::Preset { preset } = e {
                let stem = preset.strip_prefix("profiles/").and_then(|s| s.strip_suffix(".toml")).unwrap();
                assert!(ids.contains(stem), "{} : pas un preset d'usage", preset);
                pointed.insert(stem.to_string());
            }
        }
    }
    assert_eq!(pointed, ids, "chaque preset d'usage doit être proposé dans la question `usage`");
}
