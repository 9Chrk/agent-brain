//! macOS : `NSProcessInfo.thermalState` (API sûre d'`objc2-foundation`).

use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};
use vk_types::system::ThermalLevel;

pub fn thermal() -> ThermalLevel {
    match NSProcessInfo::processInfo().thermalState() {
        NSProcessInfoThermalState::Nominal => ThermalLevel::Nominal,
        NSProcessInfoThermalState::Fair => ThermalLevel::Fair,
        NSProcessInfoThermalState::Serious => ThermalLevel::Serious,
        NSProcessInfoThermalState::Critical => ThermalLevel::Critical,
        _ => ThermalLevel::Unknown,
    }
}
