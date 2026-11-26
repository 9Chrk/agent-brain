//! Régulation thermique (Lot E1) : sondes **en lecture seule** de l'état de la
//! machine (thermique, CPU, secteur/batterie) et **gouverneur pur** qui en déduit
//! un régime de fonctionnement. Voir `docs/architecture/thermal.md`.
//!
//! Aucune écriture, aucun réseau, aucun sous-process ; jamais bloquant : ce qui
//! ne se lit pas vaut `Unknown` / `None`.

pub mod governor;
pub mod os;
pub mod probe;

pub use governor::{throttle_for, Governor, CALM_MS, EMA_ALPHA, MIN_DWELL_MS, SAMPLE_PERIOD_AC_MS, SAMPLE_PERIOD_BATTERY_MS};
pub use probe::{NullProbe, OsProbe, SimulatedProbe, SystemProbe};

#[cfg(test)]
mod tests;
