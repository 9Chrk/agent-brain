//! Budgets : par fournisseur (`daily_tokens`, `monthly_cost`, mode soft/hard)
//! et global (`llm.monthly_budget`, toujours bloquant) pour le cloud.

use crate::Engine;
use vk_config::{BudgetMode, ProviderCfg};
use vk_types::{today, ProviderKind, VkError, VkResult};

/// Vérifie qu'un appel estimé à `est` tokens respecte les budgets.
/// Hard ⇒ `VkError::Budget` (le job passe en `WaitingBudget`) ; soft ⇒ alerte.
pub fn check(e: &Engine, p: &ProviderCfg, est: u64) -> VkResult<()> {
    let day = today();
    let month: String = day.chars().take(7).collect();
    if let Some(b) = &p.budget {
        let mut over = vec![];
        if let Some(max) = b.daily_tokens {
            let used = e.queue.usage_since(&p.id, &day)?.tokens;
            if used + est > max {
                over.push(format!("{} : {used} + ~{est} tokens > budget du jour {max}", p.id));
            }
        }
        if let Some(max) = b.monthly_cost {
            let used = e.queue.usage_since(&p.id, &month)?.cost;
            if used >= max {
                over.push(format!("{} : {used:.2} $ ≥ budget mensuel {max:.2} $", p.id));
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
            let mut total = 0.0;
            for pc in e.profile().providers.iter().filter(|x| x.kind != ProviderKind::Local) {
                total += e.queue.usage_since(&pc.id, &month)?.cost;
            }
            if total >= max {
                return Err(VkError::Budget(format!("budget cloud mensuel atteint : {total:.2} $ ≥ {max:.2} $")));
            }
        }
    }
    Ok(())
}
