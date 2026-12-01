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
pub mod route;

use std::collections::BTreeSet;
use vk_config::{LlmPolicy, Profile};
use vk_types::{LlmTask, ProviderKind, Sensitivity, VkError, VkResult};

pub use egress::{EgressGuard, EgressSink, GuardedHttp, NullSink};
pub use pricing::Pricing;

/// Un fournisseur est-il utilisable ? (existe, actif, pas en pause, autorisé pour la
/// sensibilité et par la politique : `local_only` ⇒ local, `off` ⇒ aucun.)
/// Prédicat partagé par [`select`] et [`route::resolve`].
pub(crate) fn usable_kind(profile: &Profile, id: &str, sensitivity: Sensitivity, paused: &BTreeSet<String>) -> Option<ProviderKind> {
    let pol = profile.llm.policy;
    if pol == LlmPolicy::Off {
        return None;
    }
    let p = profile.provider(id)?;
    if !p.enabled || !p.kind.allows(sensitivity) || paused.contains(id) {
        return None;
    }
    if pol == LlmPolicy::LocalOnly && p.kind != ProviderKind::Local {
        return None;
    }
    Some(p.kind)
}

/// Version publique de [`usable_kind`] : le fournisseur est-il utilisable maintenant ?
/// (politique, activation, pause, sensibilité). Sert à revérifier une route mémorisée.
pub fn is_usable(profile: &Profile, id: &str, sensitivity: Sensitivity, paused: &BTreeSet<String>) -> bool {
    usable_kind(profile, id, sensitivity, paused).is_some()
}

/// Choisit le fournisseur d'une tâche.
///
/// 1. `llm.policy = off` → aucun.
/// 2. Fournisseur routé (`llm.routing.<tâche>`) s'il accepte la sensibilité et n'est pas en pause.
/// 3. Sinon (pause / sensibilité) : repli local si `local_fallback`, puis ordre de la politique.
///    Un fournisseur `enabled = false` est ignoré ; routé, il se comporte comme en pause.
///    À type égal, tri par `priority` (croissante) puis ordre de déclaration.
/// 4. `secret` ⇒ uniquement `local` ; `local_only` ⇒ uniquement `local`.
pub fn select(profile: &Profile, task: LlmTask, sensitivity: Sensitivity, paused: &BTreeSet<String>) -> VkResult<String> {
    let pol = profile.llm.policy;
    if pol == LlmPolicy::Off {
        return Err(VkError::Config("IA désactivée (llm.policy = off)".into()));
    }
    let usable = |id: &str| usable_kind(profile, id, sensitivity, paused);
    let no_pauses = BTreeSet::new();
    let routed = profile.llm.routing.get(task.as_str());
    let mut routed_paused = false;
    if let Some(id) = routed {
        if usable(id).is_some() {
            return Ok(id.clone());
        }
        routed_paused = paused.contains(id) && usable_kind(profile, id, sensitivity, &no_pauses).is_some();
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
    let order = if routed.is_some() { &[ProviderKind::Local] } else { order };
    for &kind in order {
        // À type égal : `priority` croissante, puis ordre de déclaration (min_by_key garde le premier).
        let best = profile.providers.iter().filter(|p| p.kind == kind && usable(&p.id).is_some()).min_by_key(|p| p.priority);
        if let Some(p) = best {
            return Ok(p.id.clone());
        }
    }
    let eligible_paused = profile
        .providers
        .iter()
        .any(|p| order.contains(&p.kind) && paused.contains(&p.id) && usable_kind(profile, &p.id, sensitivity, &no_pauses).is_some());
    if eligible_paused || routed_paused {
        return Err(VkError::Paused("tous les fournisseurs utilisables sont en pause".into()));
    }
    if sensitivity == Sensitivity::Secret {
        return Err(VkError::Sensitivity("contenu « secret » : aucun fournisseur local disponible".into()));
    }
    Err(VkError::Config("aucun fournisseur LLM configuré".into()))
}

#[cfg(test)]
mod tests;
