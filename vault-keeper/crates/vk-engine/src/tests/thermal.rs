//! Régulation thermique (Lot E1) : sonde simulée, horloge injectée (`thermal_tick_at`),
//! aucune dépendance à la machine.

use super::*;
use vk_system::{SimulatedProbe, MIN_DWELL_MS};
use vk_types::system::{LocalHints, PowerSource, Regime, SystemSample, ThermalLevel, ThermalMode};

fn sample(thermal: ThermalLevel) -> SystemSample {
    SystemSample { thermal, cpu_load: None, power: PowerSource::Ac, battery_percent: None, logical_cores: Some(8) }
}

fn probe(script: &[ThermalLevel]) -> Box<SimulatedProbe> {
    Box::new(SimulatedProbe::new(script.iter().map(|l| sample(*l)).collect()))
}

/// Moteur avec `distill` routé vers le fournisseur local, et deux LLM simulés.
fn routed_to_local() -> (Env, Arc<Mock>, Arc<Mock>) {
    let env = env("auto", "");
    let mut p = env.e.profile();
    p.llm.routing.insert("distill".into(), "local".into());
    env.e.set_profile(p).unwrap();
    let cloud = Mock::new("cloud", ProviderKind::Api, distill_reply("01-Cours"));
    let local = Mock::new("local", ProviderKind::Local, distill_reply("01-Cours"));
    env.e.set_provider_override("cloud", cloud.clone());
    env.e.set_provider_override("local", local.clone());
    (env, cloud, local)
}

fn count_system_changed(rx: &mpsc::Receiver<Event>) -> usize {
    rx.try_iter().filter(|e| matches!(e, Event::SystemChanged { .. })).count()
}

#[test]
fn critical_pauses_local_in_memory_only() {
    let (env, _cloud, _local) = routed_to_local();
    let rx = env.e.subscribe();
    env.e.set_system_probe(probe(&[ThermalLevel::Critical]));
    assert!(env.e.thermal_tick_at(1_000).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Paused);
    assert_eq!(env.e.thermal_throttle().max_concurrent_jobs, 0);
    let paused = env.e.paused_providers().unwrap();
    assert!(paused.contains("local") && !paused.contains("cloud"));
    // Rien de persisté, aucun PauseScope.
    assert!(env.e.queue.paused_scopes().unwrap().is_empty());
    assert!(env.e.status().unwrap().paused.is_empty());
    // Un second échantillon identique ne ré-émet rien.
    assert!(!env.e.thermal_tick_at(6_000).unwrap());
    let evs: Vec<Event> = rx.try_iter().collect();
    assert_eq!(evs.iter().filter(|e| matches!(e, Event::SystemChanged { .. })).count(), 1);
    assert!(!evs.iter().any(|e| matches!(e, Event::PauseChanged { .. })));
}

#[test]
fn recovery_steps_down_slowly_and_requeues_paused_jobs() {
    let (env, cloud, local) = routed_to_local();
    env.e.set_system_probe(probe(&[ThermalLevel::Critical, ThermalLevel::Nominal]));
    env.e.thermal_tick_at(1_000).unwrap();
    // Le job attend : pas de LLM local en régime Paused (et jamais de cloud).
    let j = drop_file(&env, "t.md", "texte court");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j.id).state, JobState::Paused, "{:?}", job(&env, &j.id).last_error);
    assert_eq!((local.calls(), cloud.calls()), (0, 0));

    // Retour au calme : aucune reprise avant CALM + DWELL.
    assert!(!env.e.thermal_tick_at(2_000).unwrap());
    assert!(!env.e.thermal_tick_at(1_000 + MIN_DWELL_MS - 1).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Paused);
    assert_eq!(job(&env, &j.id).state, JobState::Paused);

    // Un cran par période : Paused → Minimal (le LLM local repart, le job est remis en file).
    let rx = env.e.subscribe();
    let t1 = 1_000 + MIN_DWELL_MS;
    assert!(env.e.thermal_tick_at(t1).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Minimal);
    assert_eq!(count_system_changed(&rx), 1);
    assert_eq!(job(&env, &j.id).state, JobState::Queued);
    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j.id).state, JobState::Applied, "{:?}", job(&env, &j.id).last_error);
    assert_eq!((local.calls(), cloud.calls()), (1, 0));

    // Minimal → Reduced → Full, un seul cran à chaque fois.
    assert!(!env.e.thermal_tick_at(t1 + 1).unwrap());
    assert!(!env.e.thermal_tick_at(t1 + MIN_DWELL_MS - 1).unwrap());
    assert!(env.e.thermal_tick_at(t1 + MIN_DWELL_MS).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Reduced);
    assert!(!env.e.thermal_tick_at(t1 + MIN_DWELL_MS + 1).unwrap());
    assert!(env.e.thermal_tick_at(t1 + 2 * MIN_DWELL_MS).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Full);
}

#[test]
fn set_mode_persists_and_always_emits() {
    let env = env("auto", "");
    let rx = env.e.subscribe();
    let st = env.e.set_thermal_mode(ThermalMode::Quiet).unwrap();
    assert_eq!((st.mode, st.regime), (ThermalMode::Quiet, Regime::Reduced));
    assert_eq!(env.e.profile().app.thermal_mode, ThermalMode::Quiet);
    let disk = vk_config::Profile::load(&env.e.paths.profile()).unwrap();
    assert_eq!(disk.app.thermal_mode, ThermalMode::Quiet);
    assert_eq!(count_system_changed(&rx), 1);
    // Même régime, mode différent : l'événement part quand même.
    env.e.set_thermal_mode(ThermalMode::Auto).unwrap();
    assert_eq!(count_system_changed(&rx), 1);
    assert_eq!(vk_config::Profile::load(&env.e.paths.profile()).unwrap().app.thermal_mode, ThermalMode::Auto);
}

#[test]
fn thermal_pause_never_falls_back_to_cloud() {
    let (env, cloud, local) = routed_to_local();
    env.e.set_system_probe(probe(&[ThermalLevel::Critical]));
    env.e.thermal_tick_at(0).unwrap();
    let j = drop_file(&env, "t.md", "texte court");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j.id).state, JobState::Paused);
    assert_eq!((cloud.calls(), local.calls()), (0, 0), "ni cloud en repli silencieux, ni local");
    // Idem pour un contenu secret : jamais de cloud.
    let mut p = env.e.profile();
    p.vaults[0].sensitivity = Sensitivity::Secret;
    env.e.set_profile(p).unwrap();
    drop_file(&env, "s.md", "très privé");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(cloud.calls(), 0);
}

#[test]
fn reduced_regime_hints_reach_local_requests_only() {
    let (env, cloud, local) = routed_to_local();
    env.e.set_system_probe(probe(&[ThermalLevel::Nominal]));
    env.e.set_thermal_mode(ThermalMode::Quiet).unwrap();
    env.e.thermal_tick_at(1_000).unwrap(); // enregistre le nombre de cœurs (8)
    assert_eq!(env.e.thermal_status().regime, Regime::Reduced);
    let want = LocalHints { num_thread: Some(4), num_ctx: Some(4096) };
    assert_eq!(env.e.local_hints_for("local"), want);
    assert_eq!(env.e.local_hints_for("cloud"), LocalHints::default());
    drop_file(&env, "h.md", "texte court");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(local.seen.lock().unwrap()[0].local, want);
    assert_eq!(cloud.calls(), 0);
}

#[test]
fn full_regime_sends_no_hints() {
    let (env, _cloud, local) = routed_to_local();
    drop_file(&env, "f.md", "texte court");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(local.seen.lock().unwrap()[0].local, LocalHints::default());
}

#[test]
fn spawned_sampler_stops_when_handle_is_dropped() {
    let env = env("auto", "");
    let h = env.e.spawn_thermal(probe(&[ThermalLevel::Critical]));
    let t = std::time::Instant::now();
    while env.e.thermal_status().regime != Regime::Paused && t.elapsed() < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(env.e.thermal_status().regime, Regime::Paused);
    drop(h);
}

#[test]
fn profile_save_syncs_running_governor() {
    let env = env("auto", "");
    let rx = env.e.subscribe();
    let mut p = env.e.profile();
    p.app.thermal_mode = ThermalMode::Quiet;
    env.e.set_profile(p.clone()).unwrap();
    let st = env.e.thermal_status();
    assert_eq!((st.mode, st.regime), (ThermalMode::Quiet, Regime::Reduced));
    assert_eq!(count_system_changed(&rx), 1);
    // Sauvegarde sans changement de mode : aucun événement.
    env.e.set_profile(p).unwrap();
    assert_eq!(count_system_changed(&rx), 0);
}

#[test]
fn local_first_without_routing_waits_instead_of_using_cloud() {
    // Revue : sans routage explicite, `LocalFirst` passerait au cloud si le local était
    // seulement exclu de la sélection. La porte thermique arrête le job avant.
    let (env, cloud, local) = routed_to_local();
    let mut p = env.e.profile();
    p.llm.routing.clear();
    p.llm.policy = vk_config::LlmPolicy::LocalFirst;
    env.e.set_profile(p).unwrap();
    env.e.set_system_probe(probe(&[ThermalLevel::Critical]));
    env.e.thermal_tick_at(0).unwrap();
    let j = drop_file(&env, "t.md", "texte court");
    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j.id).state, JobState::Paused);
    assert_eq!((cloud.calls(), local.calls()), (0, 0));
}

#[test]
fn transient_requeue_failure_reconciles_on_next_cool_tick_and_keeps_source_paused() {
    let (env, cloud, local) = routed_to_local();
    env.e.set_system_probe(probe(&[ThermalLevel::Critical, ThermalLevel::Nominal]));
    assert!(env.e.thermal_tick_at(1_000).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Paused);

    // Un job sur source active (bloqué uniquement par la pause thermique) et un job sur source en pause.
    let j_thermal = drop_file(&env, "thermal.md", "texte court");
    let src_file = env.inbox.join("source_paused.md");
    std::fs::write(&src_file, "autre texte court").unwrap();
    let (j_source, _) = env.e.submit_file(&src_file, SourceKind::Watcher { id: "inbox".into() }, None).unwrap();
    env.e.set_pause(PauseScope::Source("inbox".into()), true).unwrap();

    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j_thermal.id).state, JobState::Paused);
    assert_eq!(job(&env, &j_source.id).state, JobState::Paused);
    assert!(job(&env, &j_source.id).stage >= Stage::Classify);

    // Refroidissement avec échec transitoire de la remise en file : le gouverneur sort de `Paused`,
    // mais `pending_requeue` reste armé.
    assert!(!env.e.thermal_tick_at(2_000).unwrap());
    env.e.fail_next_thermal_requeue();
    let t1 = 2_000 + MIN_DWELL_MS;
    let err = env.e.thermal_tick_at(t1).unwrap_err();
    assert!(err.to_string().contains("reprise thermique"), "{err}");
    assert_eq!(env.e.thermal_status().regime, Regime::Minimal);
    assert_eq!(job(&env, &j_thermal.id).state, JobState::Paused);
    assert_eq!(job(&env, &j_source.id).state, JobState::Paused);

    // Tick suivant à la MÊME température froide (`changed == false`) : réconcilie la reprise,
    // remet en file le job bloqué thermiquement tout en laissant le job de la source en pause.
    assert!(!env.e.thermal_tick_at(t1 + 1_000).unwrap());
    assert_eq!(env.e.thermal_status().regime, Regime::Minimal);
    assert_eq!(job(&env, &j_thermal.id).state, JobState::Queued);
    assert_eq!(job(&env, &j_source.id).state, JobState::Paused);

    // Une fois la réconciliation réussie, `pending_requeue` est bien remis à `false` :
    // un tick suivant n'invoque plus `requeue_paused_jobs`.
    env.e.fail_next_thermal_requeue();
    assert!(!env.e.thermal_tick_at(t1 + 2_000).unwrap());

    env.e.run_until_idle(10).unwrap();
    assert_eq!(job(&env, &j_thermal.id).state, JobState::Applied, "{:?}", job(&env, &j_thermal.id).last_error);
    assert_eq!(job(&env, &j_source.id).state, JobState::Paused);
    assert_eq!((local.calls(), cloud.calls()), (1, 0));
}
