//! **SEUL** crate réseau de Vault Keeper (P1).
//!
//! * [`egress`] : liste blanche, HTTPS, pas de redirection, DNS filtré, audit.
//! * [`providers`] : Anthropic, OpenAI-compatible, Ollama derrière le trait
//!   [`vk_types::provider::Provider`] (les agents CLI sont dans `vk-agents`).
//! * [`select`] : choix du fournisseur selon la politique, la sensibilité et les pauses.
//! * [`pricing`] : coût estimé à partir de `presets/pricing.toml`.

pub mod detect;
pub mod egress;
pub mod pricing;
pub mod providers;

use std::collections::BTreeSet;
use vk_config::{LlmPolicy, Profile};
use vk_types::{LlmTask, ProviderKind, Sensitivity, VkError, VkResult};

pub use egress::{EgressGuard, EgressSink, GuardedHttp, NullSink};
pub use pricing::Pricing;

/// Choisit le fournisseur d'une tâche.
///
/// 1. `llm.policy = off` → aucun.
/// 2. Fournisseur routé (`llm.routing.<tâche>`) s'il accepte la sensibilité et n'est pas en pause.
/// 3. Sinon (pause / sensibilité) : repli local si `local_fallback`, puis ordre de la politique.
/// 3 bis. Un fournisseur `enabled = false` est ignoré ; routé, il se comporte comme en pause.
///    À type égal, tri par `priority` (croissante) puis ordre de déclaration.
/// 4. `secret` ⇒ uniquement `local` ; `local_only` ⇒ uniquement `local`.
pub fn select(profile: &Profile, task: LlmTask, sensitivity: Sensitivity, paused: &BTreeSet<String>) -> VkResult<String> {
    let pol = profile.llm.policy;
    if pol == LlmPolicy::Off {
        return Err(VkError::Config("IA désactivée (llm.policy = off)".into()));
    }
    let usable = |id: &str| -> Option<ProviderKind> {
        let p = profile.provider(id)?;
        if !p.enabled {
            return None;
        }
        if !p.kind.allows(sensitivity) {
            return None;
        }
        if pol == LlmPolicy::LocalOnly && p.kind != ProviderKind::Local {
            return None;
        }
        if paused.contains(id) {
            return None;
        }
        Some(p.kind)
    };
    let routed = profile.llm.routing.get(task.as_str());
    if let Some(id) = routed {
        if usable(id).is_some() {
            return Ok(id.clone());
        }
        let routed_paused = paused.contains(id);
        if routed_paused && !profile.llm.local_fallback {
            return Err(VkError::Paused(format!("fournisseur {id} en pause")));
        }
        // Routé mais désactivé : même comportement qu'une pause (repli local ou erreur claire).
        let routed_disabled = profile.provider(id).is_some_and(|p| !p.enabled);
        if routed_disabled && !profile.llm.local_fallback {
            return Err(VkError::Config(format!(
                "le fournisseur « {id} » est désactivé et aucun repli local n'est autorisé (llm.local_fallback = false)"
            )));
        }
    }
    let order: &[ProviderKind] = match pol {
        LlmPolicy::LocalOnly => &[ProviderKind::Local],
        LlmPolicy::LocalFirst => &[ProviderKind::Local, ProviderKind::Api, ProviderKind::Agent],
        LlmPolicy::CloudFirst => &[ProviderKind::Api, ProviderKind::Agent, ProviderKind::Local],
        LlmPolicy::Off => &[],
    };
    // Si un fournisseur était routé mais indisponible, on ne bascule que vers du local
    // (repli « économie de tokens ») : jamais d'un local vers le cloud en douce.
    let order: Vec<ProviderKind> = if routed.is_some() { vec![ProviderKind::Local] } else { order.to_vec() };
    for kind in order {
        // À type égal : `priority` croissante, puis ordre de déclaration (min_by_key garde le premier).
        let best = profile.providers.iter().filter(|p| p.kind == kind && usable(&p.id).is_some()).min_by_key(|p| p.priority);
        if let Some(p) = best {
            return Ok(p.id.clone());
        }
    }
    if sensitivity == Sensitivity::Secret {
        return Err(VkError::Sensitivity("contenu « secret » : aucun fournisseur local disponible".into()));
    }
    if !paused.is_empty() {
        return Err(VkError::Paused("tous les fournisseurs utilisables sont en pause".into()));
    }
    Err(VkError::Config("aucun fournisseur LLM configuré".into()))
}

#[cfg(test)]
mod tests;
