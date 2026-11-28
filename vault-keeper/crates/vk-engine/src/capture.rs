//! Capture de sessions d'agents (port de `kb/hook.py::handle_checkpoint` + `kb/worker.py`).
//!
//! `Engine::capture` lit la fin d'un transcript (curseur `capture:<session>` = lignes
//! consommées), décide s'il y a de quoi extraire, puis met en file un job `capture`.
//! Le LLM **propose** des faits (`CaptureOutput`, validé strictement) ; les chemins
//! sont construits par `vk-plan::capture`. Les plans destinés à un autre coffre
//! (préférences) deviennent des jobs dérivés (`submit_plan`) qui passent par Review → Apply.

use crate::pipeline::{json, Flow, PipelineCfg};
use crate::Engine;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use vk_ingest::capture::{decide, parse_transcript, project_of, render};
use vk_types::*;

/// Taille maximale d'un transcript lu (au-delà : ignoré, jamais de lecture partielle).
pub const MAX_TRANSCRIPT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct CaptureRequest {
    /// `Stop`, `PreCompact` ou `SessionEnd`.
    pub event: String,
    pub transcript_path: PathBuf,
    pub session_id: String,
    pub cwd: String,
    pub force_recap: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CaptureReport {
    pub queued: Option<JobId>,
    pub message: String,
    pub project: String,
    pub session_id: String,
    pub new_user_turns: usize,
    /// Curseur (lignes consommées) après l'appel.
    pub cursor: usize,
}

/// Artefact `capture_ctx` : contexte du job de capture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptureJobCtx {
    pub project: String,
    pub session_id: String,
    pub want_facts: bool,
    pub want_recap: bool,
    pub date: String,
}

/// Identifiant de session sûr pour une clé `meta` (jamais de caractère exotique).
fn safe_session(id: &str, fallback: &str) -> String {
    let pick = if id.trim().is_empty() { fallback } else { id };
    let s: String = pick.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).take(100).collect();
    if s.is_empty() {
        "inconnue".into()
    } else {
        s
    }
}

fn report(msg: impl Into<String>) -> CaptureReport {
    CaptureReport { message: msg.into(), ..Default::default() }
}

fn scrub_output(out: &mut CaptureOutput, r: &vk_ingest::redact::Redactor) {
    for f in &mut out.facts {
        f.title = r.scrub(&f.title);
        f.content = r.scrub(&f.content);
        f.rationale = r.scrub(&f.rationale);
        for s in &mut f.source_refs {
            *s = r.scrub(s);
        }
    }
    if let Some(rc) = &mut out.recap {
        rc.title = r.scrub(&rc.title);
        rc.summary = r.scrub(&rc.summary);
        for s in rc.decisions.iter_mut().chain(rc.next_steps.iter_mut()) {
            *s = r.scrub(s);
        }
    }
}

impl Engine {
    /// Capture d'une session. Sans effet (Ok) si `VK_CHILD` est défini ou capture inactive.
    pub fn capture(&self, req: &CaptureRequest) -> VkResult<CaptureReport> {
        self.capture_guarded(req, std::env::var_os("VK_CHILD").is_some())
    }

    /// Cœur testable : `in_child` remplace la lecture de l'environnement (global au process).
    pub(crate) fn capture_guarded(&self, req: &CaptureRequest, in_child: bool) -> VkResult<CaptureReport> {
        if in_child {
            return Ok(report("VK_CHILD défini : capture ignorée (anti-boucle)"));
        }
        let profile = self.profile();
        let cfg = profile.capture.clone();
        if let Some(why) = cfg.inactive_reason() {
            return Ok(report(why));
        }
        let vault_id = cfg.vault.clone().unwrap_or_default();
        if profile.vault(&vault_id).is_none() {
            return Err(VkError::Config(format!("capture.vault → coffre inconnu {vault_id}")));
        }
        let stem = req.transcript_path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let session = safe_session(&req.session_id, stem);
        let meta = std::fs::metadata(&req.transcript_path)
            .map_err(|e| VkError::Other(format!("transcript {} : {e}", req.transcript_path.display())))?;
        if !meta.is_file() {
            return Err(VkError::Other(format!("{} n'est pas un fichier", req.transcript_path.display())));
        }
        if meta.len() > MAX_TRANSCRIPT_BYTES {
            return Ok(report("transcript trop volumineux (> 32 Mio) : ignoré"));
        }
        let mut bytes = vec![];
        std::fs::File::open(&req.transcript_path)
            .and_then(|f| f.take(MAX_TRANSCRIPT_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| VkError::Other(format!("lecture du transcript : {e}")))?;
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        // Dernière ligne incomplète (écriture en cours) : laissée au prochain passage.
        if !text.ends_with('\n') {
            text.truncate(text.rfind('\n').map(|i| i + 1).unwrap_or(0));
        }
        let total_lines = text.lines().count();
        let key = format!("capture:{session}");
        let mut cursor: usize = self.queue.get_meta(&key)?.and_then(|v| v.parse().ok()).unwrap_or(0);
        if cursor > total_lines {
            cursor = 0; // transcript tronqué / remplacé
        }
        let turns = parse_transcript(&text);
        let total_user = turns.iter().filter(|t| t.role == vk_ingest::capture::Role::User).count();
        let new_turns: Vec<_> = turns.into_iter().filter(|t| t.line >= cursor).collect();
        let d = decide(&req.event, &new_turns, total_user, &cfg, req.force_recap);
        let project = project_of(&req.cwd);
        let mut rep = CaptureReport {
            project: project.clone(),
            session_id: session.clone(),
            new_user_turns: d.new_user_turns,
            cursor,
            ..Default::default()
        };
        if !d.any() {
            rep.message = format!(
                "seuil non atteint ({} tour(s) utilisateur, {} caractères ; min {} tours ou {} caractères)",
                d.new_user_turns, d.new_chars, cfg.min_new_user_turns, cfg.min_new_chars
            );
            return Ok(rep);
        }
        let rendered = render(&new_turns, cfg.max_transcript_chars);
        let (body, _) = self.redactor().redact(&rendered);
        let short: String = session.chars().take(8).collect();
        let source = SourceRef {
            origin: SourceKind::Hook,
            path: None,
            name: format!("capture-{short}-{total_lines}.md"),
            sha256: vk_ingest::sha256_hex(format!("capture:{session}:{cursor}:{total_lines}").as_bytes()),
        };
        let est = estimate_tokens(&body).min(200_000);
        let ctx = CaptureJobCtx { project, session_id: session, want_facts: d.facts, want_recap: d.recap, date: today() };
        let ctx_bytes = serde_json::to_vec(&ctx).map_err(|x| VkError::Other(x.to_string()))?;
        let (job, created) = self.queue.enqueue_with_artifacts(
            JobKind::Text,
            source,
            "capture",
            Some(&vault_id),
            0,
            est,
            Stage::Detect,
            JobState::Queued,
            None,
            &[("raw", body.as_bytes()), ("capture_ctx", &ctx_bytes)],
        )?;
        if created {
            self.hub.emit(Event::JobUpdated { job: job.clone() });
        }
        self.queue.set_meta(&key, &total_lines.to_string())?;
        rep.cursor = total_lines;
        rep.message = if created { format!("capture en file : {}", job.id) } else { format!("capture déjà en file : {}", job.id) };
        rep.queued = Some(job.id);
        Ok(rep)
    }

    /// Politique de revue effective d'un coffre (défaut si inconnu).
    fn vault_policy(&self, vault: &str) -> ReviewPolicy {
        self.profile().vault(vault).map(|v| v.policy).unwrap_or_default()
    }

    /// Reprise après crash de `submit_plan` : un job dérivé resté `Paused` (créé avant que son
    /// plan soit posé) est remis en file s'il a son plan, sinon échoué (sinon il resterait
    /// en pause pour toujours). Renvoie le nombre de jobs remis en file.
    pub(crate) fn recover_derived(&self) -> VkResult<usize> {
        let mut n = 0;
        for j in self.queue.list(Some(JobState::Paused), 1000)? {
            let derive = j.stage == Stage::Review
                && j.last_error.is_none()
                && j.source.origin == SourceKind::Hook
                && j.source.name.starts_with("plan-");
            if !derive {
                continue;
            }
            if self.queue.get_artifact(&j.id, "plan")?.is_some() {
                self.queue.set_state(&j.id, JobState::Queued, None)?;
                n += 1;
            } else {
                self.queue.set_state(&j.id, JobState::Failed, Some("plan dérivé perdu après un arrêt inattendu"))?;
            }
        }
        Ok(n)
    }

    /// Met en file un job dérivé démarrant à `Review` avec ce plan (autre coffre que le job d'origine).
    /// Le job passe ensuite par Review → Apply normalement (politique du coffre, undo par job).
    pub fn submit_plan(&self, plan: WritePlan, origin_job: &str) -> VkResult<(Job, bool)> {
        let origin = self.queue.get(origin_job)?.ok_or_else(|| VkError::Other("job d'origine inconnu".into()))?;
        let sha = vk_ingest::sha256_hex(
            format!("plan:{origin_job}:{}:{}", plan.vault, serde_json::to_string(&plan.ops).unwrap_or_default()).as_bytes(),
        );
        let source = SourceRef { origin: SourceKind::Hook, path: None, name: format!("plan-{}.md", plan.vault), sha256: sha };
        let (job, created) = self.queue.enqueue_at(
            JobKind::Text,
            source,
            &origin.pipeline,
            Some(&plan.vault),
            origin.priority,
            0,
            Stage::Review,
            JobState::Paused, // le temps de poser le plan : jamais exécuté à vide
        )?;
        if !created {
            return Ok((job, false));
        }
        let mut plan = plan;
        plan.job_id = job.id.clone();
        self.queue.put_json(&job.id, "plan", &plan)?;
        // Plan issu d'un LLM : jamais appliqué automatiquement dans un coffre `never_llm`.
        if self.vault_policy(&plan.vault) == ReviewPolicy::NeverLlm {
            self.queue.put_json(&job.id, "force_review", &true)?;
        }
        let job = self.queue.set_state(&job.id, JobState::Queued, None)?.unwrap_or(job);
        self.hub.emit(Event::JobUpdated { job: job.clone() });
        Ok((job, true))
    }

    /// Distill d'un job de capture : même gardes que `stage_distill` (pause, thermique,
    /// sensibilité, budget, usage), sortie `CaptureOutput` validée puis masquée.
    pub(crate) fn stage_distill_capture(&self, job: &mut Job, pipe: &PipelineCfg) -> VkResult<Flow> {
        let id = job.id.clone();
        if self.queue.get_json::<CaptureOutput>(&id, "capture")?.is_some() {
            return Ok(Flow::Next); // reprise
        }
        let ctx: CaptureJobCtx =
            self.queue.get_json(&id, "capture_ctx")?.ok_or_else(|| VkError::Other("contexte de capture manquant".into()))?;
        let profile = self.profile_for(job);
        let vault_id = job.vault.clone().unwrap_or_default();
        let vcfg = profile.vault(&vault_id).ok_or_else(|| VkError::Config("coffre inconnu".into()))?;
        if vcfg.policy == ReviewPolicy::NeverLlm || profile.llm.policy == vk_config::LlmPolicy::Off {
            return Ok(Flow::Stop(JobState::Skipped, Some("LLM désactivé : capture non extraite".into())));
        }
        self.llm_preflight()?;
        if self.source_paused(job)? {
            return Err(VkError::Paused("source en pause".into()));
        }
        let sens = self.sensitivity(job, None);
        let paused = self.paused_providers()?;
        let provider_id = vk_llm::select(&profile, LlmTask::Distill, sens, &paused)?;
        let pcfg = profile.provider(&provider_id).cloned();
        Self::check_sensitivity(pcfg.as_ref(), &provider_id, sens)?;
        let (_, text): (String, String) = self.queue.get_json(&id, "redacted")?.unwrap_or_default();
        let recap_instruction = match (ctx.want_facts, ctx.want_recap) {
            (_, true) => "Fournis aussi `recap` : synthèse de la session (100-250 mots, décisions et prochaines étapes).",
            _ => "Mets `recap` à null (session en cours).",
        };
        let mut system = crate::prompts::render(self, &pipe.prompt, &[], "", &profile.app.language, &[])?
            .replace("{{project}}", if ctx.project.is_empty() { "(sans projet)" } else { &ctx.project })
            .replace("{{date}}", &ctx.date)
            .replace("{{recap_instruction}}", recap_instruction);
        if !ctx.want_facts {
            system.push_str("\n\nCette passe ne demande PAS de faits : `facts` doit être vide.");
        }
        let req = LlmRequest {
            task: LlmTask::Distill,
            system,
            prompt: text.chars().take(pipe.max_input_chars).collect(),
            max_output_tokens: pipe.max_output_tokens,
            sensitivity: sens,
            job_id: Some(id.clone()),
            model: None,
            local: self.local_hints_for(&provider_id),
        };
        let provider = self.provider(&provider_id)?;
        let est = self.cost_of(provider.as_ref(), &req);
        if let Some(pc) = &pcfg {
            crate::budget::check(self, pc, est.input_tokens + est.output_tokens, est.cost_usd)?;
        }
        self.queue.put_artifact(&id, "prompt", format!("[système]\n{}\n\n[document]\n{}", req.system, req.prompt).as_bytes())?;
        self.queue.put_json(&id, "estimate", &est)?;
        let redactor = self.redactor();
        let parse = |v: &serde_json::Value| -> VkResult<CaptureOutput> {
            let mut o: CaptureOutput = serde_json::from_value(v.clone()).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
            o.validate()?;
            scrub_output(&mut o, &redactor);
            o.validate()?;
            Ok(o)
        };
        let mut out = self.call_validated(&id, provider.as_ref(), &req, &CaptureOutput::json_schema(), &parse)?;
        // Le code, pas le LLM, décide de ce qui est demandé.
        if !ctx.want_recap {
            out.recap = None;
        }
        if !ctx.want_facts {
            out.facts.clear();
        }
        self.queue.put_artifact(&id, "capture", &json(&out))?;
        Ok(Flow::Next)
    }

    /// Plan d'un job de capture : un plan par coffre ; celui du coffre du job est son `plan`,
    /// les autres deviennent des jobs dérivés démarrant à `Review`.
    pub(crate) fn stage_plan_capture(&self, job: &mut Job) -> VkResult<Flow> {
        let id = job.id.clone();
        let out: CaptureOutput =
            self.queue.get_json(&id, "capture")?.ok_or_else(|| VkError::Other("sortie de capture manquante".into()))?;
        let ctx: CaptureJobCtx =
            self.queue.get_json(&id, "capture_ctx")?.ok_or_else(|| VkError::Other("contexte de capture manquant".into()))?;
        let profile = self.profile();
        let cfg = &profile.capture;
        let memory = self.open_vault(job.vault.as_deref().unwrap_or_default())?;
        let prefs = match cfg.prefs_vault.as_deref() {
            Some(p) if p != memory.id => Some(self.open_vault(p)?),
            _ => None,
        };
        let usage: Vec<Usage> = self.queue.get_json(&id, "usage")?.unwrap_or_default();
        let (plans, skipped) = vk_plan::capture::plans_from_capture_report(
            &out,
            &vk_plan::capture::CaptureCtx {
                job_id: &id,
                cfg,
                memory: &memory,
                prefs: prefs.as_ref(),
                project: &ctx.project,
                session_id: &ctx.session_id,
                date: &ctx.date,
                usage,
            },
        )?;
        for s in &skipped {
            self.hub.log("warn", format!("capture : note verrouillée ignorée ({s})"));
        }
        let mut own = None;
        let mut derived = vec![];
        for p in plans {
            if p.vault == memory.id {
                own = Some(p);
            } else if self.vault_policy(&p.vault) == ReviewPolicy::NeverLlm {
                // Le LLM ne doit rien écrire dans un coffre `never_llm`, même via un job dérivé.
                self.hub.log("warn", format!("capture : plan pour le coffre « {} » ignoré (politique never_llm)", p.vault));
            } else {
                self.submit_plan(p, &id)?;
                derived.push(());
            }
        }
        match own {
            Some(p) => {
                self.queue.put_json(&id, "plan", &p)?;
                Ok(Flow::Next)
            }
            None if derived.is_empty() => Ok(Flow::Stop(JobState::Skipped, Some("rien à écrire".into()))),
            None => Ok(Flow::Stop(JobState::Applied, Some("plan dérivé vers un autre coffre".into()))),
        }
    }
}
