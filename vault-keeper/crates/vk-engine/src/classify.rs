//! Étape `Classify` (D2) : heuristique déterministe, puis classeur LLM optionnel.
//! Toute erreur du classeur (budget, sortie invalide, réseau) ⇒ on garde l'heuristique ;
//! seule la pause (`Paused` / `Cancelled`) remonte.

use crate::Engine;
use vk_types::classify::{Classification, ClassifyOutput};
use vk_types::*;

/// Un secret documentaire masqué à `Stage::Redact` impose `Sensitivity::Secret`
/// (sinon `STOP_SECRET` ne voit plus que `[secret masqué]`). Les jetons d'API
/// inline (`sk-ant-...`, `ghp_...`) sont déjà neutralisés par `Stage::Redact`.
pub(crate) fn findings_floor(findings: &[vk_ingest::redact::Finding]) -> Sensitivity {
    let has_critical = findings
        .iter()
        .any(|f| matches!(f.kind.as_str(), "private_key" | "iban_be" | "iban" | "registre_national_be" | "assignment" | "credit_card"));
    if has_critical {
        Sensitivity::Secret
    } else {
        Sensitivity::Public
    }
}

/// Destination déterministe complète (coffre cible + sensibilité plancher) avant `Stage::Route`.
pub(crate) fn deterministic_target(
    profile: &vk_config::Profile,
    mirror: Option<&vk_route::RouteDecision>,
    name: &str,
    text: &str,
    vault: &str,
    forced: Option<&str>,
) -> (String, Sensitivity, bool) {
    let decision =
        mirror.cloned().or_else(|| {
            let router = vk_route::Router::new(profile).ok()?;
            Some(router.decide(
                profile,
                &vk_route::RouteInput { file_name: name, text_head: text, vault, forced_folder: forced, llm_allowed: true },
            ))
        });
    match decision {
        Some(vk_route::RouteDecision::Route { vault: v, folder, .. }) => {
            let s = profile.vault(&v).map(|vc| vc.sensitivity.max(vc.sensitivity_of(&folder))).unwrap_or(Sensitivity::Public);
            (v, s, false)
        }
        Some(
            vk_route::RouteDecision::Inbox { vault: v, .. }
            | vk_route::RouteDecision::NeedsLlm { vault: v }
            | vk_route::RouteDecision::ArchiveOnly { vault: v },
        ) => {
            let s = profile.vault(&v).map(|vc| vc.sensitivity).unwrap_or(Sensitivity::Public);
            (v, s, false)
        }
        Some(vk_route::RouteDecision::Skip { .. }) => (vault.to_string(), Sensitivity::Public, true),
        None => (vault.to_string(), Sensitivity::Public, false),
    }
}

/// Sensibilité du dossier (et du coffre cible) qu'une règle de routage choisirait.
pub(crate) fn rule_floor(profile: &vk_config::Profile, name: &str, text: &str, vault: &str, forced: Option<&str>) -> Sensitivity {
    deterministic_target(profile, None, name, text, vault, forced).1
}

impl Engine {
    /// Sensibilité de repli pour le classeur : max(coffre, watcher, dossier imposé, findings, règle/mirror).
    pub(crate) fn classify_stage(&self, job: &Job) -> VkResult<()> {
        let id = &job.id;
        if self.queue.get_json::<Classification>(id, "classification")?.is_some() {
            return Ok(()); // déjà fait (reprise)
        }
        if self.queue.is_paused(&PauseScope::Global)? {
            return Err(VkError::Paused("pause globale".into()));
        }
        if self.source_paused(job)? {
            return Err(VkError::Paused("source en pause".into()));
        }
        let base_profile = self.profile_for(job);
        let (title, text): (String, String) = self.queue.get_json(id, "redacted")?.unwrap_or_default();
        let findings: Vec<vk_ingest::redact::Finding> = self.queue.get_json(id, "findings")?.unwrap_or_default();
        let forced = match &job.source.origin {
            SourceKind::Watcher { id } => base_profile.watcher(id).and_then(|w| w.folder.clone()),
            _ => None,
        };
        let name = format!("{} {}", job.source.name, title);
        let vault = job.vault.clone().unwrap_or_default();
        let mirror = self.mirror_decision(job, &vault);
        let (target_vault, target_floor, skipped) =
            deterministic_target(&base_profile, mirror.as_ref(), &name, &text, &vault, forced.as_deref());
        let target_profile = self.profile().for_vault(&target_vault);
        let floor = self.sensitivity(job, forced.as_deref()).max(target_floor).max(findings_floor(&findings));
        let mut class = vk_route::classify::heuristic(&name, &text, floor);

        // Aucun appel LLM si le fichier est ignoré, ou si la politique initiale / cible interdit le LLM.
        let (init_pol, _) = self.effective_policy(job);
        let target_never_llm = target_profile.vault(&target_vault).map(|v| v.policy == ReviewPolicy::NeverLlm).unwrap_or(false);
        let llm_forbidden = skipped
            || init_pol == ReviewPolicy::NeverLlm
            || target_never_llm
            || base_profile.llm.policy == vk_config::LlmPolicy::Off
            || target_profile.llm.policy == vk_config::LlmPolicy::Off;

        if !llm_forbidden {
            self.thermal_gate()?;
            // Respecte la politique la plus stricte entre coffre initial et coffre cible (ex. LocalOnly).
            let eff_profile = if target_profile.llm.policy == vk_config::LlmPolicy::LocalOnly { &target_profile } else { &base_profile };
            if let Some(pid) = vk_llm::route::select_classifier(eff_profile, class.sensitivity, &self.paused_providers()?) {
                match self.classify_with_llm(job, eff_profile, &pid, &text, class.sensitivity) {
                    Ok(out) => class = class.merge_llm(&out),
                    Err(e @ (VkError::Paused(_) | VkError::Cancelled)) => return Err(e),
                    Err(e) => self.hub.log("warn", format!("classeur LLM ignoré ({pid}) : {e} ; heuristique conservée")),
                }
            }
        }
        self.queue.put_json(id, "classification", &class)?;
        Ok(())
    }

    fn classify_with_llm(
        &self,
        job: &Job,
        profile: &vk_config::Profile,
        pid: &str,
        text: &str,
        sens: Sensitivity,
    ) -> VkResult<ClassifyOutput> {
        let pcfg = profile.provider(pid).cloned().ok_or_else(|| VkError::Config(format!("fournisseur inconnu : {pid}")))?;
        if !pcfg.kind.allows(sens) {
            return Err(VkError::Sensitivity(format!("{pid} refusé pour un contenu {sens:?}")));
        }
        let system = crate::prompts::template(self, "classify")?;
        let req = LlmRequest {
            task: LlmTask::Classify,
            system,
            prompt: text.chars().take(profile.llm.classifier.max_input_chars).collect(),
            max_output_tokens: 200,
            sensitivity: sens,
            job_id: Some(job.id.clone()),
            model: None,
            local: self.local_hints_for(pid),
        };
        let provider = self.provider(pid)?;
        let est = self.cost_of(provider.as_ref(), &req);
        crate::budget::check(self, &pcfg, est.input_tokens + est.output_tokens, est.cost_usd)?;
        let (v, u) = provider.call_json(&req, &ClassifyOutput::json_schema(), &self.cancel_token_for_job(&job.id, pid))?;
        self.record_usage_of(&job.id, std::slice::from_ref(&u))?;
        let out: ClassifyOutput = serde_json::from_value(v).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
        out.validate()?;
        Ok(out)
    }

    /// Enregistre des usages (base + événement) et les ajoute à l'artefact `usage` du job.
    pub(crate) fn record_usage_of(&self, job: &str, us: &[Usage]) -> VkResult<()> {
        let mut all: Vec<Usage> = self.queue.get_json(job, "usage")?.unwrap_or_default();
        let profile = self.profile();
        for u in us {
            let mut u = u.clone();
            if u.cost_estimate == 0.0 && profile.provider(&u.provider).map(|p| p.kind != ProviderKind::Local).unwrap_or(false) {
                u.cost_estimate = self.pricing.cost(&u.model, u.input_tokens, u.output_tokens, u.cached_tokens);
            }
            self.queue.record_usage(&u)?;
            self.hub.emit(Event::UsageRecorded { usage: u.clone() });
            all.push(u);
        }
        self.queue.put_json(job, "usage", &all)
    }
}
