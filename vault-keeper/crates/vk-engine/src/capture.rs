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
use vk_ingest::capture::{decide, parse_transcript, project_of, render, render_session_recap};
use vk_types::*;

/// Taille maximale d'un transcript lu (au-delà : ignoré, jamais de lecture partielle).
pub const MAX_TRANSCRIPT_BYTES: u64 = 32 * 1024 * 1024;
/// Budget maximal du contexte complet de session pour un récapitulatif (`VK-56`).
pub const MAX_RECAP_CHARS: usize = 24_000;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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
    #[serde(default)]
    pub cursor_end: usize,
}

/// Curseur structuré en base (`meta` `capture:<session>`) : vérifie l'empreinte du préfixe
/// pour détecter un transcript remplacé même à nombre de lignes égal ou supérieur (`VK-20`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CaptureCursor {
    pub queued_lines: usize,
    #[serde(default)]
    pub prefix_sha256: String,
    #[serde(default)]
    pub applied_lines: usize,
    #[serde(default)]
    pub last_job_id: Option<String>,
}

fn parse_cursor(raw: Option<&str>) -> CaptureCursor {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return CaptureCursor::default();
    };
    if let Ok(c) = serde_json::from_str::<CaptureCursor>(s) {
        return c;
    }
    if let Ok(n) = s.parse::<usize>() {
        return CaptureCursor { queued_lines: n, ..Default::default() };
    }
    CaptureCursor::default()
}

fn prefix_hash(text: &str, line_count: usize) -> String {
    if line_count == 0 {
        return String::new();
    }
    let mut joined = String::new();
    for line in text.lines().take(line_count) {
        joined.push_str(line);
        joined.push('\n');
    }
    vk_ingest::sha256_hex(joined.as_bytes())
}

/// Coupe une chaîne au milieu si elle dépasse `max_chars` pour préserver début et fin.
fn clip_head_tail(s: &str, max_chars: usize) -> String {
    const SEP: &str = "\n\n[… tronqué …]\n\n";
    let len = s.chars().count();
    if len <= max_chars {
        return s.to_string();
    }
    let sep_len = SEP.chars().count();
    if max_chars <= sep_len {
        return s.chars().take(max_chars).collect();
    }
    let budget = max_chars - sep_len;
    let head = budget / 2;
    let tail = budget - head;
    let h: String = s.chars().take(head).collect();
    let t: String = s.chars().skip(len - tail).collect();
    format!("{h}{SEP}{t}")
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
        let prev_cursor = parse_cursor(self.queue.get_meta(&key)?.as_deref());
        let reset = total_lines < prev_cursor.queued_lines
            || (!prev_cursor.prefix_sha256.is_empty() && prefix_hash(&text, prev_cursor.queued_lines) != prev_cursor.prefix_sha256);
        let cursor = if reset { 0 } else { prev_cursor.queued_lines };
        let all_turns = parse_transcript(&text);
        let total_user = all_turns.iter().filter(|t| t.role == vk_ingest::capture::Role::User).count();
        let new_turns: Vec<_> = all_turns.iter().filter(|t| t.line >= cursor).cloned().collect();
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
        let rendered = if d.facts { render(&new_turns, cfg.max_transcript_chars) } else { String::new() };
        let recap_rendered = if d.recap { render_session_recap(&all_turns, MAX_RECAP_CHARS) } else { String::new() };
        if (!d.facts && recap_rendered.trim().is_empty()) || (rendered.trim().is_empty() && recap_rendered.trim().is_empty()) {
            let why = "aucun contenu à récapituler".to_string();
            rep.reason = Some(why.clone());
            rep.message = why;
            return Ok(rep);
        }
        let redactor = self.redactor();
        let (facts_body, _) = redactor.redact(&rendered);
        let (recap_body, _) = redactor.redact(&recap_rendered);
        let raw_body = if !facts_body.trim().is_empty() { &facts_body } else { &recap_body };
        let short: String = session.chars().take(8).collect();
        let content_sha = vk_ingest::sha256_hex(format!("{rendered}\0{recap_rendered}").as_bytes());
        let source = SourceRef {
            origin: SourceKind::Hook,
            path: None,
            name: format!("capture-{short}-{total_lines}.md"),
            sha256: vk_ingest::sha256_hex(
                format!("capture:{session}:{cursor}:{total_lines}:{}:{}:{content_sha}", d.facts, d.recap).as_bytes(),
            ),
        };
        let est = if d.facts && d.recap {
            estimate_tokens(&facts_body).saturating_add(estimate_tokens(&recap_body))
        } else {
            estimate_tokens(raw_body)
        }
        .min(200_000);
        let ctx = CaptureJobCtx {
            project,
            session_id: session,
            want_facts: d.facts,
            want_recap: d.recap,
            date: today(),
            cursor_end: total_lines,
        };
        let ctx_bytes = serde_json::to_vec(&ctx).map_err(|x| VkError::Other(x.to_string()))?;
        let mut artifacts: Vec<(&str, &[u8])> = vec![("raw", raw_body.as_bytes()), ("capture_ctx", &ctx_bytes)];
        if d.recap {
            artifacts.push(("recap_raw", recap_body.as_bytes()));
        }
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
            &artifacts,
        )?;
        if created {
            self.hub.emit(Event::JobUpdated { job: job.clone() });
        }
        let next_cursor = CaptureCursor {
            queued_lines: total_lines,
            prefix_sha256: prefix_hash(&text, total_lines),
            applied_lines: if reset { 0 } else { prev_cursor.applied_lines.min(total_lines) },
            last_job_id: Some(job.id.clone()),
        };
        let cursor_json = serde_json::to_string(&next_cursor).map_err(|x| VkError::Other(x.to_string()))?;
        self.queue.set_meta(&key, &cursor_json)?;
        rep.cursor = total_lines;
        rep.message = if created { format!("capture en file : {}", job.id) } else { format!("capture déjà en file : {}", job.id) };
        rep.queued = Some(job.id);
        Ok(rep)
    }

    /// Met à jour `applied_lines` dans le curseur de session une fois un job de capture appliqué (`VK-20`).
    #[allow(dead_code)] // appelé lors de `Apply` (Wave 3B)
    pub(crate) fn mark_capture_applied(&self, job: &Job) {
        if job.pipeline != "capture" {
            return;
        }
        let Ok(Some(ctx)) = self.queue.get_json::<CaptureJobCtx>(&job.id, "capture_ctx") else {
            return;
        };
        let key = format!("capture:{}", ctx.session_id);
        let Ok(raw) = self.queue.get_meta(&key) else {
            return;
        };
        let mut cur = parse_cursor(raw.as_deref());
        let applied = ctx.cursor_end.max(cur.applied_lines);
        let target = if cur.queued_lines > 0 { applied.min(cur.queued_lines) } else { applied };
        if target != cur.applied_lines || cur.last_job_id.is_none() {
            cur.applied_lines = target;
            if cur.last_job_id.is_none() {
                cur.last_job_id = Some(job.id.clone());
            }
            if let Ok(encoded) = serde_json::to_string(&cur) {
                let _ = self.queue.set_meta(&key, &encoded);
            }
        }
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
        for j in self.queue.list_in_state_and_stage(JobState::Paused, Stage::Review)? {
            let derive = j.last_error.is_none() && j.source.origin == SourceKind::Hook && j.source.name.starts_with("plan-");
            if !derive {
                continue;
            }
            if self.queue.get_artifact(&j.id, "plan")?.is_some() {
                if self.queue.transition_state(&j.id, JobState::Paused, JobState::Queued, None)?.is_some() {
                    n += 1;
                }
            } else {
                self.queue.transition_state(
                    &j.id,
                    JobState::Paused,
                    JobState::Failed,
                    Some("plan dérivé perdu après un arrêt inattendu"),
                )?;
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
        let job = match self.queue.transition_state(&job.id, JobState::Paused, JobState::Queued, None)? {
            Some(j) => {
                self.hub.emit(Event::JobUpdated { job: j.clone() });
                j
            }
            None => self.queue.get(&job.id)?.unwrap_or(job),
        };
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
        let recap_text: Option<String> = if ctx.want_recap {
            if let Some(raw) = self.queue.get_artifact(&id, "recap_redacted")? {
                Some(String::from_utf8_lossy(&raw).into_owned())
            } else if let Some(raw) = self.queue.get_artifact(&id, "recap_raw")? {
                let raw_str = String::from_utf8_lossy(&raw);
                let prof_redactor = vk_ingest::redact::Redactor::new(&profile.redact.extra_patterns, profile.redact.entropy);
                let (cleaned, _) = prof_redactor.redact(&raw_str);
                self.queue.put_artifact(&id, "recap_redacted", cleaned.as_bytes())?;
                Some(cleaned)
            } else {
                None
            }
        } else {
            None
        };
        let prompt = match (ctx.want_facts, ctx.want_recap, recap_text) {
            (false, true, Some(recap)) => {
                let header = "## Contexte complet de la session (récapitulatif uniquement)\n\n";
                let budget = pipe.max_input_chars.saturating_sub(header.chars().count());
                format!("{header}{}", clip_head_tail(&recap, budget))
            }
            (false, true, None) => clip_head_tail(&text, pipe.max_input_chars),
            (true, true, Some(recap)) if !recap.trim().is_empty() && recap.trim() != text.trim() => {
                let h1 = "## Nouveaux tours (extraction de faits)\n\n";
                let h2 = "\n\n## Contexte complet de la session (récapitulatif)\n\n";
                let overhead = h1.chars().count() + h2.chars().count();
                let budget = pipe.max_input_chars.saturating_sub(overhead);
                let facts_len = text.chars().count();
                let recap_len = recap.chars().count();
                if facts_len + recap_len <= budget {
                    format!("{h1}{text}{h2}{recap}")
                } else {
                    let facts_budget = (budget / 2).min(facts_len);
                    let recap_budget = budget.saturating_sub(facts_budget);
                    let facts_part: String =
                        if facts_len > facts_budget { text.chars().skip(facts_len - facts_budget).collect() } else { text };
                    let recap_part = clip_head_tail(&recap, recap_budget);
                    format!("{h1}{facts_part}{h2}{recap_part}")
                }
            }
            _ => text.chars().take(pipe.max_input_chars).collect(),
        };
        let recap_instruction = match (ctx.want_facts, ctx.want_recap) {
            (_, true) => "Fournis aussi `recap` : synthèse de la session (100-250 mots, décisions et prochaines étapes).",
            _ => "Mets `recap` à null (session en cours).",
        };
        let project = if ctx.project.is_empty() { "(sans projet)" } else { &ctx.project };
        let lang = crate::prompts::lang_label(&profile.app.language);
        let mut system = crate::prompts::substitute_once(
            &crate::prompts::template(self, &pipe.prompt)?,
            &[
                ("folders", ""),
                ("inbox", ""),
                ("language", lang),
                ("catalog", "(aucune)"),
                ("project", project),
                ("date", &ctx.date),
                ("recap_instruction", recap_instruction),
            ],
        );
        if !ctx.want_facts {
            system.push_str("\n\nCette passe ne demande PAS de faits : `facts` doit être vide.");
        }
        let req = LlmRequest {
            task: LlmTask::Distill,
            system,
            prompt,
            max_output_tokens: pipe.max_output_tokens,
            sensitivity: sens,
            job_id: Some(id.clone()),
            model: None,
            local: self.local_hints_for(&provider_id),
        };
        let provider = self.provider(&provider_id)?;
        let est = self.cost_of(provider.as_ref(), &req);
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
        let prefs_id = cfg.prefs_vault.as_deref().map(str::trim).filter(|p| !p.is_empty());
        let distinct_prefs = match prefs_id {
            Some(p) if p != memory.id => Some(self.open_vault(p)?),
            _ => None,
        };
        let prefs_ref = match prefs_id {
            Some(p) if p == memory.id => Some(&memory),
            Some(_) => distinct_prefs.as_ref(),
            None => None,
        };
        let usage: Vec<Usage> = self.queue.get_json(&id, "usage")?.unwrap_or_default();
        let (plans, skipped) = vk_plan::capture::plans_from_capture_report(
            &out,
            &vk_plan::capture::CaptureCtx {
                job_id: &id,
                cfg,
                memory: &memory,
                prefs: prefs_ref,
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
