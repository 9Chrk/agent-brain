//! Régulation thermique (Lot E1) : branche le gouverneur pur de `vk-system` sur le moteur.
//! Règles et seuils : `docs/architecture/thermal.md`.
//!
//! * La pause thermique du LLM local est **en mémoire** : jamais persistée, jamais un
//!   `PauseScope`, aucun `PauseChanged`. Elle est fusionnée dans `paused_providers()`.
//! * Les appels en cours ne sont pas annulés ; le suivant attend.
//! * Aucune bascule silencieuse vers le cloud : la sélection de fournisseur le garantit déjà.

use crate::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use vk_system::{Governor, NullProbe, SystemProbe, SAMPLE_PERIOD_AC_MS, SAMPLE_PERIOD_BATTERY_MS};
use vk_types::system::{LocalHints, PowerSource, ThermalMode, ThermalStatus, Throttle};
use vk_types::{Event, ProviderKind, VkError, VkResult};

/// Plus grande tranche de sommeil : l'arrêt (drop du handle) reste rapide.
const SLEEP_SLICE_MS: u64 = 250;

/// État thermique du moteur : gouverneur + sonde derrière des verrous, horloge de référence.
pub(crate) struct Thermal {
    gov: Mutex<Governor>,
    probe: Mutex<Box<dyn SystemProbe>>,
    epoch: Instant,
    /// Reprise des jobs en pause thermique en attente de confirmation (réessayée au tick suivant si échec transitoire).
    pending_requeue: AtomicBool,
    #[cfg(test)]
    fail_next_requeue: AtomicBool,
}

impl Thermal {
    /// Sonde nulle (tout `Unknown`) : aucun test ne dépend de la machine.
    pub(crate) fn new(mode: ThermalMode) -> Self {
        Self {
            gov: Mutex::new(Governor::new(mode, 0)),
            probe: Mutex::new(Box::new(NullProbe)),
            epoch: Instant::now(),
            pending_requeue: AtomicBool::new(false),
            #[cfg(test)]
            fail_next_requeue: AtomicBool::new(false),
        }
    }

    fn gov(&self) -> MutexGuard<'_, Governor> {
        self.gov.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// Dort `total` par tranches de 250 ms au plus, en s'arrêtant dès que `stop` est levé.
pub(crate) fn sleep_unless_stopped(total: Duration, stop: &AtomicBool) {
    let end = Instant::now() + total;
    while !stop.load(Ordering::SeqCst) {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(SLEEP_SLICE_MS)));
    }
}

/// Fil d'échantillonnage thermique ; il s'arrête quand le handle est abandonné.
pub struct ThermalHandle {
    stop: Arc<AtomicBool>,
}

impl Drop for ThermalHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Engine {
    /// Remplace la sonde (tests : `SimulatedProbe` ; app : `OsProbe`).
    pub fn set_system_probe(&self, probe: Box<dyn SystemProbe>) {
        *self.thermal.probe.lock().unwrap_or_else(|p| p.into_inner()) = probe;
    }

    /// Un pas de régulation à l'instant injecté `now_ms` : échantillon → gouverneur → effets.
    /// Retourne `true` si le régime a changé.
    pub fn thermal_tick_at(&self, now_ms: u64) -> VkResult<bool> {
        let sample = self.thermal.probe.lock().unwrap_or_else(|p| p.into_inner()).sample();
        let (changed, was_paused, status) = {
            let mut g = self.thermal.gov();
            let was_paused = g.throttle().local_llm_paused;
            let changed = g.observe(sample, now_ms);
            (changed, was_paused, g.status())
        };
        if changed {
            self.apply_thermal(was_paused, status)?;
        } else if !status.throttle.local_llm_paused && self.thermal.pending_requeue.load(Ordering::Acquire) {
            self.try_requeue_paused_jobs()?;
            self.thermal.pending_requeue.store(false, Ordering::Release);
        }
        Ok(changed)
    }

    /// Un pas de régulation à l'heure courante (ms écoulées depuis l'ouverture du moteur).
    pub fn thermal_tick(&self) -> VkResult<bool> {
        self.thermal_tick_at(self.thermal.now_ms())
    }

    pub fn thermal_status(&self) -> ThermalStatus {
        self.thermal.gov().status()
    }

    pub fn thermal_throttle(&self) -> Throttle {
        self.thermal.gov().throttle()
    }

    /// Change le profil thermique : persisté dans `app.thermal_mode`, appliqué immédiatement.
    pub fn set_thermal_mode(&self, mode: ThermalMode) -> VkResult<ThermalStatus> {
        self.update_profile_retrying(|p| {
            p.app.thermal_mode = mode;
            Ok(())
        })?;
        let (was_paused, status) = self.gov_set_mode(mode);
        // Le mode a changé : l'événement part toujours, même si le régime reste identique.
        self.apply_thermal(was_paused, status.clone())?;
        Ok(status)
    }

    /// Refuse d'entrer dans une étape LLM tant que le LLM local est en pause thermique
    /// (le job passe `Paused` et sera remis en file à la reprise).
    pub(crate) fn thermal_gate(&self) -> VkResult<()> {
        if self.thermal_throttle().local_llm_paused {
            return Err(VkError::Paused("pause thermique".into()));
        }
        Ok(())
    }

    /// Applique `mode` au gouverneur ; renvoie (LLM local en pause avant, nouveau statut).
    /// À appeler sous le verrou d'écriture du profil, puis `apply_thermal` après l'avoir relâché.
    fn gov_set_mode(&self, mode: ThermalMode) -> (bool, ThermalStatus) {
        let mut g = self.thermal.gov();
        let was_paused = g.throttle().local_llm_paused;
        g.set_mode(mode, self.thermal.now_ms());
        (was_paused, g.status())
    }

    /// Profil sauvegardé en bloc (`set_profile`, verrou tenu) : aligne le gouverneur si le mode
    /// diffère. Renvoie les effets à appliquer après avoir relâché le verrou.
    pub(crate) fn sync_thermal_mode_locked(&self, mode: ThermalMode) -> Option<(bool, ThermalStatus)> {
        if self.thermal.gov().mode() == mode {
            return None;
        }
        Some(self.gov_set_mode(mode))
    }

    /// Lance le fil d'échantillonnage (app, `vk daemon`). Pas lancé par `spawn_daemon`.
    pub fn spawn_thermal(self: &Arc<Self>, probe: Box<dyn SystemProbe>) -> ThermalHandle {
        self.set_system_probe(probe);
        let stop = Arc::new(AtomicBool::new(false));
        let (engine, flag) = (self.clone(), stop.clone());
        std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                if let Err(e) = engine.thermal_tick() {
                    engine.hub.log("warn", format!("régulation thermique : {e}"));
                }
                let on_battery = engine.thermal_status().sample.is_some_and(|s| s.power == PowerSource::Battery);
                let period = if on_battery { SAMPLE_PERIOD_BATTERY_MS } else { SAMPLE_PERIOD_AC_MS };
                sleep_unless_stopped(Duration::from_millis(period), &flag);
            }
        });
        ThermalHandle { stop }
    }

    /// Effets d'un changement de régime ou de mode : événement, puis reprise des jobs
    /// si le LLM local sort de la pause thermique (ou si une reprise antérieure reste en attente).
    pub(crate) fn apply_thermal(&self, was_paused: bool, status: ThermalStatus) -> VkResult<()> {
        let local_paused = status.throttle.local_llm_paused;
        if local_paused {
            self.thermal.pending_requeue.store(false, Ordering::Release);
        } else if was_paused {
            self.thermal.pending_requeue.store(true, Ordering::Release);
        }
        self.hub.emit(Event::SystemChanged { status });
        if !local_paused && self.thermal.pending_requeue.load(Ordering::Acquire) {
            self.try_requeue_paused_jobs()?;
            self.thermal.pending_requeue.store(false, Ordering::Release);
        }
        Ok(())
    }

    fn try_requeue_paused_jobs(&self) -> VkResult<()> {
        #[cfg(test)]
        if self.thermal.fail_next_requeue.swap(false, Ordering::AcqRel) {
            return Err(VkError::Other("échec transitoire de reprise thermique simulé".into()));
        }
        self.requeue_paused_jobs()
    }

    #[cfg(test)]
    pub(crate) fn fail_next_thermal_requeue(&self) {
        self.thermal.fail_next_requeue.store(true, Ordering::Release);
    }

    /// Fournisseurs locaux en pause thermique (vide hors régime `Paused`).
    pub(crate) fn thermal_paused_providers(&self) -> Vec<String> {
        if !self.thermal_throttle().local_llm_paused {
            return vec![];
        }
        self.profile().providers.iter().filter(|p| p.kind == ProviderKind::Local).map(|p| p.id.clone()).collect()
    }

    /// Bridage Ollama à joindre à une requête : seulement pour un fournisseur local.
    pub(crate) fn local_hints_for(&self, provider_id: &str) -> LocalHints {
        let local = self.profile().provider(provider_id).is_some_and(|p| p.kind == ProviderKind::Local);
        if local {
            self.thermal_throttle().local
        } else {
            LocalHints::default()
        }
    }
}
