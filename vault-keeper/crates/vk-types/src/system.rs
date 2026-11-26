//! Types de la régulation thermique (Lot E1, voir `docs/architecture/thermal.md`).
//! Aucune IO : la sonde et le gouverneur vivent dans `vk-system`.

use serde::{Deserialize, Serialize};

/// Profil choisi par l'utilisateur (`app.thermal_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ThermalMode {
    Performance,
    #[default]
    Balanced,
    Quiet,
    Auto,
}

/// Niveau thermique rapporté par l'OS (`Unknown` si non lisible).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ThermalLevel {
    Nominal,
    Fair,
    Serious,
    Critical,
    Unknown,
}

/// Alimentation de la machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PowerSource {
    Ac,
    Battery,
    Unknown,
}

/// Un échantillon de l'état de la machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SystemSample {
    pub thermal: ThermalLevel,
    /// Charge CPU globale, 0–100.
    pub cpu_load: Option<f32>,
    pub power: PowerSource,
    pub battery_percent: Option<f32>,
    pub logical_cores: Option<u32>,
}

impl SystemSample {
    /// Échantillon où rien n'est lisible.
    pub fn unknown() -> Self {
        Self { thermal: ThermalLevel::Unknown, cpu_load: None, power: PowerSource::Unknown, battery_percent: None, logical_cores: None }
    }
}

/// Régime de fonctionnement, ordonné du plus libre au plus restrictif.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Regime {
    Full,
    Reduced,
    Minimal,
    Paused,
}

/// Réglages suggérés au LLM local (Ollama) ; `None` = défaut du fournisseur.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LocalHints {
    pub num_thread: Option<u32>,
    pub num_ctx: Option<u32>,
}

/// Bridage appliqué par le moteur pour un régime donné.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Throttle {
    /// 0 = le worker ne démarre plus de job.
    pub max_concurrent_jobs: u8,
    pub local_llm_paused: bool,
    pub local: LocalHints,
    /// Pause entre deux jobs.
    pub cooldown_ms: u64,
}

/// État thermique exposé à l'UI et à la CLI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThermalStatus {
    pub mode: ThermalMode,
    pub regime: Regime,
    pub throttle: Throttle,
    pub sample: Option<SystemSample>,
    pub cpu_load_smoothed: Option<f32>,
    /// Explication courte, en français.
    pub reason: String,
    /// Toujours `false` : la vitesse des ventilateurs n'est pas lisible.
    pub fan_speed_readable: bool,
}
