//! Configuration de la capture des sessions d'agents (port de `kb/config.json` → `capture`).
//!
//! Sans `vault`, la capture est **désactivée** (message clair) : on ne devine
//! jamais un coffre de mémoire.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureCfg {
    pub enabled: bool,
    /// Nombre minimal de nouveaux tours utilisateur pour extraire des faits.
    pub min_new_user_turns: usize,
    /// … ou nombre minimal de nouveaux caractères.
    pub min_new_chars: usize,
    /// Tours utilisateur minimum (au total) pour produire un récap en fin de session.
    pub recap_min_user_turns: usize,
    /// **Inutilisé** (conservé pour l'import de `kb/config.json` et la compatibilité du profil) :
    /// les faits capturés ne portent pas de confiance, c'est leur `status` (`confirmed` /
    /// `hypothesis`) qui tranche — les hypothèses vont dans `<inbox>/a-valider`.
    #[serde(serialize_with = "crate::serialize_f32_clean")]
    pub min_confidence: f32,
    /// Sous-chaînes d'outils signalant un jalon (commit, push, déploiement…).
    pub milestone_patterns: Vec<String>,
    /// Taille max (caractères) de l'extrait de transcript envoyé au LLM.
    pub max_transcript_chars: usize,
    /// Coffre de mémoire des agents (ex. `AgentMemory`). `None` ⇒ capture désactivée.
    pub vault: Option<String>,
    /// Coffre des préférences personnelles (ex. `PersonalVault`).
    pub prefs_vault: Option<String>,
    pub prefs_note: String,
    pub projects_dir: String,
    pub sessions_dir: String,
    pub runbooks_dir: String,
    pub architecture_dir: String,
    pub index_note: String,
}

impl Default for CaptureCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            min_new_user_turns: 3,
            min_new_chars: 3000,
            recap_min_user_turns: 4,
            min_confidence: 0.7,
            milestone_patterns: ["git commit", "gh pr create", "git push", "vercel deploy", "npm publish"].map(String::from).to_vec(),
            max_transcript_chars: 15000,
            vault: None,
            prefs_vault: None,
            prefs_note: "03-Ressources/profil-et-preferences".into(),
            projects_dir: "01-Projets".into(),
            sessions_dir: "05-Sessions".into(),
            runbooks_dir: "03-Debug-Runbooks".into(),
            architecture_dir: "02-Architecture".into(),
            index_note: "00-Index/MEMORY".into(),
        }
    }
}

impl CaptureCfg {
    /// Capture utilisable : activée **et** un coffre de mémoire configuré.
    pub fn active(&self) -> bool {
        self.enabled && self.vault.is_some()
    }

    /// Raison lisible si la capture est inactive.
    pub fn inactive_reason(&self) -> Option<&'static str> {
        if !self.enabled {
            Some("capture désactivée (capture.enabled = false)")
        } else if self.vault.is_none() {
            Some("capture désactivée : aucun coffre de mémoire (renseignez `capture.vault` dans le profil)")
        } else {
            None
        }
    }

    /// Erreurs de validation ; `vault_exists` dit si un id de coffre existe.
    pub fn validate(&self, vault_exists: impl Fn(&str) -> bool) -> Vec<String> {
        let mut e = vec![];
        for (name, v) in [("capture.vault", &self.vault), ("capture.prefs_vault", &self.prefs_vault)] {
            if let Some(id) = v {
                if !vault_exists(id) {
                    e.push(format!("{name} → coffre inconnu {id}"));
                }
            }
        }
        for (name, p) in [
            ("projects_dir", &self.projects_dir),
            ("sessions_dir", &self.sessions_dir),
            ("runbooks_dir", &self.runbooks_dir),
            ("architecture_dir", &self.architecture_dir),
        ] {
            if !vk_types::distill::is_safe_relative(p) || p.contains('/') {
                e.push(format!("capture.{name} : nom de dossier invalide « {p} »"));
            }
        }
        for (name, p) in [("prefs_note", &self.prefs_note), ("index_note", &self.index_note)] {
            if !vk_types::distill::is_safe_relative(p) {
                e.push(format!("capture.{name} : chemin invalide « {p} »"));
            }
        }
        if !(0.0..=1.0).contains(&self.min_confidence) {
            e.push("capture.min_confidence hors [0,1]".into());
        }
        if self.max_transcript_chars < 500 {
            e.push("capture.max_transcript_chars trop petit (< 500)".into());
        }
        e
    }
}
