//! Budgets : admission atomique et enregistrement de l'usage dans la file SQLite.

use crate::Engine;
use vk_config::BudgetMode;
use vk_queue::{BudgetEstimate, BudgetUsage};
use vk_types::provider::{CancelToken, Provider};
use vk_types::{today, Event, LlmRequest, PauseScope, ProviderKind, Usage, VkError, VkResult};

impl Engine {
    pub(crate) fn call_budgeted(
        &self,
        provider: &dyn Provider,
        req: &LlmRequest,
        schema: &serde_json::Value,
        cancel: &CancelToken,
    ) -> VkResult<(serde_json::Value, Usage)> {
        if cancel.is_cancelled() {
            return Err(VkError::Cancelled);
        }
        let profile = self.profile();
        let config = profile.provider(provider.id());
        let cloud = provider.kind() != ProviderKind::Local;
        let global_limit = profile.llm.monthly_budget.filter(|limit| cloud && *limit > 0.0);
        let estimate = self.cost_of(provider, req);
        let tokens = estimate.input_tokens.saturating_add(estimate.output_tokens);
        let cost = estimate.cost_usd;
        let day = today();
        let cloud_providers: Vec<&str> = if global_limit.is_some() {
            profile.providers.iter().filter(|p| p.kind != ProviderKind::Local).map(|p| p.id.as_str()).collect()
        } else {
            Vec::new()
        };
        let (reservation, warning) = self.queue.reserve_budget(
            BudgetEstimate { provider: provider.id(), tokens, cost, cloud },
            &day,
            &day[..7],
            &cloud_providers,
            |used| check_limits(config.and_then(|p| p.budget.as_ref()), global_limit, provider.id(), tokens, cost, used),
        )?;
        if let Some(warning) = warning {
            self.hub.log("warn", format!("budget dépassé (mode soft) : {warning}"));
        }

        let (value, mut usage) = match provider.call_json(req, schema, cancel) {
            Ok(result) => result,
            Err(error) => {
                // A cancelled HTTP call can still complete in the provider's worker.
                // Keep its reservation until expiry rather than immediately spending it again.
                if !matches!(error, VkError::Cancelled | VkError::Paused(_)) {
                    if let Err(cleanup) = self.queue.settle_budget(&reservation, None) {
                        self.hub.log("warn", format!("réservation LLM conservée jusqu'à expiration : {cleanup}"));
                    }
                }
                if req.job_id.is_some() && matches!(error, VkError::ProviderUnreachable { .. }) {
                    self.set_pause(PauseScope::Provider(provider.id().to_owned()), true)?;
                    self.hub.log("warn", self.redactor().scrub(&format!("{error}. Fournisseur mis en pause.")));
                }
                return Err(error);
            }
        };
        if usage.cost_estimate == 0.0 && cloud {
            usage.cost_estimate = self.pricing.cost(&usage.model, usage.input_tokens, usage.output_tokens, usage.cached_tokens);
        }
        self.queue.settle_budget(&reservation, Some(&usage))?;
        self.hub.emit(Event::UsageRecorded { usage: usage.clone() });
        if let Some(job) = &req.job_id {
            let mut all: Vec<Usage> = self.queue.get_json(job, "usage")?.unwrap_or_default();
            all.push(usage.clone());
            self.queue.put_json(job, "usage", &all)?;
        }
        Ok((value, usage))
    }
}

fn check_limits(
    budget: Option<&vk_config::BudgetCfg>,
    global_limit: Option<f64>,
    provider: &str,
    tokens: u64,
    cost: f64,
    used: BudgetUsage,
) -> VkResult<Option<String>> {
    let mut warning = None;
    if let Some(budget) = budget {
        let mut over = Vec::new();
        if let Some(max) = budget.daily_tokens {
            if used.provider_day_tokens.saturating_add(tokens) > max {
                over.push(format!("{provider} : {} + ~{tokens} tokens > budget du jour {max}", used.provider_day_tokens));
            }
        }
        if let Some(max) = budget.monthly_cost {
            if used.provider_month_cost >= max || used.provider_month_cost + cost > max {
                over.push(format!("{provider} : {:.2} $ ≥ budget mensuel {max:.2} $", used.provider_month_cost + cost));
            }
        }
        if !over.is_empty() {
            let message = over.join(" ; ");
            match budget.mode {
                BudgetMode::Hard => return Err(VkError::Budget(message)),
                BudgetMode::Soft => warning = Some(message),
            }
        }
    }
    if let Some(max) = global_limit {
        let total = used.cloud_month_cost + cost;
        if used.cloud_month_cost >= max || total > max {
            return Err(VkError::Budget(format!("budget cloud mensuel atteint : {total:.2} $ ≥ {max:.2} $")));
        }
    }
    Ok(warning)
}
