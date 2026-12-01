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
        let budget_cfg = config.and_then(|p| p.budget.as_ref());
        let cloud = provider.kind() != ProviderKind::Local;
        let global_limit = profile.llm.monthly_budget.filter(|limit| cloud && *limit > 0.0);
        // VK-50 : réserver la borne haute (intégralité de `max_output_tokens`).
        let bound = provider.budget_bound(req);
        let model = provider.model_for(req);
        let tokens = bound.input_tokens.saturating_add(bound.output_tokens);
        let cost_opt = self.pricing().cost_opt(&model, bound.input_tokens, bound.output_tokens, 0);
        // VK-49 : un modèle cloud au tarif inconnu ne peut pas garantir un plafond monétaire strict.
        let cost = match cost_opt {
            Some(c) => c,
            None if cloud && (global_limit.is_some() || budget_cfg.and_then(|b| b.monthly_cost).is_some()) => {
                let hard = global_limit.is_some() || budget_cfg.is_some_and(|b| b.monthly_cost.is_some() && b.mode == BudgetMode::Hard);
                if hard {
                    return Err(VkError::Budget(format!(
                        "tarif inconnu pour le modèle cloud {model} : plafond monétaire impossible à garantir (configurez pricing.toml)"
                    )));
                }
                self.hub.log(
                    "warn",
                    format!(
                        "tarif inconnu pour le modèle cloud {model} : plafond monétaire mensuel non vérifiable en mode soft (configurez pricing.toml)"
                    ),
                );
                0.0
            }
            None => 0.0,
        };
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
            |used| check_limits(budget_cfg, global_limit, provider.id(), tokens, cost, used),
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
        if usage.job_id.is_none() {
            usage.job_id = req.job_id.clone();
        }
        if usage.cost_estimate == 0.0 && cloud {
            let settle_model = if usage.model.is_empty() { model.as_str() } else { usage.model.as_str() };
            if let Some(c) = self.pricing().cost_opt(settle_model, usage.input_tokens, usage.output_tokens, usage.cached_tokens) {
                usage.cost_estimate = c;
            }
        }
        // VK-22 : supprime la réservation, insère l'usage (avec `cloud`) et met à jour l'artefact `usage` en une transaction.
        self.queue.settle_budget_with_cloud(&reservation, Some(&usage), cloud)?;
        self.hub.emit(Event::UsageRecorded { usage: usage.clone() });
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

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]

    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use vk_config::{AppPaths, BudgetCfg};
    use vk_types::provider::Caps;
    use vk_types::{now_iso, LlmTask, Sensitivity, SourceKind};

    const TEST_PRICING: &str = r#"
[models."free-cloud"]
input_per_mtok = 0.0
output_per_mtok = 0.0

[models."paid-cloud"]
input_per_mtok = 100.0
output_per_mtok = 1000.0
"#;

    struct DummyCloud {
        id: String,
        model: String,
        actual_in: u64,
        actual_out: u64,
        explicit_cost: f64,
        calls: AtomicUsize,
    }

    impl DummyCloud {
        fn new(id: &str, model: &str) -> Self {
            Self { id: id.into(), model: model.into(), actual_in: 100, actual_out: 50, explicit_cost: 0.0, calls: AtomicUsize::new(0) }
        }
    }

    impl Provider for DummyCloud {
        fn id(&self) -> &str {
            &self.id
        }
        fn kind(&self) -> ProviderKind {
            ProviderKind::Api
        }
        fn caps(&self) -> Caps {
            Caps { json_schema: true, max_context: 100_000, local: false, measured_usage: true }
        }
        fn model_for(&self, _: &LlmRequest) -> String {
            self.model.clone()
        }
        fn call_json(&self, req: &LlmRequest, _: &serde_json::Value, _: &CancelToken) -> VkResult<(serde_json::Value, Usage)> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok((
                serde_json::json!({ "ok": true }),
                Usage {
                    provider: self.id.clone(),
                    model: self.model.clone(),
                    input_tokens: self.actual_in,
                    output_tokens: self.actual_out,
                    cached_tokens: 0,
                    cost_estimate: self.explicit_cost,
                    measured: true,
                    job_id: req.job_id.clone(),
                    at: now_iso(),
                    latency_ms: 1,
                },
            ))
        }
    }

    fn budget_engine() -> (tempfile::TempDir, Arc<Engine>, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let vault = dir.path().join("Vault");
        let inbox = dir.path().join("Inbox");
        std::fs::create_dir_all(vault.join("01-Cours")).unwrap();
        std::fs::create_dir_all(&inbox).unwrap();
        let profile = format!(
            r#"
version = 1
[[vaults]]
id = "main"
path = '{}'
policy = "auto"

[[watchers]]
id = "inbox"
path = '{}'
vault = "main"

[[providers]]
id = "cloud-a"
kind = "api"
flavor = "anthropic"
model_fast = "paid-cloud"

[[providers]]
id = "cloud-b"
kind = "api"
flavor = "openai"
model_fast = "paid-cloud"

[llm]
policy = "cloud_first"
"#,
            vault.display(),
            inbox.display(),
        );
        let paths = AppPaths::under(&dir.path().join("app"));
        paths.ensure().unwrap();
        std::fs::write(paths.profile(), profile).unwrap();
        std::fs::create_dir_all(paths.user_presets()).unwrap();
        std::fs::write(paths.user_presets().join("pricing.toml"), TEST_PRICING).unwrap();
        let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
        let engine = Engine::open(paths, presets, Arc::new(vk_secrets::MemoryStore::default())).unwrap();
        (dir, engine, inbox)
    }

    fn req(max_output_tokens: u32, job_id: Option<String>) -> LlmRequest {
        LlmRequest {
            task: LlmTask::Distill,
            system: "sys".into(),
            prompt: "prompt".into(),
            max_output_tokens,
            sensitivity: Sensitivity::Private,
            job_id,
            model: None,
            local: Default::default(),
        }
    }

    #[test]
    fn vk49_unpriced_cloud_blocked_under_hard_and_global_caps_while_free_and_priced_work() {
        let (_dir, engine, _) = budget_engine();
        let schema = serde_json::json!({});
        let cancel = CancelToken::new();

        // 1. Plafond global actif : modèle inconnu bloqué sans appeler le fournisseur.
        let mut p = engine.profile();
        p.llm.monthly_budget = Some(1.0);
        engine.set_profile(p).unwrap();
        let unknown = DummyCloud::new("cloud-a", "mystery-model");
        let err = engine.call_budgeted(&unknown, &req(500, None), &schema, &cancel).unwrap_err();
        assert!(matches!(err, VkError::Budget(_)), "{err:?}");
        assert!(err.to_string().contains("tarif inconnu"), "{err}");
        assert_eq!(unknown.calls.load(Ordering::SeqCst), 0);

        // 2. Modèle explicitement gratuit (`Some(0.0)`) admis même sous plafond global.
        let free = DummyCloud::new("cloud-a", "free-cloud");
        engine.call_budgeted(&free, &req(500, None), &schema, &cancel).unwrap();
        assert_eq!(free.calls.load(Ordering::SeqCst), 1);

        // 3. Modèle tarifé admis si dans le plafond, bloqué au-delà.
        let paid = DummyCloud::new("cloud-a", "paid-cloud");
        // output_per_mtok = 1000.0 ⇒ 500 tokens = 0.50 $ ≤ 1.00 $ : admis.
        engine.call_budgeted(&paid, &req(500, None), &schema, &cancel).unwrap();
        assert_eq!(paid.calls.load(Ordering::SeqCst), 1);
        // 1500 tokens = 1.50 $ > 1.00 $ : bloqué.
        let err = engine.call_budgeted(&paid, &req(1_500, None), &schema, &cancel).unwrap_err();
        assert!(matches!(err, VkError::Budget(_)), "{err:?}");
        assert_eq!(paid.calls.load(Ordering::SeqCst), 1);

        // 4. Plafond fournisseur Hard (sans plafond global) bloque aussi un modèle inconnu.
        let mut p = engine.profile();
        p.llm.monthly_budget = None;
        p.providers.iter_mut().find(|x| x.id == "cloud-a").unwrap().budget =
            Some(BudgetCfg { daily_tokens: None, monthly_cost: Some(2.0), mode: BudgetMode::Hard });
        engine.set_profile(p).unwrap();
        let err = engine.call_budgeted(&unknown, &req(500, None), &schema, &cancel).unwrap_err();
        assert!(matches!(err, VkError::Budget(_)), "{err:?}");
        assert_eq!(unknown.calls.load(Ordering::SeqCst), 0);

        // 5. Plafond fournisseur Soft (sans plafond global) autorise avec avertissement.
        let mut p = engine.profile();
        p.providers.iter_mut().find(|x| x.id == "cloud-a").unwrap().budget =
            Some(BudgetCfg { daily_tokens: None, monthly_cost: Some(2.0), mode: BudgetMode::Soft });
        engine.set_profile(p).unwrap();
        engine.call_budgeted(&unknown, &req(500, None), &schema, &cancel).unwrap();
        assert_eq!(unknown.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn vk50_full_max_output_tokens_bound_rejects_oversized_and_settles_valid() {
        let (_dir, engine, _) = budget_engine();
        let schema = serde_json::json!({});
        let cancel = CancelToken::new();

        // `paid-cloud` : output_per_mtok = 1000.0 ⇒ 1000 tokens = 1.00 $ (vs 0.50 $ pour max_output/2).
        let mut p = engine.profile();
        p.providers.iter_mut().find(|x| x.id == "cloud-a").unwrap().budget =
            Some(BudgetCfg { daily_tokens: Some(800), monthly_cost: Some(0.75), mode: BudgetMode::Hard });
        engine.set_profile(p).unwrap();

        let paid = DummyCloud::new("cloud-a", "paid-cloud");
        // `estimate()` aurait vu ~500 tokens / 0.50 $ (admis), `budget_bound()` voit ~1000 tokens / 1.00 $ (rejeté).
        let err = engine.call_budgeted(&paid, &req(1_000, None), &schema, &cancel).unwrap_err();
        assert!(matches!(err, VkError::Budget(_)), "{err:?}");
        assert_eq!(paid.calls.load(Ordering::SeqCst), 0);

        // Appel qui tient dans la borne haute (600 tokens / ~0.60 $) : admis, puis réglé à l'usage réel (150 tokens / 0.06 $).
        let (_, u1) = engine.call_budgeted(&paid, &req(600, None), &schema, &cancel).unwrap();
        assert_eq!(paid.calls.load(Ordering::SeqCst), 1);
        // input=100 @ 100/Mtok (0.01) + output=50 @ 1000/Mtok (0.05) = 0.06 $.
        assert!((u1.cost_estimate - 0.06).abs() < 1e-6, "cost={}", u1.cost_estimate);

        // La réservation (600 tokens / 0.60 $) a bien été libérée lors du règlement :
        // il reste ~650 tokens / 0.69 $, donc un second appel de 500 tokens (~0.50 $) passe !
        engine.call_budgeted(&paid, &req(500, None), &schema, &cancel).unwrap();
        assert_eq!(paid.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn vk21_cloud_spend_persists_after_provider_removed_from_profile() {
        let (_dir, engine, _) = budget_engine();
        let schema = serde_json::json!({});
        let cancel = CancelToken::new();

        let mut p = engine.profile();
        p.llm.monthly_budget = Some(1.0);
        engine.set_profile(p).unwrap();

        // `cloud-a` dépense 0.80 $ (explicit_cost = 0.80).
        let mut cloud_a = DummyCloud::new("cloud-a", "paid-cloud");
        cloud_a.explicit_cost = 0.80;
        engine.call_budgeted(&cloud_a, &req(500, None), &schema, &cancel).unwrap();

        // Suppression de `cloud-a` du profil.
        let mut p = engine.profile();
        p.providers.retain(|pr| pr.id != "cloud-a");
        engine.set_profile(p).unwrap();

        // `cloud-b` tente un appel à ~0.30 $ (300 tokens output) : 0.80 + 0.30 = 1.10 $ > 1.00 $ ⇒ bloqué !
        let cloud_b = DummyCloud::new("cloud-b", "paid-cloud");
        let err = engine.call_budgeted(&cloud_b, &req(300, None), &schema, &cancel).unwrap_err();
        assert!(matches!(err, VkError::Budget(_)), "{err:?}");
        assert_eq!(cloud_b.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn vk22_settle_updates_usage_artifact_atomically_and_emits_event() {
        let (_dir, engine, inbox) = budget_engine();
        let file = inbox.join("doc.md");
        std::fs::write(&file, "bonjour").unwrap();
        let (job, _) = engine.submit_file(&file, SourceKind::Drop, None).unwrap();

        let rx = engine.subscribe();
        let paid = DummyCloud::new("cloud-a", "paid-cloud");
        let (_, u) = engine.call_budgeted(&paid, &req(200, Some(job.id.clone())), &serde_json::json!({}), &CancelToken::new()).unwrap();

        let recorded: Vec<Usage> = engine.queue.get_json(&job.id, "usage").unwrap().expect("artefact usage");
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].provider, "cloud-a");
        assert_eq!(recorded[0].input_tokens, 100);
        assert!((recorded[0].cost_estimate - u.cost_estimate).abs() < 1e-9);

        let events: Vec<Event> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(e, Event::UsageRecorded { usage } if usage.job_id.as_deref() == Some(job.id.as_str()))));
    }
}
