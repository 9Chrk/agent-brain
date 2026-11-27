//! Résultat de l'analyse (lecture seule) du dossier choisi pour le coffre (onboarding).

use serde::{Deserialize, Serialize};

/// Ce que contient le dossier analysé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum VaultScanKind {
    /// Le dossier contient `.obsidian/` : c'est un coffre.
    Vault,
    /// Le dossier n'est pas un coffre mais contient des coffres (sous-dossiers).
    Parent,
    /// Dossier existant sans coffre : le dossier deviendra le coffre.
    Empty,
    /// Le dossier n'existe pas encore (il sera créé).
    Missing,
    /// Le dossier est à l'intérieur d'un coffre (`vaults[0]` = ce coffre).
    InsideVault,
    /// Chemin non dossier ou illisible (`message` explique).
    Invalid,
}

/// Un coffre trouvé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FoundVault {
    pub name: String,
    pub path: String,
    /// Nombre de notes `.md` au premier niveau (estimation bornée), `None` si non calculé.
    pub notes_estimate: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VaultScan {
    /// Chemin analysé, `~` développé.
    pub path: String,
    pub kind: VaultScanKind,
    pub vaults: Vec<FoundVault>,
    /// Vrai si la recherche a été coupée par les bornes (profondeur / nombre d'entrées).
    pub truncated: bool,
    /// Détail lisible pour `Invalid`.
    pub message: Option<String>,
}
