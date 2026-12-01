//! Gouverneur pur : échantillons (+ horloge injectée en ms) → [`Regime`].
//! Aucune IO. Règles : `docs/architecture/thermal.md`.

use vk_types::system::{LocalHints, PowerSource, Regime, SystemSample, ThermalLevel, ThermalMode, ThermalStatus, Throttle};

/// Durée minimale passée dans un régime avant de pouvoir en descendre.
pub const MIN_DWELL_MS: u64 = 120_000;
/// Durée pendant laquelle la cible plus douce doit tenir en continu avant de descendre.
pub const CALM_MS: u64 = 60_000;
pub const SAMPLE_PERIOD_AC_MS: u64 = 5_000;
pub const SAMPLE_PERIOD_BATTERY_MS: u64 = 15_000;
/// Coefficient de la moyenne mobile exponentielle de la charge CPU.
pub const EMA_ALPHA: f32 = 0.3;

/// Batterie à partir de laquelle le mode `Auto` met tout en pause.
const LOW_BATTERY_PERCENT: f32 = 20.0;
/// Bascules de Schmitt du CPU lissé : (armement, relâchement).
const SCHMITT_BALANCED: (f32, f32) = (85.0, 65.0);
const SCHMITT_QUIET: (f32, f32) = (60.0, 40.0);

/// Bridage associé à un régime ; `cores` sert à dimensionner `num_thread`.
pub fn throttle_for(regime: Regime, cores: Option<u32>) -> Throttle {
    let threads = |div: u32, min: u32| cores.map(|c| (c / div).max(min));
    let (jobs, paused, num_thread, num_ctx, cooldown_ms) = match regime {
        Regime::Full => (1, false, None, None, 0),
        Regime::Reduced => (1, false, threads(2, 2), Some(4096), 2_000),
        Regime::Minimal => (1, false, threads(4, 1), Some(2048), 10_000),
        Regime::Paused => (0, true, threads(4, 1), Some(2048), 30_000),
    };
    Throttle { max_concurrent_jobs: jobs, local_llm_paused: paused, local: LocalHints { num_thread, num_ctx }, cooldown_ms }
}

fn level_name(l: ThermalLevel) -> &'static str {
    match l {
        ThermalLevel::Nominal => "nominal",
        ThermalLevel::Fair => "fair",
        ThermalLevel::Serious => "serious",
        ThermalLevel::Critical => "critical",
        ThermalLevel::Unknown => "inconnu",
    }
}

fn step_down(r: Regime) -> Regime {
    match r {
        Regime::Paused => Regime::Minimal,
        Regime::Minimal => Regime::Reduced,
        Regime::Reduced | Regime::Full => Regime::Full,
    }
}

/// Mise à jour d'une bascule de Schmitt : s'arme au-dessus du seuil haut, se relâche sous le bas.
fn schmitt(armed: bool, value: f32, (arm, release): (f32, f32)) -> bool {
    if value >= arm {
        true
    } else if value < release {
        false
    } else {
        armed
    }
}

#[derive(Debug, Clone)]
pub struct Governor {
    mode: ThermalMode,
    regime: Regime,
    /// Instant d'entrée dans le régime courant.
    since_ms: u64,
    /// Instant depuis lequel la cible est en continu plus douce que le régime.
    calm_since_ms: Option<u64>,
    ema: Option<f32>,
    armed_balanced: bool,
    armed_quiet: bool,
    sample: Option<SystemSample>,
    reason: String,
}

impl Governor {
    pub fn new(mode: ThermalMode, now_ms: u64) -> Self {
        Self {
            mode,
            regime: Regime::Full,
            since_ms: now_ms,
            calm_since_ms: None,
            ema: None,
            armed_balanced: false,
            armed_quiet: false,
            sample: None,
            reason: "aucune mesure".into(),
        }
    }

    pub fn regime(&self) -> Regime {
        self.regime
    }

    pub fn mode(&self) -> ThermalMode {
        self.mode
    }

    pub fn throttle(&self) -> Throttle {
        throttle_for(self.regime, self.sample.as_ref().and_then(|s| s.logical_cores))
    }

    pub fn status(&self) -> ThermalStatus {
        ThermalStatus {
            mode: self.mode,
            regime: self.regime,
            throttle: self.throttle(),
            sample: self.sample.clone(),
            cpu_load_smoothed: self.ema,
            reason: self.reason.clone(),
            fan_speed_readable: false,
        }
    }

    /// Changement de profil : la nouvelle cible s'applique immédiatement, dans les deux sens.
    /// Retourne `true` si le régime a changé.
    pub fn set_mode(&mut self, mode: ThermalMode, now_ms: u64) -> bool {
        self.mode = mode;
        let sample = self.sample.clone().unwrap_or_else(SystemSample::unknown);
        let (target, reason) = self.target(&sample);
        self.reason = reason;
        self.calm_since_ms = None;
        if target == self.regime {
            return false;
        }
        self.regime = target;
        self.since_ms = now_ms;
        true
    }

    /// Intègre un échantillon. Retourne `true` si le régime a changé.
    pub fn observe(&mut self, mut sample: SystemSample, now_ms: u64) -> bool {
        sample.cpu_load = sample.cpu_load.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0));
        sample.battery_percent = sample.battery_percent.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0));
        if let Some(cpu) = sample.cpu_load {
            let ema = match self.ema {
                Some(prev) => EMA_ALPHA * cpu + (1.0 - EMA_ALPHA) * prev,
                None => cpu,
            };
            self.ema = Some(ema);
            self.armed_balanced = schmitt(self.armed_balanced, ema, SCHMITT_BALANCED);
            self.armed_quiet = schmitt(self.armed_quiet, ema, SCHMITT_QUIET);
        }
        let (target, target_reason) = self.target(&sample);
        self.sample = Some(sample);

        let mut changed = false;
        if target > self.regime {
            // Montée immédiate.
            self.regime = target;
            self.since_ms = now_ms;
            self.calm_since_ms = None;
            changed = true;
        } else if target < self.regime {
            let calm_since = *self.calm_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(calm_since) >= CALM_MS && now_ms.saturating_sub(self.since_ms) >= MIN_DWELL_MS {
                // Descente d'un seul cran ; les deux délais repartent.
                self.regime = step_down(self.regime);
                self.since_ms = now_ms;
                self.calm_since_ms = None;
                changed = true;
            }
        } else {
            self.calm_since_ms = None;
        }
        self.reason = if self.regime > target { format!("descente progressive ({target_reason})") } else { target_reason };
        changed
    }

    /// Cible instantanée (sans hystérésis temporelle) et sa raison.
    fn target(&self, s: &SystemSample) -> (Regime, String) {
        let mut mode = self.mode;
        let mut best: (Regime, String) = (Regime::Full, "conditions normales".into());
        let mut consider = |r: Regime, why: String| {
            if r > best.0 {
                best = (r, why);
            }
        };
        if mode == ThermalMode::Auto {
            match (s.power, s.battery_percent.filter(|v| v.is_finite())) {
                (PowerSource::Battery, Some(p)) if p <= LOW_BATTERY_PERCENT => {
                    consider(Regime::Paused, format!("batterie faible ({p:.0} %)"));
                }
                (PowerSource::Battery, _) => {
                    mode = ThermalMode::Quiet;
                    consider(Regime::Reduced, "sur batterie".into());
                }
                _ => mode = ThermalMode::Balanced,
            }
        }
        let thermal_why = || format!("état thermique « {} »", level_name(s.thermal));
        let cpu_why = || format!("CPU lissé {:.0} %", self.ema.unwrap_or(0.0));
        match mode {
            ThermalMode::Performance => {
                if s.thermal == ThermalLevel::Critical {
                    consider(Regime::Paused, thermal_why());
                }
            }
            ThermalMode::Balanced | ThermalMode::Auto => {
                match s.thermal {
                    ThermalLevel::Serious => consider(Regime::Minimal, thermal_why()),
                    ThermalLevel::Critical => consider(Regime::Paused, thermal_why()),
                    _ => {}
                }
                if self.armed_balanced {
                    consider(Regime::Reduced, cpu_why());
                }
            }
            ThermalMode::Quiet => {
                match s.thermal {
                    ThermalLevel::Fair => consider(Regime::Minimal, thermal_why()),
                    ThermalLevel::Serious | ThermalLevel::Critical => {
                        consider(Regime::Paused, thermal_why());
                    }
                    _ => consider(Regime::Reduced, "mode silencieux".into()),
                }
                if self.armed_quiet {
                    consider(Regime::Minimal, cpu_why());
                }
            }
        }
        best
    }
}
