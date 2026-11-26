//! Presets d'usage (règles préfaites) : ce que l'écran Règles affiche et ce qu'une
//! application change dans le profil. Pure donnée, aucune IO.

use serde::{Deserialize, Serialize};

/// Un preset d'usage disponible (étudiant, dev, journal…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PresetInfo {
    /// Identifiant stable (nom du fichier sans extension), ex. `dev`.
    pub id: String,
    pub name: String,
    /// Une phrase en français simple.
    pub summary: String,
    /// À qui il s'adresse.
    pub audience: String,
    /// Nombre de dossiers proposés.
    pub folders: u32,
    /// Nombre de règles de routage proposées.
    pub rules: u32,
    /// `true` si le profil courant contient déjà tout ce que le preset ajouterait.
    pub applied: bool,
}

/// Une règle ajoutée (ou à ajouter) par un preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PresetRuleBrief {
    pub pattern: String,
    pub folder: Option<String>,
    /// Action d'écriture imposée (`split`, `journal`, `tag_link`, `tasks`…).
    pub write_action: Option<String>,
}

/// Différence entre le profil courant et un preset : l'aperçu avant ajout,
/// puis le compte rendu après ajout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PresetDiff {
    pub id: String,
    pub name: String,
    /// Dossiers qui seront (ou ont été) créés.
    pub added_folders: Vec<String>,
    /// Dossiers déjà présents : laissés tels quels.
    pub kept_folders: Vec<String>,
    /// Règles qui seront (ou ont été) ajoutées, après tes règles existantes.
    pub added_rules: Vec<PresetRuleBrief>,
    /// Règles déjà présentes : ignorées.
    pub skipped_rules: u32,
}

impl PresetDiff {
    /// Rien à ajouter : le preset est déjà en place.
    pub fn is_empty(&self) -> bool {
        self.added_folders.is_empty() && self.added_rules.is_empty()
    }
}
