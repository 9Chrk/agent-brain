//! Lecture de l'état thermique et de l'alimentation, par OS. Tout est en lecture
//! seule ; les fonctions d'analyse de `linux` ne dépendent pas de l'OS (testables partout).

use vk_types::system::{PowerSource, ThermalLevel};

pub mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Niveau thermique de l'OS courant (`Unknown` si non lisible).
pub fn thermal() -> ThermalLevel {
    #[cfg(target_os = "linux")]
    {
        linux::thermal_from_sysfs(std::path::Path::new("/sys"))
    }
    #[cfg(target_os = "macos")]
    {
        macos::thermal()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        ThermalLevel::Unknown
    }
}

/// Alimentation et pourcentage de batterie de l'OS courant.
pub fn power() -> (PowerSource, Option<f32>) {
    #[cfg(target_os = "linux")]
    {
        linux::power_from_sysfs(std::path::Path::new("/sys"))
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        battery_power()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        (PowerSource::Unknown, None)
    }
}

/// Alimentation via `starship-battery` (macOS et Windows) : une batterie en
/// décharge → `Battery` (avec son pourcentage), sinon `Ac` ; erreur → `Unknown`.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn battery_power() -> (PowerSource, Option<f32>) {
    use starship_battery::{Manager, State};
    let Ok(manager) = Manager::new() else { return (PowerSource::Unknown, None) };
    let Ok(batteries) = manager.batteries() else { return (PowerSource::Unknown, None) };
    let mut percent = None;
    let mut seen = false;
    for b in batteries.flatten() {
        seen = true;
        let pct = b.state_of_charge().value * 100.0;
        if b.state() == State::Discharging {
            return (PowerSource::Battery, Some(pct));
        }
        percent = Some(pct);
    }
    // Aucune batterie (poste fixe) : on ne sait pas, mais ce n'est pas la batterie.
    if seen {
        (PowerSource::Ac, percent)
    } else {
        (PowerSource::Unknown, None)
    }
}
