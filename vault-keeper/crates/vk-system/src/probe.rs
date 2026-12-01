//! Sondes : contrat [`SystemProbe`] et trois implémentations (nulle, simulée, OS).

use std::collections::VecDeque;
use vk_types::system::SystemSample;

/// Source d'échantillons. Ne doit jamais bloquer ni échouer : ce qui n'est pas
/// lisible est rapporté `Unknown` / `None`.
pub trait SystemProbe: Send {
    fn sample(&mut self) -> SystemSample;
}

/// Sonde par défaut : tout est inconnu (aucun test ne dépend de la machine).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullProbe;

impl SystemProbe for NullProbe {
    fn sample(&mut self) -> SystemSample {
        SystemSample::unknown()
    }
}

/// Sonde scriptée pour les tests : rejoue une file d'échantillons puis répète le dernier.
#[derive(Debug, Clone)]
pub struct SimulatedProbe {
    script: VecDeque<SystemSample>,
    last: SystemSample,
}

impl SimulatedProbe {
    pub fn new(script: Vec<SystemSample>) -> Self {
        let last = script.last().cloned().unwrap_or_else(SystemSample::unknown);
        Self { script: script.into(), last }
    }

    /// Ajoute un échantillon en fin de script.
    pub fn push(&mut self, sample: SystemSample) {
        self.script.push_back(sample);
    }
}

impl SystemProbe for SimulatedProbe {
    fn sample(&mut self) -> SystemSample {
        if let Some(s) = self.script.pop_front() {
            self.last = s;
        }
        self.last.clone()
    }
}

/// Sonde réelle : thermique et alimentation via l'OS, charge CPU via `sysinfo`.
pub struct OsProbe {
    /// `None` si `sysinfo` n'est pas disponible sur cette machine (charge alors inconnue).
    sys: Option<sysinfo::System>,
    primed: bool,
}

impl OsProbe {
    pub fn new() -> Self {
        Self { sys: sysinfo::System::new().ok(), primed: false }
    }
}

impl Default for OsProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProbe for OsProbe {
    fn sample(&mut self) -> SystemSample {
        let (mut cpu_load, mut cores) = (None, 0);
        if let Some(sys) = self.sys.as_mut() {
            sys.refresh_cpu_usage();
            // Le premier rafraîchissement n'a pas de référence : charge inconnue.
            cpu_load = self.primed.then(|| sys.global_cpu_usage()).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0));
            cores = sys.cpus().len();
        }
        self.primed = true;
        let (power, battery_percent) = crate::os::power();
        let battery_percent = battery_percent.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0));
        SystemSample {
            thermal: crate::os::thermal(),
            cpu_load,
            power,
            battery_percent,
            logical_cores: u32::try_from(cores).ok().filter(|c| *c > 0),
        }
    }
}
