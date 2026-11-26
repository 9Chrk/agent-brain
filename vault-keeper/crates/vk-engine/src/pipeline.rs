//! Exécution des étapes d'un job. Chaque étape lit/écrit ses artefacts dans
//! `vk-queue` : elle est idempotente et un job interrompu reprend là où il s'est arrêté.
//!
//! Ajouter une étape : `docs/extending/add-stage.md`.

use crate::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;
use vk_ingest::{Converted, Doc};
use vk_route::{RouteDecision, RouteInput, Router};
use vk_types::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipelineCfg {
    pub name: String,
    pub stages: Vec<Stage>,
    #[serde(default = "d_prompt")]
    pub prompt: String,
    #[serde(default = "d_chars")]
    pub max_input_chars: usize,
    #[serde(default = "d_out")]
    pub max_output_tokens: u32,
    /// Plugins WASM exécutés juste après `redact`.
    #[serde(default)]
    pub plugins: Vec<String>,
}

fn d_prompt() -> String {
    "distill".into()
}
fn d_chars() -> usize {
    24_000
}
fn d_out() -> u32 {
    4_000
}

/// Charge `pipelines/<name>.toml` (presets utilisateur d'abord).
pub fn load(user: &Path, bundled: &Path, name: &str) -> VkResult<PipelineCfg> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(VkError::Config(format!("nom de pipeline invalide : {name}")));
    }
    for dir in [user, bundled] {
        let p = dir.join("pipelines").join(format!("{name}.toml"));
        if let Ok(t) = std::fs::read_to_string(&p) {
            let cfg: PipelineCfg = toml::from_str(&t).map_err(|e| VkError::Config(format!("{} : {e}", p.display())))?;
            for must in [Stage::Detect, Stage::Convert, Stage::Archive, Stage::Redact, Stage::Plan, Stage::Review, Stage::Apply] {
                if !cfg.stages.contains(&must) {
                    return Err(VkError::Config(format!("pipeline {name} : l'étape {must} est obligatoire (sécurité / traçabilité)")));
                }
            }
            return Ok(cfg);
        }
    }
    Err(VkError::Config(format!("pipeline introuvable : {name}")))
}

enum Flow {
    Next,
    /// S'arrête dans cet état (non terminal ou terminal).
    Stop(JobState, Option<String>),
}

fn json<T: Serialize>(v: &T) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_default()
}

impl Engine {
    /// Fait avancer un job aussi loin que possible.
    pub(crate) fn process(&self, job: Job) {
        let id = job.id.clone();
        self.active.lock().unwrap_or_else(|x| x.into_inner()).insert(id.clone(), crate::ActiveJob::default());
        self.process_inner(job);
        let ended = self.active.lock().unwrap_or_else(|x| x.into_inner()).remove(&id);
        // Purgé pendant l'exécution : balayage final d'un éventuel artefact écrit entre-temps.
        if ended.map(|a| a.purged).unwrap_or(false) {
            let _ = self.queue.delete_artifacts(&id);
        }
    }

    fn process_inner(&self, mut job: Job) {
        job.state = JobState::Running;
        job = match self.queue.update_unless_cancelled(&job) {
            Ok(Some(j)) => j,
            // Annulé / purgé avant de démarrer : rien à faire.
            Ok(None) => return,
            Err(e) => {
                self.hub.log("error", e.to_string());
                return;
            }
        };
        self.emit_job(&job);
        let pipe = match self.pipeline(&job.pipeline) {
            Ok(p) => p,
            Err(e) => return self.finish(&mut job, JobState::Failed, Some(e.to_string())),
        };
        loop {
            if !pipe.stages.contains(&job.stage) && !matches!(job.stage, Stage::Review | Stage::Apply) {
                if !self.advance(&mut job) {
                    return;
                }
                continue;
            }
            let res = self.run_stage(&mut job, &pipe);
            match res {
                Ok(Flow::Next) => {
                    if !self.advance(&mut job) {
                        return;
                    }
                }
                Ok(Flow::Stop(st, msg)) => return self.finish(&mut job, st, msg),
                Err(VkError::Cancelled) => return self.finish(&mut job, JobState::Paused, Some("appel interrompu par la pause".into())),
                Err(VkError::Paused(m)) => return self.finish(&mut job, JobState::Paused, Some(m)),
                Err(VkError::Budget(m)) => return self.finish(&mut job, JobState::WaitingBudget, Some(m)),
                Err(
                    e @ (VkError::Jail(_)
                    | VkError::FolderNotAllowed(_)
                    | VkError::Locked(_)
                    | VkError::Sensitivity(_)
                    | VkError::Egress(_)),
                ) => {
                    // Refus de sécurité : jamais retenté automatiquement.
                    return self.finish(&mut job, JobState::Failed, Some(e.to_string()));
                }
                Err(e) => {
                    job.attempts += 1;
                    let st = if job.attempts < 3 && !matches!(e, VkError::Config(_)) { JobState::Queued } else { JobState::Failed };
                    return self.finish(&mut job, st, Some(e.to_string()));
                }
            }
        }
    }

    /// Passe à l'étape suivante ; `false` si le job est terminé.
    fn advance(&self, job: &mut Job) -> bool {
        match job.stage.next() {
            Some(s) => {
                job.stage = s;
                match self.queue.update_unless_cancelled(job) {
                    Ok(Some(j)) => {
                        *job = j;
                        self.emit_job(job);
                        true
                    }
                    // Annulé / purgé : on s'arrête là.
                    Ok(None) => false,
                    Err(_) => true,
                }
            }
            None => {
                self.finish(job, JobState::Applied, None);
                false
            }
        }
    }

    fn finish(&self, job: &mut Job, st: JobState, msg: Option<String>) {
        job.state = st;
        job.last_error = msg.map(|m| self.redactor().scrub(&m));
        // Un job annulé / purgé en cours de route garde son état.
        match self.queue.update_unless_cancelled(job) {
            Ok(Some(j)) => {
                *job = j;
                self.emit_job(job);
            }
            Ok(None) => {}
            Err(e) => self.hub.log("error", e.to_string()),
        }
    }

    fn doc(&self, job: &Job) -> VkResult<Doc> {
        self.queue.get_json(&job.id, "doc")?.ok_or_else(|| VkError::Other("document converti manquant".into()))
    }

    fn effective_policy(&self, job: &Job) -> (ReviewPolicy, f32) {
        let p = self.profile();
        let v = job.vault.as_deref().and_then(|v| p.vault(v));
        let w = match &job.source.origin {
            SourceKind::Watcher { id } => p.watcher(id),
            _ => None,
        };
        let pol = w.and_then(|w| w.policy).or(v.map(|v| v.policy)).unwrap_or_default();
        (pol, v.map(|v| v.auto_threshold).unwrap_or(0.8))
    }

    /// Sensibilité du job : max(coffre, watcher, dossier imposé).
    fn sensitivity(&self, job: &Job, folder: Option<&str>) -> Sensitivity {
        let p = self.profile();
        let mut s = Sensitivity::Public;
        if let Some(v) = job.vault.as_deref().and_then(|v| p.vault(v)) {
            s = s.max(v.sensitivity);
            if let Some(f) = folder {
                s = s.max(v.sensitivity_of(f));
            }
        }
        if let SourceKind::Watcher { id } = &job.source.origin {
            if let Some(ws) = p.watcher(id).and_then(|w| w.sensitivity) {
                s = s.max(ws);
            }
        }
        s
    }

    fn source_paused(&self, job: &Job) -> VkResult<bool> {
        let scopes = self.queue.paused_scopes()?;
        let by_watcher = matches!(&job.source.origin, SourceKind::Watcher { id } if scopes.contains(&PauseScope::Source(id.clone())));
        let by_vault = job.vault.as_ref().map(|v| scopes.contains(&PauseScope::Source(format!("vault:{v}")))).unwrap_or(false);
        Ok(by_watcher || by_vault)
    }

    fn run_stage(&self, job: &mut Job, pipe: &PipelineCfg) -> VkResult<Flow> {
        let id = job.id.clone();
        match job.stage {
            Stage::Detect => {
                let raw = self.queue.get_artifact(&id, "raw")?.ok_or_else(|| VkError::Other("contenu brut manquant".into()))?;
                let kind = vk_ingest::detect(&job.source.name, &raw);
                self.queue.put_json(&id, "kind", &kind)?;
                // Règles « skip » sur le nom : avant toute conversion (rien d'inutile n'est traité).
                let profile = self.profile();
                for r in profile.routing.rules.iter().filter(|r| r.action == "skip" && r.on == "name") {
                    if regex::RegexBuilder::new(&r.pattern)
                        .case_insensitive(true)
                        .build()
                        .map(|re| re.is_match(&job.source.name))
                        .unwrap_or(false)
                    {
                        return Ok(Flow::Stop(JobState::Skipped, Some(format!("règle {}", r.pattern))));
                    }
                }
                Ok(Flow::Next)
            }
            Stage::Convert => {
                let raw = self.queue.get_artifact(&id, "raw")?.ok_or_else(|| VkError::Other("contenu brut manquant".into()))?;
                let (_, conv) = match self.registry().convert(&job.source.name, &raw) {
                    Ok(x) => x,
                    Err(VkError::Egress(m)) => return Ok(Flow::Stop(JobState::Skipped, Some(m))),
                    Err(e) => return Err(e),
                };
                let mut docs = match conv {
                    Converted::Docs(d) => d,
                    Converted::NeedsTool(tool) => {
                        let path = job
                            .source
                            .path
                            .clone()
                            .filter(|p| Path::new(p).is_file())
                            .ok_or_else(|| VkError::Other(format!("outil {tool} : fichier source introuvable")))?;
                        let text = match vk_agents::tools::run(
                            &tool,
                            Path::new(&path),
                            &self.profile().app.language,
                            &self.cancel_token_for_job(&id, "local-tools"),
                        ) {
                            Ok(t) => t,
                            // Outil optionnel absent : job ignoré proprement (pas de réessai en boucle).
                            Err(e) if vk_agents::which(if tool == "ocr" { "tesseract" } else { "whisper-cli" }).is_none() => {
                                return Ok(Flow::Stop(JobState::Skipped, Some(e.to_string())))
                            }
                            Err(e) => return Err(e),
                        };
                        vec![Doc { title: vk_ingest::title_from_name(&job.source.name), text, meta: vec![("outil".into(), tool)] }]
                    }
                };
                if docs.is_empty() || docs.iter().all(|d| d.text.trim().is_empty()) {
                    return Ok(Flow::Stop(JobState::Skipped, Some("document vide".into())));
                }
                // Un export de conversations produit plusieurs documents : un job par conversation.
                if docs.len() > 1 {
                    for d in docs.drain(1..) {
                        let body = format!("# {}\n\n{}", d.title, d.text);
                        let name = format!("{}.md", vk_vault::render::slugify(&d.title, 80));
                        let _ = self.submit_bytes(&name, None, body.into_bytes(), job.source.origin.clone(), job.vault.as_deref());
                    }
                }
                let d = docs.remove(0);
                job.est_tokens =
                    estimate_tokens(&d.text.chars().take(pipe.max_input_chars).collect::<String>()) + pipe.max_output_tokens as u64 / 2;
                self.queue.put_json(&id, "doc", &d)?;
                Ok(Flow::Next)
            }
            Stage::Archive => {
                let vault = self.open_vault(job.vault.as_deref().unwrap_or_default())?;
                let raw = self.queue.get_artifact(&id, "raw")?.unwrap_or_default();
                let (y, m) = year_month();
                // Pas d'écriture si le job est annulé / purgé (verrou partagé avec `purge`).
                let _gate = self.write_gate(&id)?;
                let rel = vault.archive_raw(&raw, &job.source.name, (&y, &m))?;
                self.queue.put_json(&id, "archive", &rel)?;
                Ok(Flow::Next)
            }
            Stage::Redact => {
                let d = self.doc(job)?;
                let (mut text, findings) = self.redactor().redact(&d.text);
                for name in &pipe.plugins {
                    let plugin = self.load_plugin(name)?;
                    text = plugin.process(&text)?;
                    // Un plugin ne peut pas réintroduire un secret.
                    text = self.redactor().scrub(&text);
                }
                let title = self.redactor().scrub(&d.title);
                self.queue.put_json(&id, "redacted", &(title, text))?;
                self.queue.put_json(&id, "findings", &findings)?;
                if !findings.is_empty() {
                    self.hub.log("info", format!("{} : {} secret(s) masqué(s) avant tout envoi", job.source.name, findings.len()));
                }
                Ok(Flow::Next)
            }
            Stage::Route => {
                // En pause globale, l'ingestion s'arrête après Redact (étapes gratuites).
                if self.queue.is_paused(&PauseScope::Global)? {
                    return Err(VkError::Paused("pause globale".into()));
                }
                if self.source_paused(job)? {
                    return Err(VkError::Paused("source en pause".into()));
                }
                let profile = self.profile();
                let (title, text): (String, String) = self.queue.get_json(&id, "redacted")?.unwrap_or_default();
                let vault = job.vault.clone().unwrap_or_default();
                let forced = match &job.source.origin {
                    SourceKind::Watcher { id } => profile.watcher(id).and_then(|w| w.folder.clone()),
                    _ => None,
                };
                let (pol, _) = self.effective_policy(job);
                let has_distill = pipe.stages.contains(&Stage::Distill);
                let sens = self.sensitivity(job, forced.as_deref());
                let llm_allowed = has_distill
                    && pol != ReviewPolicy::NeverLlm
                    && profile.llm.policy != vk_config::LlmPolicy::Off
                    && vk_llm::select(&profile, LlmTask::Distill, sens, &Default::default()).is_ok();
                let router = Router::new(&profile)?;
                let name = format!("{} {}", job.source.name, title);
                let d = router.decide(
                    &profile,
                    &RouteInput { file_name: &name, text_head: &text, vault: &vault, forced_folder: forced.as_deref(), llm_allowed },
                );
                // Une règle peut envoyer vers un autre coffre.
                if let RouteDecision::Route { vault: v, .. }
                | RouteDecision::Inbox { vault: v, .. }
                | RouteDecision::ArchiveOnly { vault: v } = &d
                {
                    if Some(v) != job.vault.as_ref() {
                        job.vault = Some(v.clone());
                    }
                }
                self.queue.put_json(&id, "route", &d)?;
                self.queue.put_json(&id, "llm_allowed", &llm_allowed)?;
                match d {
                    RouteDecision::Skip { reason } => Ok(Flow::Stop(JobState::Skipped, Some(reason))),
                    RouteDecision::ArchiveOnly { .. } => Ok(Flow::Stop(JobState::Applied, Some("archivé sans note (règle)".into()))),
                    _ => Ok(Flow::Next),
                }
            }
            Stage::Distill => self.stage_distill(job, pipe),
            Stage::Plan => {
                let d: RouteDecision =
                    self.queue.get_json(&id, "route")?.ok_or_else(|| VkError::Other("décision de routage manquante".into()))?;
                let archive: String = self.queue.get_json(&id, "archive")?.unwrap_or_default();
                let vault = self.open_vault(job.vault.as_deref().unwrap_or_default())?;
                let plan = if let Some(out) = self.queue.get_json::<DistillOutput>(&id, "distill")? {
                    let usage: Vec<Usage> = self.queue.get_json(&id, "usage")?.unwrap_or_default();
                    vk_plan::from_distill(&id, &vault, &out, &archive, usage)?
                } else {
                    let (title, text): (String, String) = self.queue.get_json(&id, "redacted")?.unwrap_or_default();
                    let (folder, note_type, conf, why) = match &d {
                        RouteDecision::Route { folder, note_type, rule, .. } => {
                            (folder.clone(), note_type.clone().unwrap_or_else(|| "note".into()), 1.0, format!("règle {rule}"))
                        }
                        RouteDecision::Inbox { reason, .. } => (vault.inbox_dir.clone(), "note".into(), 0.5, reason.clone()),
                        _ => (vault.inbox_dir.clone(), "note".into(), 0.3, "LLM indisponible".into()),
                    };
                    let title = if title.trim().is_empty() { vk_ingest::title_from_name(&job.source.name) } else { title };
                    vk_plan::build(vk_plan::PlanInput {
                        job_id: &id,
                        vault: &vault,
                        folder: &folder,
                        title: &title,
                        note_type: &note_type,
                        tags: &[],
                        summary: "",
                        body: &text,
                        source: &archive,
                        links: &[],
                        confidence: conf,
                        rationale: &why,
                        usage: vec![],
                    })?
                };
                self.queue.put_json(&id, "plan", &plan)?;
                Ok(Flow::Next)
            }
            Stage::Review => {
                if self.queue.get_json::<bool>(&id, "approved")?.unwrap_or(false) {
                    return Ok(Flow::Next);
                }
                let plan: WritePlan = self.queue.get_json(&id, "plan")?.ok_or_else(|| VkError::Other("plan manquant".into()))?;
                let (pol, threshold) = self.effective_policy(job);
                let auto = match pol {
                    ReviewPolicy::NeverLlm => true,
                    ReviewPolicy::Auto => plan.confidence >= threshold,
                    ReviewPolicy::Review => false,
                };
                if auto {
                    Ok(Flow::Next)
                } else {
                    Ok(Flow::Stop(JobState::NeedsReview, None))
                }
            }
            Stage::Apply => {
                let _gate = self.write_gate(&id)?;
                let mut plan: WritePlan = self.queue.get_json(&id, "plan")?.ok_or_else(|| VkError::Other("plan manquant".into()))?;
                let vault = self.open_vault(&plan.vault)?;
                if self.profile().vault(&plan.vault).map(|v| v.git_snapshot).unwrap_or(false) {
                    if let Err(e) = vk_agents::git::snapshot(vault.root(), &format!("vault-keeper : avant le job {id}")) {
                        self.hub.log("warn", format!("snapshot git impossible : {e}"));
                    }
                }
                let report = match vault.apply(&plan, &today()) {
                    Ok(r) => r,
                    Err(VkError::Conflict(path)) => {
                        // Modifié entre-temps (Obsidian, synchro) : on replanifie et on redemande une revue.
                        vk_plan::rebase(&mut plan, &vault)?;
                        self.queue.put_json(&id, "plan", &plan)?;
                        self.queue.put_json(&id, "approved", &false)?;
                        return Ok(Flow::Stop(
                            JobState::NeedsReview,
                            Some(format!("{path} a changé depuis la planification : vérifiez l'aperçu")),
                        ));
                    }
                    Err(e) => return Err(e),
                };
                self.queue.record_undo(&id, &plan.vault, &report.undo)?;
                self.queue.put_json(&id, "applied", &report.written)?;
                Ok(Flow::Next)
            }
            Stage::Garden => {
                let _gate = self.write_gate(&id)?;
                let written: Vec<String> = self.queue.get_json(&id, "applied")?.unwrap_or_default();
                if let (Some(v), false) = (job.vault.as_deref(), written.is_empty()) {
                    let only: Vec<String> = written.iter().map(|w| w.trim_end_matches(".md").to_string()).collect();
                    let r = self.open_vault(v).and_then(|vault| {
                        if let Some(plan) = vk_garden::autolink_plan(&vault, Some(&only), 5)? {
                            let rep = vault.apply(&plan, &today())?;
                            self.queue.record_undo(&id, v, &rep.undo)?;
                        }
                        Ok(())
                    });
                    if let Err(e) = r {
                        self.hub.log("warn", format!("jardinage : {e}"));
                    }
                }
                Ok(Flow::Next)
            }
        }
    }

    fn stage_distill(&self, job: &mut Job, pipe: &PipelineCfg) -> VkResult<Flow> {
        let id = job.id.clone();
        if self.queue.get_json::<DistillOutput>(&id, "distill")?.is_some() {
            return Ok(Flow::Next); // déjà fait (reprise)
        }
        let d: RouteDecision = self.queue.get_json(&id, "route")?.ok_or_else(|| VkError::Other("routage manquant".into()))?;
        let llm_allowed: bool = self.queue.get_json(&id, "llm_allowed")?.unwrap_or(false);
        let fixed_folder = match &d {
            RouteDecision::Route { folder, .. } => Some(folder.clone()),
            RouteDecision::NeedsLlm { .. } => None,
            _ => return Ok(Flow::Next), // inbox / règle sans LLM
        };
        if !llm_allowed || pipe.max_output_tokens == 0 {
            return Ok(Flow::Next);
        }
        if self.queue.is_paused(&PauseScope::Global)? {
            return Err(VkError::Paused("pause globale".into()));
        }
        let profile = self.profile();
        let vault_id = job.vault.clone().unwrap_or_default();
        let vcfg = profile.vault(&vault_id).ok_or_else(|| VkError::Config("coffre inconnu".into()))?.clone();
        let sens = self.sensitivity(job, fixed_folder.as_deref());
        let provider_id = vk_llm::select(&profile, LlmTask::Distill, sens, &self.paused_providers()?)?;
        let pcfg = profile.provider(&provider_id).cloned();
        let local = pcfg.as_ref().map(|p| p.kind == ProviderKind::Local).unwrap_or(false);
        // Dossiers proposables : le dossier imposé, sinon les dossiers autorisés —
        // en excluant les dossiers « secret » si le fournisseur n'est pas local
        // (un contenu secret n'y est envoyé que par une règle déterministe).
        let folders: Vec<String> = match &fixed_folder {
            Some(f) => vec![f.clone()],
            None => vcfg.allowed_folders().into_iter().filter(|f| local || vcfg.sensitivity_of(f) != Sensitivity::Secret).collect(),
        };
        let (_, text): (String, String) = self.queue.get_json(&id, "redacted")?.unwrap_or_default();
        let vault = self.open_vault(&vault_id)?;
        let catalog: Vec<String> =
            vault.iter_notes().into_iter().filter(|n| local || vcfg.sensitivity_of(n) != Sensitivity::Secret).take(300).collect();
        let system = crate::prompts::render(self, &pipe.prompt, &folders, &vcfg.inbox_dir, &profile.app.language, &catalog)?;
        let body: String = text.chars().take(pipe.max_input_chars).collect();
        let req = LlmRequest {
            task: LlmTask::Distill,
            system,
            prompt: body,
            max_output_tokens: pipe.max_output_tokens,
            sensitivity: sens,
            job_id: Some(id.clone()),
            model: None,
        };
        let provider = self.provider(&provider_id)?;
        let est = provider.estimate(&req);
        if let Some(pc) = &pcfg {
            crate::budget::check(self, pc, est.input_tokens + est.output_tokens)?;
        }
        self.queue.put_artifact(&id, "prompt", format!("[système]\n{}\n\n[document]\n{}", req.system, req.prompt).as_bytes())?;
        let schema = DistillOutput::json_schema(&folders);
        // Type de note de repli : celui du dossier choisi (profil), sinon celui de la
        // règle de routage (dossier imposé), sinon « note » (cf. étape Plan).
        let route_type = match &d {
            RouteDecision::Route { note_type, .. } => note_type.clone(),
            _ => None,
        };
        let default_type_for = |folder: &str| -> String {
            vcfg.folders.get(folder).and_then(|f| f.default_type.clone()).or_else(|| route_type.clone()).unwrap_or_else(|| "note".into())
        };
        let mut usages = vec![];
        let mut last_err = None;
        for attempt in 0..2 {
            let mut r = req.clone();
            if attempt == 1 {
                r.system.push_str(
                    "\n\nATTENTION : ta réponse précédente était invalide. Respecte strictement le schéma et la liste de dossiers.",
                );
            }
            let (v, u) = provider.call_json(&r, &schema, &self.cancel_token_for_job(&id, &provider_id))?;
            self.queue.record_usage(&u)?;
            self.hub.emit(Event::UsageRecorded { usage: u.clone() });
            usages.push(u);
            match serde_json::from_value::<DistillOutput>(v).map_err(|e| VkError::InvalidOutput(e.to_string())).and_then(|mut o| {
                // Normalise tags / type AVANT la validation stricte (barrière de sécurité).
                o.normalize(&default_type_for(&o.folder));
                o.validate(&folders).map(|_| o)
            }) {
                Ok(mut out) => {
                    out.body = self.redactor().scrub(&out.body);
                    out.title = self.redactor().scrub(&out.title);
                    self.queue.put_json(&id, "usage", &usages)?;
                    self.queue.put_artifact(&id, "distill", &json(&out))?;
                    return Ok(Flow::Next);
                }
                Err(e) => last_err = Some(e),
            }
        }
        self.queue.put_json(&id, "usage", &usages)?;
        Err(last_err.unwrap_or_else(|| VkError::InvalidOutput("sortie invalide".into())))
    }

    fn load_plugin(&self, name: &str) -> VkResult<vk_plugins::Plugin> {
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(VkError::Config(format!("nom de plugin invalide : {name}")));
        }
        let dirs = [self.paths.config_dir.join("plugins"), self.presets_dir.join("../plugins")];
        for d in dirs {
            let p = d.join(name);
            if p.join("plugin.toml").is_file() {
                return vk_plugins::Plugin::load_dir(&p);
            }
        }
        Err(VkError::Config(format!("plugin introuvable : {name}")))
    }
}
