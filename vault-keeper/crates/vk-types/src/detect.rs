//! Détection des LLM disponibles sur la machine (lot D5) : résultat partagé avec l'UI.

use serde::{Deserialize, Serialize};

/// Résultat d'un sondage d'Ollama sur la boucle locale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OllamaProbe {
    pub base_url: String,
    pub reachable: bool,
    /// Noms des modèles installés (`/api/tags`).
    pub models: Vec<String>,
    pub error: Option<String>,
}

/// Agent CLI trouvé dans le `PATH`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DetectedAgent {
    /// Nom du binaire (`claude`, `qwen`…).
    pub name: String,
    /// Adaptateur à utiliser (`claude-code`, `qwen-code`…).
    pub adapter: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LlmDetection {
    pub ollama: OllamaProbe,
    pub agents: Vec<DetectedAgent>,
}
