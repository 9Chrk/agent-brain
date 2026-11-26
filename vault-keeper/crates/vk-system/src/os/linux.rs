//! Linux : lecture de `/sys/class/thermal` et `/sys/class/power_supply`.
//! La racine (`/sys` en production) est un paramètre pour tester avec un faux sysfs.

use std::fs;
use std::path::Path;
use vk_types::system::{PowerSource, ThermalLevel};

/// Niveau selon la température maximale (°C) : < 70 nominal, < 80 fair, < 90 serious, sinon critical.
pub fn level_from_celsius(max_c: f32) -> ThermalLevel {
    if max_c < 70.0 {
        ThermalLevel::Nominal
    } else if max_c < 80.0 {
        ThermalLevel::Fair
    } else if max_c < 90.0 {
        ThermalLevel::Serious
    } else {
        ThermalLevel::Critical
    }
}

fn read_trim(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// Max des `<root>/class/thermal/thermal_zone*/temp` (millidegrés) → niveau ;
/// aucune zone lisible → `Unknown`.
pub fn thermal_from_sysfs(root: &Path) -> ThermalLevel {
    let Ok(entries) = fs::read_dir(root.join("class/thermal")) else {
        return ThermalLevel::Unknown;
    };
    let max_milli = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| read_trim(&e.path().join("temp"))?.parse::<i64>().ok())
        .max();
    match max_milli {
        Some(m) => level_from_celsius(m as f32 / 1000.0),
        None => ThermalLevel::Unknown,
    }
}

/// Alimentation depuis `<root>/class/power_supply/*` : un `Mains` en ligne → `Ac` ;
/// sinon une batterie en décharge → `Battery` ; une batterie sans décharge → `Ac` ;
/// rien de lisible → `Unknown`. Le pourcentage est celui de la batterie, si présente.
pub fn power_from_sysfs(root: &Path) -> (PowerSource, Option<f32>) {
    let Ok(entries) = fs::read_dir(root.join("class/power_supply")) else {
        return (PowerSource::Unknown, None);
    };
    let (mut mains_online, mut has_battery, mut discharging) = (false, false, false);
    let mut percent = None;
    for e in entries.flatten() {
        let p = e.path();
        match read_trim(&p.join("type")).as_deref() {
            Some("Mains") => {
                mains_online |= read_trim(&p.join("online")).as_deref() == Some("1");
            }
            Some("Battery") => {
                has_battery = true;
                discharging |= read_trim(&p.join("status")).as_deref() == Some("Discharging");
                if percent.is_none() {
                    percent = read_trim(&p.join("capacity")).and_then(|c| c.parse::<f32>().ok());
                }
            }
            _ => {}
        }
    }
    if mains_online {
        (PowerSource::Ac, percent)
    } else if discharging {
        (PowerSource::Battery, percent)
    } else if has_battery {
        (PowerSource::Ac, percent)
    } else {
        (PowerSource::Unknown, None)
    }
}
