//! Budgets : par fournisseur (`daily_tokens`, `monthly_cost`, mode soft/hard)
//! et global (`llm.monthly_budget`, toujours bloquant) pour le cloud.

use crate::Engine;
use vk_config::{BudgetMode, ProviderCfg};
use vk_types::{today, ProviderKind, VkError, VkResult};

/// Vérifie qu'un appel estimé à `est` tokens et `est_cost` USD respecte les budgets
/// (en tenant compte des appels déjà en vol sur ce moteur).
/// Hard ⇒ `VkError::Budget` (le job passe en `WaitingBudget`) ; soft ⇒ alerte.
pub fn check(e: &Engine, p: &ProviderCfg, est: u64, est_cost: f64) -> VkResult<()> {
    let day = today();
    let month: String = day.chars().take(7).collect();
    let (inflight_tok, inflight_cost) = e.inflight_usage_for(Some(&p.id));
    if let Some(b) = &p.budget {
        let mut over = vec![];
        if let Some(max) = b.daily_tokens {
            let used = e.queue.usage_since(&p.id, &day)?.tokens + inflight_tok;
            if used + est > max {
                over.push(format!("{} : {used} + ~{est} tokens > budget du jour {max}", p.id));
            }
        }
        if let Some(max) = b.monthly_cost {
            let used = e.queue.usage_since(&p.id, &month)?.cost + inflight_cost;
            if used >= max || (est_cost > 0.0 && used + est_cost > max) {
                over.push(format!("{} : {:.2} $ ≥ budget mensuel {max:.2} $", p.id, used + est_cost));
            }
        }
        if !over.is_empty() {
            let msg = over.join(" ; ");
            match b.mode {
                BudgetMode::Hard => return Err(VkError::Budget(msg)),
                BudgetMode::Soft => e.hub.log("warn", format!("budget dépassé (mode soft) : {msg}")),
            }
        }
    }
    if p.kind != ProviderKind::Local {
        if let Some(max) = e.profile().llm.monthly_budget.filter(|m| *m > 0.0) {
            let mut total = e.inflight_usage_for(None).1;
            for pc in e.profile().providers.iter().filter(|x| x.kind != ProviderKind::Local) {
                total += e.queue.usage_since(&pc.id, &month)?.cost;
            }
            if total >= max || (est_cost > 0.0 && total + est_cost > max) {
                return Err(VkError::Budget(format!("budget cloud mensuel atteint : {:.2} $ ≥ {max:.2} $", total + est_cost)));
            }
        }
    }
    Ok(())
}
