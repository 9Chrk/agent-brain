//! Tests du gouverneur, des sondes et de l'analyse sysfs (faux sysfs en répertoire temporaire).
#![allow(clippy::disallowed_methods)]

use crate::os::linux::{power_from_sysfs, thermal_from_sysfs};
use crate::*;
use std::fs;
use std::path::Path;
use vk_types::system::{PowerSource, Regime, SystemSample, ThermalLevel, ThermalMode};

const S: u64 = 1_000;

fn sample(thermal: ThermalLevel, cpu: Option<f32>) -> SystemSample {
    SystemSample { thermal, cpu_load: cpu, power: PowerSource::Unknown, battery_percent: None, logical_cores: Some(8) }
}

fn battery(pct: Option<f32>) -> SystemSample {
    SystemSample { power: PowerSource::Battery, battery_percent: pct, ..sample(ThermalLevel::Nominal, None) }
}

/// Régime obtenu au premier échantillon (montée immédiate depuis `Full`).
fn first_regime(mode: ThermalMode, s: SystemSample) -> Regime {
    let mut g = Governor::new(mode, 0);
    g.observe(s, 0);
    g.regime()
}

#[test]
fn cible_par_mode_et_niveau() {
    use Regime::*;
    use ThermalLevel::*;
    use ThermalMode::*;
    let levels = [Nominal, Fair, Serious, Critical, Unknown];
    let table: [(ThermalMode, [Regime; 5]); 3] = [
        (Performance, [Full, Full, Full, Paused, Full]),
        (Balanced, [Full, Full, Minimal, Paused, Full]),
        (Quiet, [Reduced, Minimal, Paused, Paused, Reduced]),
    ];
    for (mode, expected) in table {
        for (lvl, exp) in levels.iter().zip(expected) {
            assert_eq!(first_regime(mode, sample(*lvl, None)), exp, "{mode:?} / {lvl:?}");
        }
    }
}

#[test]
fn auto_suit_l_alimentation() {
    assert_eq!(first_regime(ThermalMode::Auto, sample(ThermalLevel::Nominal, None)), Regime::Full);
    let ac = SystemSample { power: PowerSource::Ac, ..sample(ThermalLevel::Nominal, None) };
    assert_eq!(first_regime(ThermalMode::Auto, ac), Regime::Full);
    assert_eq!(first_regime(ThermalMode::Auto, battery(Some(80.0))), Regime::Reduced);
    assert_eq!(first_regime(ThermalMode::Auto, battery(None)), Regime::Reduced);
    assert_eq!(first_regime(ThermalMode::Auto, battery(Some(20.0))), Regime::Paused);
    assert_eq!(first_regime(ThermalMode::Auto, battery(Some(5.0))), Regime::Paused);
    let mut hot = battery(Some(80.0));
    hot.thermal = ThermalLevel::Fair;
    assert_eq!(first_regime(ThermalMode::Auto, hot), Regime::Minimal);
}

#[test]
fn montee_immediate() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    assert!(!g.observe(sample(ThermalLevel::Nominal, None), 0));
    assert!(g.observe(sample(ThermalLevel::Serious, None), 5 * S));
    assert_eq!(g.regime(), Regime::Minimal);
    assert!(g.observe(sample(ThermalLevel::Critical, None), 10 * S));
    assert_eq!(g.regime(), Regime::Paused);
    assert!(g.status().reason.contains("critical"));
}

#[test]
fn descente_lente_un_cran_a_la_fois() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Critical, None), 0);
    assert_eq!(g.regime(), Regime::Paused);
    let calm = sample(ThermalLevel::Nominal, None);
    // Calme depuis 0 mais ni CALM_MS ni MIN_DWELL_MS écoulés : on reste en Paused.
    for t in (5..120).step_by(5) {
        assert!(!g.observe(calm.clone(), t * S), "t={t}");
        assert_eq!(g.regime(), Regime::Paused);
    }
    // MIN_DWELL atteint (120 s) : un cran (Minimal), les délais repartent.
    assert!(g.observe(calm.clone(), 120 * S));
    assert_eq!(g.regime(), Regime::Minimal);
    for t in (125..240).step_by(5) {
        assert!(!g.observe(calm.clone(), t * S), "t={t}");
    }
    assert!(g.observe(calm.clone(), 240 * S));
    assert_eq!(g.regime(), Regime::Reduced);
    for t in (245..360).step_by(5) {
        assert!(!g.observe(calm.clone(), t * S), "t={t}");
    }
    assert!(g.observe(calm.clone(), 360 * S));
    assert_eq!(g.regime(), Regime::Full);
    assert!(!g.observe(calm, 365 * S));
}

#[test]
fn calme_interrompu_relance_le_delai() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Serious, None), 0);
    assert_eq!(g.regime(), Regime::Minimal);
    let calm = sample(ThermalLevel::Nominal, None);
    let hot = sample(ThermalLevel::Serious, None);
    g.observe(calm.clone(), 100 * S);
    g.observe(hot, 150 * S); // la cible redevient égale au régime : calme rompu
                             // 100 s plus tard seulement 60 s de calme continu depuis 160 s ne sont pas atteints à 200 s.
    g.observe(calm.clone(), 160 * S);
    assert!(!g.observe(calm.clone(), 200 * S));
    assert!(g.observe(calm, 220 * S));
    assert_eq!(g.regime(), Regime::Reduced);
}

#[test]
fn anti_oscillation_cpu_autour_des_seuils() {
    let run = |mode, lo: f32, hi: f32| {
        let mut g = Governor::new(mode, 0);
        let mut changes = 0;
        for i in 0..360u64 {
            let cpu = if i % 2 == 0 { lo } else { hi };
            if g.observe(sample(ThermalLevel::Nominal, Some(cpu)), i * 5 * S) {
                changes += 1;
            }
        }
        (changes, g.regime())
    };
    assert!(run(ThermalMode::Balanced, 84.0, 86.0).0 <= 2);
    assert!(run(ThermalMode::Balanced, 60.0, 90.0).0 <= 2);
    assert!(run(ThermalMode::Quiet, 38.0, 62.0).0 <= 3);
    assert!(run(ThermalMode::Quiet, 60.0, 90.0).0 <= 3);
    // Aucun des deux signaux ne dépasse Reduced en Balanced.
    assert!(run(ThermalMode::Balanced, 60.0, 90.0).1 <= Regime::Reduced);
}

#[test]
fn cpu_auto_induit_ne_pause_jamais() {
    for mode in [ThermalMode::Balanced, ThermalMode::Quiet] {
        let mut g = Governor::new(mode, 0);
        let mut max = Regime::Full;
        for i in 0..720u64 {
            g.observe(sample(ThermalLevel::Nominal, Some(100.0)), i * 5 * S);
            max = max.max(g.regime());
        }
        assert!(max < Regime::Paused, "{mode:?}");
    }
    assert_eq!(first_regime(ThermalMode::Balanced, sample(ThermalLevel::Nominal, Some(100.0))), Regime::Reduced);
    assert_eq!(first_regime(ThermalMode::Quiet, sample(ThermalLevel::Nominal, Some(100.0))), Regime::Minimal);
    assert_eq!(first_regime(ThermalMode::Performance, sample(ThermalLevel::Nominal, Some(100.0))), Regime::Full);
}

#[test]
fn schmitt_relache_sous_le_seuil_bas() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Nominal, Some(95.0)), 0);
    assert_eq!(g.regime(), Regime::Reduced);
    // 70 % reste entre 65 et 85 : toujours armé (EMA ≥ 65 pendant un moment).
    let mut t = 5;
    while t < 600 {
        g.observe(sample(ThermalLevel::Nominal, Some(30.0)), t * S);
        t += 5;
    }
    assert_eq!(g.regime(), Regime::Full);
}

#[test]
fn set_mode_est_immediat_dans_les_deux_sens() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Fair, None), 0);
    assert_eq!(g.regime(), Regime::Full);
    assert!(g.set_mode(ThermalMode::Quiet, S));
    assert_eq!(g.regime(), Regime::Minimal);
    assert_eq!(g.mode(), ThermalMode::Quiet);
    // Retour à Performance : pas de délai de descente.
    assert!(g.set_mode(ThermalMode::Performance, 2 * S));
    assert_eq!(g.regime(), Regime::Full);
    assert!(!g.set_mode(ThermalMode::Performance, 3 * S));
}

#[test]
fn statut_et_bridage() {
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Serious, Some(50.0)), 0);
    let st = g.status();
    assert_eq!(st.regime, Regime::Minimal);
    assert!(!st.fan_speed_readable);
    assert_eq!(st.cpu_load_smoothed, Some(50.0));
    assert_eq!(st.throttle, throttle_for(Regime::Minimal, Some(8)));
    assert!(st.reason.contains("serious"));
    assert_eq!(g.throttle().local.num_thread, Some(2));
}

#[test]
fn throttle_cores() {
    let t = throttle_for(Regime::Full, Some(8));
    assert_eq!((t.max_concurrent_jobs, t.local_llm_paused, t.cooldown_ms), (1, false, 0));
    assert_eq!((t.local.num_thread, t.local.num_ctx), (None, None));
    assert_eq!(throttle_for(Regime::Reduced, Some(8)).local.num_thread, Some(4));
    assert_eq!(throttle_for(Regime::Reduced, Some(2)).local.num_thread, Some(2));
    assert_eq!(throttle_for(Regime::Reduced, Some(1)).local.num_thread, Some(2));
    assert_eq!(throttle_for(Regime::Reduced, None).local.num_thread, None);
    let m = throttle_for(Regime::Minimal, Some(8));
    assert_eq!((m.local.num_thread, m.local.num_ctx, m.cooldown_ms), (Some(2), Some(2048), 10_000));
    assert_eq!(throttle_for(Regime::Minimal, Some(2)).local.num_thread, Some(1));
    let p = throttle_for(Regime::Paused, Some(16));
    assert_eq!((p.max_concurrent_jobs, p.local_llm_paused, p.local.num_thread), (0, true, Some(4)));
    assert_eq!(p.cooldown_ms, 30_000);
    assert_eq!(throttle_for(Regime::Reduced, Some(8)).local.num_ctx, Some(4096));
}

#[test]
fn regimes_ordonnes() {
    assert!(Regime::Full < Regime::Reduced && Regime::Reduced < Regime::Minimal && Regime::Minimal < Regime::Paused);
    assert_eq!(ThermalMode::default(), ThermalMode::Balanced);
}

#[test]
fn sonde_simulee_repete_le_dernier() {
    let a = sample(ThermalLevel::Fair, Some(10.0));
    let b = sample(ThermalLevel::Serious, Some(20.0));
    let mut p = SimulatedProbe::new(vec![a.clone(), b.clone()]);
    assert_eq!(p.sample(), a);
    assert_eq!(p.sample(), b);
    assert_eq!(p.sample(), b);
    p.push(a.clone());
    assert_eq!(p.sample(), a);
    assert_eq!(p.sample(), a);
    assert_eq!(SimulatedProbe::new(vec![]).sample(), SystemSample::unknown());
    assert_eq!(NullProbe.sample(), SystemSample::unknown());
}

#[test]
fn sonde_os_ne_panique_pas() {
    let mut p = OsProbe::new();
    let first = p.sample();
    assert!(first.cpu_load.is_none());
    let _ = p.sample();
}

fn put(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

#[test]
fn sysfs_thermique() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Unknown);
    fs::create_dir_all(d.path().join("class/thermal/cooling_device0")).unwrap();
    put(d.path(), "class/thermal/cooling_device0/temp", "99000");
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Unknown);
    put(d.path(), "class/thermal/thermal_zone0/temp", "45000\n");
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Nominal);
    put(d.path(), "class/thermal/thermal_zone1/temp", "85000\n");
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Serious);
    put(d.path(), "class/thermal/thermal_zone2/temp", "garbage");
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Serious);
    put(d.path(), "class/thermal/thermal_zone3/temp", "95000");
    assert_eq!(thermal_from_sysfs(d.path()), ThermalLevel::Critical);
    for (milli, lvl) in [("69999", ThermalLevel::Nominal), ("70000", ThermalLevel::Fair), ("80000", ThermalLevel::Serious)] {
        let e = tempfile::tempdir().unwrap();
        put(e.path(), "class/thermal/thermal_zone0/temp", milli);
        assert_eq!(thermal_from_sysfs(e.path()), lvl, "{milli}");
    }
}

#[test]
fn sysfs_alimentation() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(power_from_sysfs(d.path()), (PowerSource::Unknown, None));
    put(d.path(), "class/power_supply/BAT0/type", "Battery\n");
    put(d.path(), "class/power_supply/BAT0/status", "Discharging\n");
    put(d.path(), "class/power_supply/BAT0/capacity", "42\n");
    assert_eq!(power_from_sysfs(d.path()), (PowerSource::Battery, Some(42.0)));
    put(d.path(), "class/power_supply/AC/type", "Mains\n");
    put(d.path(), "class/power_supply/AC/online", "0\n");
    assert_eq!(power_from_sysfs(d.path()), (PowerSource::Battery, Some(42.0)));
    put(d.path(), "class/power_supply/AC/online", "1\n");
    assert_eq!(power_from_sysfs(d.path()), (PowerSource::Ac, Some(42.0)));

    let e = tempfile::tempdir().unwrap();
    put(e.path(), "class/power_supply/BAT0/type", "Battery");
    put(e.path(), "class/power_supply/BAT0/status", "Full");
    put(e.path(), "class/power_supply/BAT0/capacity", "100");
    assert_eq!(power_from_sysfs(e.path()), (PowerSource::Ac, Some(100.0)));
}

#[test]
fn non_finite_samples_do_not_poison_ema_and_governor_recovers() {
    // Premier échantillon non fini : EMA reste None et régime Full.
    let mut fresh = Governor::new(ThermalMode::Balanced, 0);
    fresh.observe(sample(ThermalLevel::Nominal, Some(f32::NAN)), 0);
    fresh.observe(sample(ThermalLevel::Nominal, Some(f32::INFINITY)), 5 * S);
    assert!(fresh.status().cpu_load_smoothed.is_none());
    assert_eq!(fresh.regime(), Regime::Full);

    // Batterie non finie en mode Auto : ignorée (pas de pause abusive sur -inf).
    assert_eq!(first_regime(ThermalMode::Auto, battery(Some(f32::NAN))), Regime::Reduced);
    assert_eq!(first_regime(ThermalMode::Auto, battery(Some(f32::NEG_INFINITY))), Regime::Reduced);

    // Montée en Reduced puis injection de NaN / ±inf : EMA reste finie et redescend à Full.
    let mut g = Governor::new(ThermalMode::Balanced, 0);
    g.observe(sample(ThermalLevel::Nominal, Some(95.0)), 0);
    assert_eq!(g.regime(), Regime::Reduced);
    g.observe(sample(ThermalLevel::Nominal, Some(f32::NAN)), 5 * S);
    g.observe(sample(ThermalLevel::Nominal, Some(f32::INFINITY)), 10 * S);
    g.observe(sample(ThermalLevel::Nominal, Some(f32::NEG_INFINITY)), 15 * S);
    assert!(g.status().cpu_load_smoothed.is_some_and(f32::is_finite));

    let mut t = 20;
    while t < 600 {
        g.observe(sample(ThermalLevel::Nominal, Some(20.0)), t * S);
        t += 5;
    }
    assert!(g.status().cpu_load_smoothed.is_some_and(f32::is_finite));
    assert_eq!(g.regime(), Regime::Full);
}
