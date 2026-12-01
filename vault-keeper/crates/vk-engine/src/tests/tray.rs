//! Résumé du tray (Lot E2) : fonctions pures et `tray_summary` sur le moteur de test.

use super::*;
use crate::tray::*;
use vk_types::system::{Regime, ThermalMode};

#[test]
fn title_idle_and_active() {
    assert_eq!(tray_title(0, 0), "⟡");
    assert_eq!(tray_title(0, 3), "⟡", "pas d'animation au repos");
    assert_eq!(tray_title(3, 0), "⟡ 3");
    assert_eq!(tray_title(3, 1), "◇ 3");
    assert_eq!(tray_title(2, 7), "◆ 2", "les frames bouclent");
}

#[test]
fn labels_and_tokens() {
    for s in Stage::ALL {
        assert!(!stage_label(s).is_empty());
    }
    assert_eq!(stage_label(Stage::Distill), "synthèse");
    assert_eq!(mode_label(ThermalMode::Quiet), "Silencieux");
    assert_eq!(mode_label(ThermalMode::Balanced), "Équilibré");
    assert_eq!(regime_label(Regime::Reduced), "réduit");
    assert_eq!(format_tokens(0), "0");
    assert_eq!(format_tokens(999), "999");
    assert_eq!(format_tokens(12_345), "12,3 k");
    assert_eq!(format_tokens(1_300_000), "1,3 M");
}

#[test]
fn summary_tracks_jobs_pause_and_last_result() {
    let env = env("auto", "");
    let cloud = Mock::new("cloud", ProviderKind::Api, distill_reply("01-Cours"));
    env.e.set_provider_override("cloud", cloud.clone());

    let s = env.e.tray_summary().unwrap();
    assert!(s.active.is_empty() && s.last_result.is_none() && !s.global_paused);
    assert_eq!(s.providers.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["cloud", "local"]);

    let j = drop_file(&env, "a.md", "contenu");
    let s = env.e.tray_summary().unwrap();
    assert_eq!((s.active_total, s.active.len()), (1, 1));
    assert_eq!(s.active[0].id, j.id);
    assert_eq!(s.active[0].title, "a.md");

    env.e.run_until_idle(10).unwrap();
    let s = env.e.tray_summary().unwrap();
    assert_eq!(s.active_total, 0);
    let r = s.last_result.unwrap();
    assert_eq!((r.state.as_str(), r.title.as_str()), ("terminé", "a.md"));
    assert!(s.tokens_today > 0, "tokens du jour cumulés");

    env.e.set_pause(PauseScope::Provider("cloud".into()), true).unwrap();
    env.e.set_pause(PauseScope::Global, true).unwrap();
    let s = env.e.tray_summary().unwrap();
    assert!(s.global_paused);
    assert!(s.providers.iter().find(|p| p.id == "cloud").unwrap().paused);
    assert!(!s.providers.iter().find(|p| p.id == "local").unwrap().paused);
    assert!(s.tooltip().contains("Pause globale"));
}

#[test]
fn summary_caps_listed_jobs_and_reflects_mode() {
    let env = env("auto", "");
    for i in 0..7 {
        drop_file(&env, &format!("f{i}.md"), &format!("contenu {i}"));
    }
    let s = env.e.tray_summary().unwrap();
    assert_eq!((s.active_total, s.active.len()), (7, MAX_LISTED_JOBS));
    env.e.set_thermal_mode(ThermalMode::Quiet).unwrap();
    assert_eq!(env.e.tray_summary().unwrap().mode, ThermalMode::Quiet);
}

#[test]
fn vk99_tokens_today_keeps_usage_from_removed_provider() {
    let env = env("auto", "");
    let cloud = Mock::new("cloud", ProviderKind::Api, distill_reply("01-Cours"));
    env.e.set_provider_override("cloud", cloud);

    drop_file(&env, "usage.md", "contenu à synthétiser");
    env.e.run_until_idle(10).unwrap();

    let before = env.e.tray_summary().unwrap();
    assert!(before.tokens_today > 0, "le fournisseur cloud a consommé des tokens aujourd'hui");

    // Débranche `cloud` du routage puis le supprime du profil : ses tokens du jour doivent rester comptabilisés.
    let mut p = env.e.profile();
    p.llm.routing.insert("distill".into(), "local".into());
    env.e.set_profile(p).unwrap();
    env.e.remove_provider("cloud", false).unwrap();
    let after = env.e.tray_summary().unwrap();
    assert_eq!(after.tokens_today, before.tokens_today, "tokens_today ne doit pas chuter après suppression d'un fournisseur");
    assert!(after.providers.iter().all(|p| p.id != "cloud"));
}
