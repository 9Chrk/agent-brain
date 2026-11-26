//! Étape `Classify` (D2) : heuristique déterministe, puis classeur LLM optionnel.
//! Toute erreur du classeur (budget, sortie invalide, réseau) ⇒ on garde l'heuristique ;
//! seule la pause (`Paused` / `Cancelled`) remonte.

use crate::Engine;
use vk_types::classify::{Classification, ClassifyOutput};
use vk_types::*;

/// Sensibilité du dossier (et du coffre cible) qu'une règle de routage choisirait : appelle
/// le `Router::decide` pur comme l'étape Route (`llm_allowed` sans effet sur les règles).
pub(crate) fn rule_floor(profile: &vk_config::Profile, name: &str, text: &str, vault: &str, forced: Option<&str>) -> Sensitivity {
    let Ok(router) = vk_route::Router::new(profile) else { return Sensitivity::Public };
    let d =
        router.decide(profile, &vk_route::RouteInput { file_name: name, text_head: text, vault, forced_folder: forced, llm_allowed: true });
    match d {
        vk_route::RouteDecision::Route { vault: v, folder, .. } => {
            profile.vault(&v).map(|vc| vc.sensitivity_of(&folder)).unwrap_or(Sensitivity::Public)
        }
        vk_route::RouteDecision::Inbox { vault: v, .. }
        | vk_route::RouteDecision::NeedsLlm { vault: v }
        | vk_route::RouteDecision::ArchiveOnly { vault: v } => profile.vault(&v).map(|vc| vc.sensitivity).unwrap_or(Sensitivity::Public),
        vk_route::RouteDecision::Skip { .. } => Sensitivity::Public,
    }
}

impl Engine {
    /// Sensibilité de repli pour le classeur : max(coffre, watcher, dossier imposé).
    pub(crate) fn classify_stage(&self, job: &Job) -> VkResult<()> {
        let id = &job.id;
        if self.queue.get_json::<Classification>(id, "classification")?.is_some() {
            return Ok(()); // déjà fait (reprise)
        }
        if self.queue.is_paused(&PauseScope::Global)? {
            return Err(VkError::Paused("pause globale".into()));
        }
        self.thermal_gate()?;
        if self.source_paused(job)? {
            return Err(VkError::Paused("source en pause".into()));
        }
        let profile = self.profile_for(job);
        let (title, text): (String, String) = self.queue.get_json(id, "redacted")?.unwrap_or_default();
        let forced = match &job.source.origin {
            SourceKind::Watcher { id } => profile.watcher(id).and_then(|w| w.folder.clone()),
            _ => None,
        };
        let name = format!("{} {}", job.source.name, title);
        // Plancher : max(coffre, watcher, dossier imposé) et sensibilité du dossier / coffre
        // qu'une règle déterministe choisirait (Classify s'exécute avant Route).
        let vault = job.vault.clone().unwrap_or_default();
        let floor = self.sensitivity(job, forced.as_deref()).max(rule_floor(&profile, &name, &text, &vault, forced.as_deref()));
        let mut class = vk_route::classify::heuristic(&name, &text, floor);
        if let Some(pid) = vk_llm::route::select_classifier(&profile, class.sensitivity, &self.paused_providers()?) {
            match self.classify_with_llm(job, &pid, &text, class.sensitivity) {
                Ok(out) => class = class.merge_llm(&out),
                Err(e @ (VkError::Paused(_) | VkError::Cancelled)) => return Err(e),
                Err(e) => self.hub.log("warn", format!("classeur LLM ignoré ({pid}) : {e} ; heuristique conservée")),
            }
        }
        self.queue.put_json(id, "classification", &class)?;
        Ok(())
    }

    fn classify_with_llm(&self, job: &Job, pid: &str, text: &str, sens: Sensitivity) -> VkResult<ClassifyOutput> {
        let profile = self.profile_for(job);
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
        let est = provider.estimate(&req);
        crate::budget::check(self, &pcfg, est.input_tokens + est.output_tokens)?;
        let (v, u) = provider.call_json(&req, &ClassifyOutput::json_schema(), &self.cancel_token_for_job(&job.id, pid))?;
        self.record_usage_of(&job.id, std::slice::from_ref(&u))?;
        let out: ClassifyOutput = serde_json::from_value(v).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
        out.validate()?;
        Ok(out)
    }

    /// Enregistre des usages (base + événement) et les ajoute à l'artefact `usage` du job.
    pub(crate) fn record_usage_of(&self, job: &str, us: &[Usage]) -> VkResult<()> {
        let mut all: Vec<Usage> = self.queue.get_json(job, "usage")?.unwrap_or_default();
        for u in us {
            self.queue.record_usage(u)?;
            self.hub.emit(Event::UsageRecorded { usage: u.clone() });
            all.push(u.clone());
        }
        self.queue.put_json(job, "usage", &all)
    }
}
