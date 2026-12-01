//! Actions D4 côté moteur : choix de l'action, distillation par action (fournisseur
//! et modèle issus du routage), estimation de coût avant envoi, relecture / vote
//! multi-modèles, et `explain_route` (aucun appel LLM). Le LLM propose, le code écrit.

use crate::pipeline::{json, Flow, PipelineCfg};
use crate::Engine;
use serde::{Deserialize, Serialize};
use vk_llm::route::{Reviewer, RoutePlan};
use vk_route::RouteDecision;
use vk_types::actions::{ActionCtx, ActionKind, ActionOutput};
use vk_types::classify::Classification;
use vk_types::provider::Provider;
use vk_types::*;

fn default_true() -> bool {
    true
}

/// Artefact `estimate` : coût estimé avant l'appel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostEstimate {
    pub provider: String,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
    #[serde(default = "default_true")]
    pub price_known: bool,
}

/// Résultat détaillé du découpage d'un texte long en tranches Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkedText {
    pub chunks: Vec<String>,
    pub covered_chars: usize,
    pub total_chars: usize,
    pub truncated: bool,
}

/// Artefact `synthesis_partial` : enregistré quand la synthèse Map-Reduce d'un
/// document long n'a pas couvert 100 % du texte (troncature ou arrêt sur erreur).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthesisPartial {
    pub parts_done: usize,
    pub parts_total: usize,
    pub covered_chars: usize,
    pub total_chars: usize,
    pub coverage_pct: u8,
    pub truncated: bool,
    pub stop_reason: Option<String>,
}

/// Artefact `review` : issue de la relecture / du vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewRecord {
    /// `review` ou `vote`.
    pub mode: String,
    pub reviewer: String,
    pub agreed: bool,
    /// `draft` ou `reviewer`.
    pub kept: String,
}

/// Résultat de `Engine::explain_route` (aucun appel LLM, aucun réseau).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RouteExplanation {
    pub classification: Classification,
    pub route: Option<String>,
    pub provider: String,
    pub model: Option<String>,
    pub action: ActionKind,
    pub reviewer: Option<String>,
    pub notes: Vec<String>,
    pub est_input_tokens: u64,
    pub est_output_tokens: u64,
    pub est_cost_usd: f64,
}

fn scrub_output(o: &mut ActionOutput, r: &vk_ingest::redact::Redactor) {
    match o {
        ActionOutput::Create(d) => {
            d.body = r.scrub(&d.body);
            d.title = r.scrub(&d.title);
        }
        ActionOutput::Enrich(e) => {
            e.body = r.scrub(&e.body);
            e.heading = r.scrub(&e.heading);
        }
        ActionOutput::Split(s) => {
            s.moc_title = r.scrub(&s.moc_title);
            for n in &mut s.notes {
                n.title = r.scrub(&n.title);
                n.body = r.scrub(&n.body);
            }
        }
        ActionOutput::Merge(m) => {
            m.title = r.scrub(&m.title);
            m.body = r.scrub(&m.body);
        }
        ActionOutput::TagLink(t) => t.title = r.scrub(&t.title),
        ActionOutput::Journal(j) => j.summary = r.scrub(&j.summary),
        ActionOutput::Tasks(t) => t.tasks.iter_mut().for_each(|x| x.text = r.scrub(&x.text)),
    }
}

impl Engine {
    /// Notes proposables au LLM : exclut les dossiers `secret` si le fournisseur n'est pas local,
    /// et tout dossier moins sensible que le document (`min_sens`) : enrichir / fusionner une
    /// note publique avec un contenu privé reviendrait à écrire hors de la sensibilité imposée.
    fn catalog_for(&self, vault_id: &str, local: bool, min_sens: Sensitivity) -> VkResult<Vec<String>> {
        self.catalog_for_doc(vault_id, local, min_sens, "")
    }

    /// Catalogue priorisé par pertinence FTS5 sur le document entrant, complété par les notes
    /// du coffre (plafonné à 220 chemins), toujours filtré par la barrière de sensibilité.
    fn catalog_for_doc(&self, vault_id: &str, local: bool, min_sens: Sensitivity, hint_text: &str) -> VkResult<Vec<String>> {
        let profile = self.profile();
        let vcfg = profile.vault(vault_id).ok_or_else(|| VkError::Config("coffre inconnu".into()))?.clone();
        let vault = self.open_vault(vault_id)?;
        let allowed = |n: &str| {
            let s = vcfg.sensitivity_of(n);
            (local || s != Sensitivity::Secret) && s >= min_sens
        };

        let mut ranked: Vec<String> = vec![];
        if !hint_text.trim().is_empty() {
            // Extrait jusqu'à 8 mots-clés significatifs pour pré-filtrer par pertinence FTS5.
            let keywords: Vec<String> = hint_text
                .chars()
                .take(1_200)
                .collect::<String>()
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .filter(|w| w.chars().count() >= 4)
                .take(8)
                .map(String::from)
                .collect();
            if !keywords.is_empty() {
                let query = keywords.join(" OR ");
                if let Ok(hits) = self.search(&query, Some(vault_id), 60) {
                    for h in hits {
                        if allowed(&h.path) && !ranked.contains(&h.path) {
                            ranked.push(h.path);
                        }
                    }
                }
            }
        }
        for n in vault.iter_notes() {
            if ranked.len() >= 220 {
                break;
            }
            if allowed(&n) && !ranked.contains(&n) {
                ranked.push(n);
            }
        }
        Ok(ranked)
    }

    /// Lit des extraits bornés des meilleures notes candidates pour les actions `enrich` et `merge`
    /// afin que le modèle voie réellement le contenu existant avant de proposer un ajout/fusion.
    fn existing_notes_context(&self, vault_id: &str, candidates: &[String], redactor: &vk_ingest::redact::Redactor) -> String {
        let Ok(vault) = self.open_vault(vault_id) else {
            return String::new();
        };
        let mut out = String::new();
        let mut total = 0usize;
        const MAX_PER_NOTE: usize = 1_400;
        const MAX_TOTAL: usize = 5_200;
        for rel in candidates.iter().take(4) {
            if total >= MAX_TOTAL {
                break;
            }
            let Ok(Some(raw)) = vault.read(&format!("{rel}.md")) else {
                continue;
            };
            let scrubbed = redactor.scrub(&raw);
            let budget = (MAX_TOTAL - total).min(MAX_PER_NOTE);
            let excerpt: String = scrubbed.chars().take(budget).collect();
            if excerpt.trim().is_empty() {
                continue;
            }
            out.push_str(&format!("\n--- NOTE EXISTANTE : {rel} ---\n{}\n", excerpt.trim()));
            total += excerpt.chars().count();
        }
        out
    }

    /// Découpe un long document le long des titres Markdown / paragraphes (max 6 tranches bornées)
    /// puis synthétise chaque tranche avant la distillation finale (Map-Reduce, budgets vérifiés).
    #[allow(clippy::too_many_arguments)]
    fn map_reduce_long_text(
        &self,
        job_id: &str,
        provider: &dyn Provider,
        model: &Option<String>,
        provider_id: &str,
        sens: Sensitivity,
        text: &str,
        max_chunk: usize,
    ) -> VkResult<String> {
        let chunked = split_markdown_chunks_detailed(text, max_chunk.max(2_000), 6);
        if chunked.chunks.len() <= 1 && !chunked.truncated {
            return Ok(chunked.chunks.into_iter().next().unwrap_or_default());
        }
        let schema = serde_json::json!({
            "type": "object",
            "required": ["summary"],
            "properties": {
                "summary": { "type": "string", "minLength": 1 }
            }
        });
        let parse = |v: &serde_json::Value| -> VkResult<String> {
            v.get("summary")
                .and_then(|s| s.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VkError::InvalidOutput("champ summary manquant".into()))
        };
        let total = chunked.chunks.len();
        let mut summaries = Vec::with_capacity(total);
        let mut summarized_chars = 0usize;
        let mut stop_reason: Option<String> = None;
        let mut first_error: Option<VkError> = None;
        for (idx, chunk) in chunked.chunks.into_iter().enumerate() {
            let chunk_len = chunk.chars().count();
            self.llm_preflight()?;
            let req = LlmRequest {
                task: LlmTask::Distill,
                system: format!(
                    "Tu résumes fidèlement la partie {}/{total} d'un long document en français. \
                     Conserve tous les faits clés, noms propres, concepts, chiffres et tâches en puces concises. \
                     Réponds uniquement en JSON {{\"summary\": \"...\"}}.",
                    idx + 1
                ),
                prompt: chunk,
                max_output_tokens: 700,
                sensitivity: sens,
                job_id: Some(job_id.to_string()),
                model: model.clone(),
                local: self.local_hints_for(provider_id),
            };
            match self.call_validated(job_id, provider, &req, &schema, &parse) {
                Ok(s) => {
                    summarized_chars = summarized_chars.saturating_add(chunk_len);
                    summaries.push(format!("### Partie {}/{total}\n{s}", idx + 1));
                }
                Err(e @ (VkError::Paused(_) | VkError::Cancelled | VkError::Budget(_))) => return Err(e),
                Err(e) => {
                    stop_reason = Some(e.to_string());
                    first_error = Some(e);
                    break;
                }
            }
        }
        if summaries.is_empty() {
            if let Some(err) = first_error {
                return Err(err);
            }
            return Ok(String::new());
        }
        let done = summaries.len();
        let partial = done < total || chunked.truncated;
        if partial {
            let covered = if done == total { chunked.covered_chars } else { summarized_chars.min(chunked.total_chars) };
            let raw_pct =
                if chunked.total_chars == 0 { 100 } else { ((covered as f64 / chunked.total_chars as f64) * 100.0).round() as usize };
            let pct = if covered < chunked.total_chars { raw_pct.min(99) } else { raw_pct.min(100) } as u8;
            let info = SynthesisPartial {
                parts_done: done,
                parts_total: total,
                covered_chars: covered,
                total_chars: chunked.total_chars,
                coverage_pct: pct,
                truncated: chunked.truncated,
                stop_reason: stop_reason.clone(),
            };
            if self.queue.get(job_id)?.is_some() {
                self.queue.put_json(job_id, "synthesis_partial", &info)?;
            }
            let header = match (&stop_reason, chunked.truncated) {
                (Some(reason), true) => format!(
                    "[synthèse partielle : {done}/{total} parties traitées, couverture ~{pct}% (document tronqué au-delà de {total} parties) — arrêt : {reason}]"
                ),
                (Some(reason), false) => {
                    format!("[synthèse partielle : {done}/{total} parties traitées, couverture ~{pct}% — arrêt : {reason}]")
                }
                (None, _) => {
                    format!("[synthèse partielle : {done}/{total} parties traitées, couverture ~{pct}% — document tronqué au-delà de {total} parties]")
                }
            };
            self.hub.log("warn", format!("job {job_id} : {header}"));
            Ok(format!("{header}\n\n{}", summaries.join("\n\n")))
        } else {
            Ok(format!("[synthèse par sections d'un document long ({total} parties)]\n\n{}", summaries.join("\n\n")))
        }
    }
}

/// Coupe une chaîne au plus à `max_chars` caractères en privilégiant une fin de phrase
/// ou une limite de mot dans la seconde moitié de la fenêtre, puis repli sur la frontière de caractère.
fn split_slice_boundary(s: &str, max_chars: usize) -> (&str, &str) {
    let Some((hard_end, _)) = s.char_indices().nth(max_chars) else {
        return (s, "");
    };
    let window = &s[..hard_end];
    let min_chars = max_chars / 2;
    let mut best_sentence: Option<usize> = None;
    let mut best_word: Option<usize> = None;
    let chars: Vec<(usize, char)> = window.char_indices().collect();
    for (ci, &(bi, ch)) in chars.iter().enumerate() {
        if ci < min_chars {
            continue;
        }
        if ch == '\n' {
            best_sentence = Some(bi);
            best_word = Some(bi);
        } else if matches!(ch, '.' | '!' | '?') {
            let next_is_sep = chars.get(ci + 1).is_none_or(|&(_, next)| next.is_whitespace());
            if next_is_sep {
                best_sentence = Some(bi + ch.len_utf8());
            }
        } else if ch.is_whitespace() {
            best_word = Some(bi);
        }
    }
    let cut = best_sentence.or(best_word).unwrap_or(hard_end);
    let left = s[..cut].trim_end();
    if left.is_empty() {
        return (&s[..hard_end], &s[hard_end..]);
    }
    let right = s[cut..].trim_start();
    (left, right)
}

/// Découpe un texte long en au plus `max_chunks` tranches d'au plus `chunk_chars` caractères,
/// avec comptabilité précise de la couverture et de la troncature éventuelle.
pub(crate) fn split_markdown_chunks_detailed(text: &str, chunk_chars: usize, max_chunks: usize) -> ChunkedText {
    let total_chars = text.chars().count();
    if max_chunks == 0 || chunk_chars == 0 {
        return ChunkedText { chunks: Vec::new(), covered_chars: 0, total_chars, truncated: total_chars > 0 };
    }
    if total_chars <= chunk_chars {
        return ChunkedText { chunks: vec![text.to_string()], covered_chars: total_chars, total_chars, truncated: false };
    }
    if max_chunks == 1 {
        let (left, right) = split_slice_boundary(text, chunk_chars);
        let covered_chars = left.chars().count();
        return ChunkedText {
            chunks: vec![left.to_string()],
            covered_chars,
            total_chars,
            truncated: !right.is_empty() || covered_chars < total_chars,
        };
    }
    let mut chunks = Vec::new();
    let mut cur = String::new();
    let mut cur_len = 0usize;
    let mut truncated = false;
    for para in text.split("\n\n") {
        let p = para.trim();
        if p.is_empty() {
            continue;
        }
        if chunks.len() >= max_chunks {
            truncated = true;
            break;
        }
        let plen = p.chars().count();
        let is_heading = p.starts_with("# ") || p.starts_with("## ");
        if cur_len > 0 && (cur_len + plen + 2 > chunk_chars || (is_heading && cur_len > chunk_chars / 2)) {
            chunks.push(std::mem::take(&mut cur));
            cur_len = 0;
            if chunks.len() >= max_chunks {
                truncated = true;
                break;
            }
        }
        if plen > chunk_chars {
            // Paragraphe géant : découpe en boucle jusqu'à épuisement ou atteinte de `max_chunks`.
            let mut rest = p;
            while !rest.is_empty() {
                if chunks.len() >= max_chunks {
                    truncated = true;
                    break;
                }
                let rlen = rest.chars().count();
                if rlen <= chunk_chars {
                    cur.push_str(rest);
                    cur_len = rlen;
                    rest = "";
                } else {
                    let (left, right) = split_slice_boundary(rest, chunk_chars);
                    chunks.push(left.to_string());
                    rest = right;
                }
            }
            if truncated {
                break;
            }
        } else {
            if !cur.is_empty() {
                cur.push_str("\n\n");
                cur_len += 2;
            }
            cur.push_str(p);
            cur_len += plen;
        }
    }
    if !cur.trim().is_empty() {
        if chunks.len() < max_chunks {
            chunks.push(cur);
        } else {
            truncated = true;
        }
    }
    let covered_chars = if truncated { chunks.iter().map(|c| c.chars().count()).sum::<usize>().min(total_chars) } else { total_chars };
    ChunkedText { chunks, covered_chars, total_chars, truncated }
}

/// Découpe un texte long en au plus `max_chunks` tranches d'au plus `chunk_chars` caractères,
/// en privilégiant les coupures sur titres Markdown (`# `) ou sauts de paragraphe.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn split_markdown_chunks(text: &str, chunk_chars: usize, max_chunks: usize) -> Vec<String> {
    split_markdown_chunks_detailed(text, chunk_chars, max_chunks).chunks
}

impl Engine {
    /// Action écrite : watcher > règle > route > `create`. Une action qui cible des
    /// notes existantes retombe sur `create` si le catalogue est vide.
    pub(crate) fn choose_action(&self, job: &Job, d: &RouteDecision, rp: Option<&RoutePlan>, _llm_allowed: bool) -> VkResult<ActionKind> {
        let profile = self.profile();
        let from_watcher = match &job.source.origin {
            SourceKind::Watcher { id } => profile.watcher(id).and_then(|w| w.write_action.as_deref()).and_then(ActionKind::parse),
            _ => None,
        };
        let from_rule = match d {
            RouteDecision::Route { rule, .. } => profile
                .routing
                .rules
                .iter()
                .find(|r| &r.pattern == rule && r.action == "route")
                .and_then(|r| r.write_action.as_deref())
                .and_then(ActionKind::parse),
            _ => None,
        };
        let action = from_watcher.or(from_rule).or(rp.and_then(|r| r.action)).unwrap_or_default();
        let folder = match d {
            RouteDecision::Route { folder, .. } => Some(folder.as_str()),
            _ => None,
        };
        let sens = self.sensitivity(job, folder);
        // Journal / tâches : destination fixe ; si elle est moins sensible que le document,
        // on ne l'y écrit pas (repli sur create dans le dossier routé).
        if matches!(action, ActionKind::Journal | ActionKind::Tasks) {
            if let Some(vault_id) = job.vault.as_deref() {
                let vcfg = profile.vault(vault_id).ok_or_else(|| VkError::Config("coffre inconnu".into()))?;
                let (journal, tasks) = self.action_locations(&self.open_vault(vault_id)?);
                let dest = if action == ActionKind::Journal { journal } else { tasks };
                if sens > vcfg.sensitivity_of(&dest) {
                    self.hub
                        .log("warn", format!("action {action} : « {dest} » moins sensible que le document ({sens:?}), repli sur create"));
                    return Ok(ActionKind::Create);
                }
            }
        }
        if action.needs_catalog() {
            let local = rp.and_then(|r| profile.provider(&r.provider)).map(|p| p.kind == ProviderKind::Local).unwrap_or(false);
            let empty = match job.vault.as_deref() {
                Some(v) => self.catalog_for(v, local, sens).map(|c| c.is_empty()).unwrap_or(true),
                None => true,
            };
            if empty {
                self.hub.log("info", format!("action {action} : catalogue du coffre vide, repli sur create"));
                return Ok(ActionKind::Create);
            }
        }
        Ok(action)
    }

    /// Emplacements du journal et de la note de tâches : toujours dans un dossier autorisé
    /// (`Journal` / `Tâches` s'ils sont déclarés dans le coffre, sinon sous l'inbox).
    pub(crate) fn action_locations(&self, vault: &vk_vault::Vault) -> (String, String) {
        let allowed = |d: &str| vault.allowed_folders().iter().any(|f| f == d);
        let inbox = vault.inbox_dir.clone();
        let journal = if allowed("Journal") { "Journal".to_string() } else { format!("{inbox}/Journal") };
        let tasks = if allowed("Tâches") { "Tâches/Tâches".to_string() } else { format!("{inbox}/Tâches") };
        (journal, tasks)
    }

    /// Garde commune aux étapes LLM : pause globale puis pause thermique.
    pub(crate) fn llm_preflight(&self) -> VkResult<()> {
        if self.queue.is_paused(&PauseScope::Global)? {
            return Err(VkError::Paused("pause globale".into()));
        }
        self.thermal_gate()
    }

    /// Double garde : jamais de contenu sensible vers un fournisseur non autorisé.
    pub(crate) fn check_sensitivity(pcfg: Option<&vk_config::ProviderCfg>, provider_id: &str, sens: Sensitivity) -> VkResult<()> {
        if let Some(pc) = pcfg {
            if !pc.kind.allows(sens) {
                return Err(VkError::Sensitivity(format!("{provider_id} refusé pour un contenu {sens:?}")));
            }
        }
        Ok(())
    }

    pub(crate) fn cost_of(&self, provider: &dyn Provider, req: &LlmRequest) -> CostEstimate {
        let est = provider.estimate(req);
        let model = provider.model_for(req);
        let cost_opt = self.pricing().cost_opt(&model, est.input_tokens, est.output_tokens, 0);
        CostEstimate {
            provider: provider.id().to_string(),
            model,
            input_tokens: est.input_tokens,
            output_tokens: est.output_tokens,
            cost_usd: cost_opt.unwrap_or(0.0),
            price_known: cost_opt.is_some(),
        }
    }

    /// Appel avec une relance (« réponse précédente invalide »), usage enregistré à chaque appel.
    pub(crate) fn call_validated<T>(
        &self,
        job: &str,
        provider: &dyn Provider,
        req: &LlmRequest,
        schema: &serde_json::Value,
        parse: &dyn Fn(&serde_json::Value) -> VkResult<T>,
    ) -> VkResult<T> {
        let mut last_err = None;
        for attempt in 0..2 {
            let mut r = req.clone();
            if attempt == 1 {
                r.system.push_str(
                    "\n\nATTENTION : ta réponse précédente était invalide. Respecte strictement le schéma et la liste de dossiers.",
                );
            }
            let cancel = self.cancel_token_for_job(job, provider.id());
            let (v, _) = self.call_budgeted(provider, &r, schema, &cancel)?;
            match parse(&v) {
                Ok(o) => return Ok(o),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| VkError::InvalidOutput("sortie invalide".into())))
    }

    pub(crate) fn stage_distill(&self, job: &mut Job, pipe: &PipelineCfg) -> VkResult<Flow> {
        let id = job.id.clone();
        if self.queue.get_json::<DistillOutput>(&id, "distill")?.is_some()
            || self.queue.get_json::<ActionOutput>(&id, "action_output")?.is_some()
        {
            return Ok(Flow::Next); // déjà fait (reprise)
        }
        let d: RouteDecision = self.queue.get_json(&id, "route")?.ok_or_else(|| VkError::Other("routage manquant".into()))?;
        let llm_allowed: bool = self.queue.get_json(&id, "llm_allowed")?.unwrap_or(false);
        let action: ActionKind = self.queue.get_json(&id, "action")?.unwrap_or_default();
        let fixed_folder = match &d {
            RouteDecision::Route { folder, .. } => Some(folder.clone()),
            RouteDecision::NeedsLlm { .. } => None,
            _ => return Ok(Flow::Next), // inbox / règle sans LLM
        };
        // `tasks` sans permission LLM : extraction déterministe à l'étape Plan.
        if !llm_allowed || pipe.max_output_tokens == 0 {
            return Ok(Flow::Next);
        }
        self.llm_preflight()?;
        let profile = self.profile_for(job);
        let vault_id = job.vault.clone().unwrap_or_default();
        let vcfg = profile.vault(&vault_id).ok_or_else(|| VkError::Config("coffre inconnu".into()))?.clone();
        let sens = self.sensitivity(job, fixed_folder.as_deref());
        let paused = self.paused_providers()?;
        // Fournisseur / modèle / relecteur : route résolue, sinon sélection v0.1.
        let planned: Option<RoutePlan> = self.queue.get_json(&id, "route_plan")?;
        // La route mémorisée date de l'étape Route : on revérifie l'état courant (politique,
        // activation, pause, sensibilité) pour le rédacteur ET le relecteur.
        let had_plan = planned.is_some();
        let planned = planned.and_then(|mut rp| {
            if !vk_llm::is_usable(&profile, &rp.provider, sens, &paused) {
                self.hub.log(
                    "warn",
                    format!("route « {} » : {} indisponible, sélection par défaut", rp.route.clone().unwrap_or_default(), rp.provider),
                );
                return None;
            }
            if let Some(rv) = &rp.reviewer {
                if !vk_llm::is_usable(&profile, &rv.provider, sens, &paused) {
                    self.hub.log("warn", format!("relecteur {} indisponible : retiré de la route", rv.provider));
                    rp.reviewer = None;
                }
            }
            Some(rp)
        });
        // Rédacteur devenu inutilisable : nouvelle résolution avec l'état courant
        // (ne bascule jamais en silence vers le cloud pour un contenu secret).
        let planned = match planned {
            None if had_plan => {
                let class: Option<vk_types::classify::Classification> = self.queue.get_json(&id, "classification")?;
                match class {
                    Some(c) => {
                        let c = vk_types::classify::Classification { sensitivity: c.sensitivity.max(sens), ..c };
                        Some(vk_llm::route::resolve(&profile, &c, &paused)?)
                    }
                    None => None,
                }
            }
            other => other,
        };
        let (provider_id, model, reviewer): (String, Option<String>, Option<Reviewer>) = match planned {
            Some(rp) => (rp.provider, rp.model, rp.reviewer),
            None => (vk_llm::select(&profile, LlmTask::Distill, sens, &paused)?, None, None),
        };
        let pcfg = profile.provider(&provider_id).cloned();
        // Double garde : jamais de contenu sensible vers un fournisseur non autorisé.
        Self::check_sensitivity(pcfg.as_ref(), &provider_id, sens)?;
        // « local » exige que TOUS les destinataires du prompt soient locaux : le relecteur
        // reçoit la même requête (dossiers, catalogue) que le rédacteur.
        let reviewer_local =
            reviewer.as_ref().map(|rv| profile.provider(&rv.provider).is_some_and(|p| p.kind == ProviderKind::Local)).unwrap_or(true);
        let local = pcfg.as_ref().map(|p| p.kind == ProviderKind::Local).unwrap_or(false) && reviewer_local;
        // Dossiers proposables : le dossier imposé, sinon les dossiers autorisés —
        // en excluant les dossiers « secret » si le fournisseur n'est pas local.
        let folders: Vec<String> = match &fixed_folder {
            Some(f) => vec![f.clone()],
            None => vcfg.allowed_folders().into_iter().filter(|f| local || vcfg.sensitivity_of(f) != Sensitivity::Secret).collect(),
        };
        let (doc_title, text): (String, String) = self.queue.get_json(&id, "redacted")?.unwrap_or_default();
        let hint = format!("{doc_title}\n{}", text.chars().take(1_000).collect::<String>());
        let catalog = self.catalog_for_doc(&vault_id, local, sens, &hint)?;
        let prompt_name = if action == ActionKind::Create { pipe.prompt.clone() } else { format!("actions/{}", action.as_str()) };
        let system = crate::prompts::render(self, &prompt_name, &folders, &vcfg.inbox_dir, &profile.app.language, &catalog)?;
        let redactor = self.redactor();
        let provider = self.provider(&provider_id)?;
        let mut body: String = if matches!(action, ActionKind::Create | ActionKind::Split) && text.chars().count() > pipe.max_input_chars {
            self.map_reduce_long_text(&id, provider.as_ref(), &model, &provider_id, sens, &text, pipe.max_input_chars)?
        } else {
            text.chars().take(pipe.max_input_chars).collect()
        };
        if matches!(action, ActionKind::Enrich | ActionKind::Merge) && !catalog.is_empty() {
            let ctx_notes = self.existing_notes_context(&vault_id, &catalog, &redactor);
            if !ctx_notes.is_empty() {
                body = format!("[notes existantes pertinentes]{ctx_notes}\n\n[nouveau document]\n{body}");
            }
        }
        let req = LlmRequest {
            task: LlmTask::Distill,
            system,
            prompt: body,
            max_output_tokens: pipe.max_output_tokens,
            sensitivity: sens,
            job_id: Some(id.clone()),
            model: model.clone(),
            local: self.local_hints_for(&provider_id),
        };
        let est = self.cost_of(provider.as_ref(), &req);
        self.queue.put_artifact(&id, "prompt", format!("[système]\n{}\n\n[document]\n{}", req.system, req.prompt).as_bytes())?;
        self.queue.put_json(&id, "estimate", &est)?;
        self.hub.emit(Event::CostEstimated {
            job_id: id.clone(),
            provider: est.provider.clone(),
            model: est.model.clone(),
            input_tokens: est.input_tokens,
            output_tokens: est.output_tokens,
            cost_usd: est.cost_usd,
        });

        let ctx = ActionCtx { allowed_folders: &folders, catalog: &catalog };
        let schema = ActionOutput::json_schema(action, &ctx);
        // Type de note de repli : celui du dossier choisi (profil), sinon celui de la
        // règle de routage (dossier imposé), sinon « note » (cf. étape Plan).
        let route_type = match &d {
            RouteDecision::Route { note_type, .. } => note_type.clone(),
            _ => None,
        };
        let default_type_for = |folder: &str| -> String {
            vcfg.folders.get(folder).and_then(|f| f.default_type.clone()).or_else(|| route_type.clone()).unwrap_or_else(|| "note".into())
        };
        let parse = |v: &serde_json::Value| -> VkResult<ActionOutput> {
            let mut out = if action == ActionKind::Create {
                let mut o: DistillOutput = serde_json::from_value(v.clone()).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
                // Normalise tags / type AVANT la validation stricte (barrière de sécurité).
                o.normalize(&default_type_for(&o.folder));
                o.validate(&folders)?;
                ActionOutput::Create(o)
            } else {
                ActionOutput::parse(action, v, &ctx)?
            };
            scrub_output(&mut out, &redactor);
            Ok(out)
        };
        let mut out = self.call_validated(&id, provider.as_ref(), &req, &schema, &parse)?;

        if let Some(rv) = reviewer {
            out = self.review_output(job, &req, &schema, &parse, out, &rv, sens)?;
        }
        match out {
            ActionOutput::Create(o) => self.queue.put_artifact(&id, "distill", &json(&o))?,
            other => self.queue.put_json(&id, "action_output", &other)?,
        }
        Ok(Flow::Next)
    }

    /// Mode « plusieurs modèles » : relecture du brouillon ou vote. Toute erreur du
    /// relecteur (hors pause) laisse le brouillon intact.
    #[allow(clippy::too_many_arguments)]
    fn review_output(
        &self,
        job: &Job,
        req: &LlmRequest,
        schema: &serde_json::Value,
        parse: &dyn Fn(&serde_json::Value) -> VkResult<ActionOutput>,
        draft: ActionOutput,
        rv: &Reviewer,
        sens: Sensitivity,
    ) -> VkResult<ActionOutput> {
        let id = &job.id;
        let profile = self.profile();
        let Some(rcfg) = profile.provider(&rv.provider).filter(|p| p.enabled).cloned() else {
            self.hub.log("warn", format!("relecteur {} indisponible : brouillon conservé", rv.provider));
            return Ok(draft);
        };
        if !rcfg.kind.allows(sens) {
            self.hub.log("warn", format!("relecteur {} refusé pour un contenu {sens:?} : brouillon conservé", rv.provider));
            return Ok(draft);
        }
        if self.paused_providers()?.contains(&rv.provider) {
            self.hub.log("warn", format!("relecteur {} en pause : brouillon conservé", rv.provider));
            return Ok(draft);
        }
        let mut rreq = req.clone();
        rreq.model = rv.model.clone();
        rreq.local = self.local_hints_for(&rv.provider);
        let mode = match rv.mode {
            vk_config::ReviewMode::Review => {
                rreq.system.push_str("\n\nTu relis le brouillon ci-dessous et renvoies une version corrigée au même schéma.");
                rreq.prompt = format!("{}\n\n[brouillon]\n{}", req.prompt, serde_json::to_string(&draft).unwrap_or_default());
                "review"
            }
            vk_config::ReviewMode::Vote => "vote",
        };
        let attempt = (|| -> VkResult<ActionOutput> {
            let provider = self.provider(&rv.provider)?;
            let est = self.cost_of(provider.as_ref(), &rreq);
            self.hub.emit(Event::CostEstimated {
                job_id: id.clone(),
                provider: est.provider,
                model: est.model,
                input_tokens: est.input_tokens,
                output_tokens: est.output_tokens,
                cost_usd: est.cost_usd,
            });
            self.call_validated(id, provider.as_ref(), &rreq, schema, parse)
        })();
        let other = match attempt {
            Ok(o) => o,
            Err(e @ (VkError::Paused(_) | VkError::Cancelled)) => return Err(e),
            Err(e) => {
                self.hub.log("warn", format!("relecteur {} : {e} ; brouillon conservé", rv.provider));
                self.queue.put_json(
                    id,
                    "review",
                    &ReviewRecord { mode: mode.into(), reviewer: rv.provider.clone(), agreed: false, kept: "draft".into() },
                )?;
                return Ok(draft);
            }
        };
        let agreed = other.primary_target() == draft.primary_target();
        let keep_other = match rv.mode {
            vk_config::ReviewMode::Review => true,
            vk_config::ReviewMode::Vote => other.confidence() > draft.confidence(),
        };
        if rv.mode == vk_config::ReviewMode::Vote && !agreed {
            self.queue.put_json(id, "force_review", &true)?;
            self.hub.log(
                "warn",
                format!("vote : les modèles divergent ({} / {}), revue humaine requise", draft.primary_target(), other.primary_target()),
            );
        }
        self.queue.put_json(
            id,
            "review",
            &ReviewRecord {
                mode: mode.into(),
                reviewer: rv.provider.clone(),
                agreed,
                kept: if keep_other { "reviewer" } else { "draft" }.into(),
            },
        )?;
        Ok(if keep_other { other } else { draft })
    }

    /// Explique le routage d'un texte **sans aucun appel LLM** (heuristique + table de routes + estimation).
    pub fn explain_route(&self, file_name: &str, text: &str, vault: Option<&str>) -> VkResult<RouteExplanation> {
        let profile = self.profile();
        let vid = vault.map(String::from).or_else(|| self.default_vault()).ok_or_else(|| VkError::Config("aucun coffre".into()))?;
        let vcfg = profile.vault(&vid).ok_or_else(|| VkError::Config(format!("coffre inconnu : {vid}")))?;
        // Même plancher que l'étape Classify : inclut le dossier choisi par une règle.
        let floor = vcfg.sensitivity.max(crate::classify::rule_floor(&profile, file_name, text, &vid, None));
        let class = vk_route::classify::heuristic(file_name, text, floor);
        let mut notes = vec![];
        let plan = vk_llm::route::resolve(&profile, &class, &self.paused_providers()?);
        let rp = match plan {
            Ok(p) => Some(p),
            Err(e) => {
                notes.push(format!("aucun fournisseur utilisable : {e}"));
                None
            }
        };
        if let Some(p) = &rp {
            notes.extend(p.notes.clone());
        }
        // Action : règle de routage > route > create (pas de watcher ici).
        let router = vk_route::Router::new(&profile)?;
        let decision = router
            .decide(&profile, &vk_route::RouteInput { file_name, text_head: text, vault: &vid, forced_folder: None, llm_allowed: true });
        let from_rule = match &decision {
            RouteDecision::Route { rule, .. } => profile
                .routing
                .rules
                .iter()
                .find(|r| &r.pattern == rule && r.action == "route")
                .and_then(|r| r.write_action.as_deref())
                .and_then(ActionKind::parse),
            _ => None,
        };
        let mut action = from_rule.or(rp.as_ref().and_then(|r| r.action)).unwrap_or_default();
        let local = rp.as_ref().and_then(|r| profile.provider(&r.provider)).map(|p| p.kind == ProviderKind::Local).unwrap_or(false);
        if action.needs_catalog() && self.catalog_for(&vid, local, class.sensitivity).map(|c| c.is_empty()).unwrap_or(true) {
            notes.push(format!("catalogue vide : l'action {action} retombe sur create"));
            action = ActionKind::Create;
        }
        // Estimation : requête synthétique, fournisseur construit sans réseau si possible, sinon caractères / 4.
        let pipe = self.pipeline(&profile.app.default_pipeline).ok();
        let (max_in, max_out) = pipe.as_ref().map(|p| (p.max_input_chars, p.max_output_tokens)).unwrap_or((24_000, 4_000));
        let prompt_name = if action == ActionKind::Create {
            pipe.map(|p| p.prompt).unwrap_or_else(|| "distill".into())
        } else {
            format!("actions/{}", action.as_str())
        };
        let system = crate::prompts::render(self, &prompt_name, &vcfg.allowed_folders(), &vcfg.inbox_dir, &profile.app.language, &[])
            .unwrap_or_default();
        let req = LlmRequest {
            task: LlmTask::Distill,
            system,
            prompt: text.chars().take(max_in).collect(),
            max_output_tokens: max_out,
            sensitivity: class.sensitivity,
            job_id: None,
            model: rp.as_ref().and_then(|r| r.model.clone()),
            local: Default::default(),
        };
        let (provider_name, est) = match rp.as_ref() {
            Some(p) => match self.provider(&p.provider) {
                Ok(pr) => (p.provider.clone(), Some(self.cost_of(pr.as_ref(), &req))),
                Err(_) => (p.provider.clone(), None),
            },
            None => ("(aucun)".to_string(), None),
        };
        let est = est.unwrap_or_else(|| CostEstimate {
            provider: provider_name.clone(),
            model: rp.as_ref().and_then(|r| r.model.clone()).unwrap_or_default(),
            input_tokens: (req.system.chars().count() + req.prompt.chars().count()) as u64 / 4,
            output_tokens: max_out as u64 / 2,
            cost_usd: 0.0,
            price_known: false,
        });
        Ok(RouteExplanation {
            classification: class,
            route: rp.as_ref().and_then(|r| r.route.clone()),
            provider: provider_name,
            model: rp.as_ref().and_then(|r| r.model.clone()).or_else(|| (!est.model.is_empty()).then(|| est.model.clone())),
            action,
            reviewer: rp.as_ref().and_then(|r| r.reviewer.as_ref()).map(|r| format!("{} ({:?})", r.provider, r.mode).to_lowercase()),
            notes,
            est_input_tokens: est.input_tokens,
            est_output_tokens: est.output_tokens,
            est_cost_usd: est.cost_usd,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]

    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use vk_config::AppPaths;
    use vk_types::provider::{CancelToken, Caps};

    fn test_engine() -> (tempfile::TempDir, Arc<Engine>, PathBuf) {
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
id = "local"
kind = "local"
flavor = "ollama"
base_url = "http://127.0.0.1:9"
model_fast = "qwen2.5"

[llm]
policy = "local_only"
routing = {{ distill = "local" }}
"#,
            vault.display(),
            inbox.display(),
        );
        let paths = AppPaths::under(&dir.path().join("app"));
        paths.ensure().unwrap();
        std::fs::write(paths.profile(), profile).unwrap();
        let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
        let engine = Engine::open(paths, presets, Arc::new(vk_secrets::MemoryStore::default())).unwrap();
        (dir, engine, inbox)
    }

    struct FailOnChunkProvider {
        fail_at_call: usize,
        calls: AtomicUsize,
    }

    impl Provider for FailOnChunkProvider {
        fn id(&self) -> &str {
            "local"
        }
        fn kind(&self) -> ProviderKind {
            ProviderKind::Local
        }
        fn caps(&self) -> Caps {
            Caps { json_schema: true, max_context: 100_000, local: true, measured_usage: true }
        }
        fn model_for(&self, _: &LlmRequest) -> String {
            "qwen2.5".into()
        }
        fn call_json(&self, req: &LlmRequest, _: &serde_json::Value, _: &CancelToken) -> VkResult<(serde_json::Value, Usage)> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if n >= self.fail_at_call {
                return Err(VkError::Other(format!("panne simulée sur chunk {n}")));
            }
            let usage = Usage {
                provider: "local".into(),
                model: "qwen2.5".into(),
                input_tokens: 120,
                output_tokens: 30,
                cached_tokens: 0,
                cost_estimate: 0.0,
                measured: true,
                job_id: req.job_id.clone(),
                at: now_iso(),
                latency_ms: 5,
            };
            Ok((serde_json::json!({ "summary": format!("résumé partie {n}") }), usage))
        }
    }

    #[test]
    fn oversized_single_paragraph_preserves_start_middle_end() {
        let filler = "alpha beta gamma delta epsilon. ";
        let text = format!("DEBUT_MARQUEUR {} MILIEU_MARQUEUR {} FIN_MARQUEUR", filler.repeat(40), filler.repeat(40),);
        assert!(!text.contains("\n\n"));
        let res = split_markdown_chunks_detailed(&text, 600, 8);
        assert!(res.chunks.len() > 2, "attendu plusieurs tranches, obtenu {}", res.chunks.len());
        assert!(!res.truncated);
        assert_eq!(res.covered_chars, res.total_chars);
        let joined = res.chunks.join(" ");
        assert!(joined.contains("DEBUT_MARQUEUR"));
        assert!(joined.contains("MILIEU_MARQUEUR"));
        assert!(joined.contains("FIN_MARQUEUR"));
        for c in &res.chunks {
            assert!(c.chars().count() <= 600, "tranche trop longue : {}", c.chars().count());
        }
        assert_eq!(split_markdown_chunks(&text, 600, 8), res.chunks);
    }

    #[test]
    fn text_exceeding_max_chunks_marks_truncated_and_covered_chars() {
        let text = "x".repeat(5_500);
        let res = split_markdown_chunks_detailed(&text, 1_000, 3);
        assert_eq!(res.chunks.len(), 3);
        assert!(res.truncated);
        assert_eq!(res.total_chars, 5_500);
        assert_eq!(res.covered_chars, 3_000);
        assert!(res.covered_chars < res.total_chars);
    }

    #[test]
    fn map_reduce_partial_failure_on_chunk_2_reports_honest_header_and_records_usage() {
        let (_dir, engine, inbox) = test_engine();
        let file = inbox.join("long.md");
        std::fs::write(&file, "contenu").unwrap();
        let (job, _) = engine.submit_file(&file, SourceKind::Drop, None).unwrap();

        let p1 = format!("Partie une. {}", "mot ".repeat(600));
        let p2 = format!("Partie deux. {}", "mot ".repeat(600));
        let p3 = format!("Partie trois. {}", "mot ".repeat(600));
        let text = format!("{p1}\n\n{p2}\n\n{p3}");
        let expected_chunks = split_markdown_chunks_detailed(&text, 2_000, 6);
        assert!(expected_chunks.chunks.len() >= 3, "attendu au moins 3 tranches");

        let provider = FailOnChunkProvider { fail_at_call: 2, calls: AtomicUsize::new(0) };
        let out = engine.map_reduce_long_text(&job.id, &provider, &None, "local", Sensitivity::Private, &text, 2_000).unwrap();
        let total = expected_chunks.chunks.len();
        assert!(out.starts_with(&format!("[synthèse partielle : 1/{total} parties traitées")), "{out}");
        assert!(out.contains("panne simulée sur chunk 2"), "{out}");
        assert!(!out.contains(&format!("({total} parties)")), "ne doit pas prétendre que toutes les parties ont réussi : {out}");
        assert!(out.contains("résumé partie 1"), "{out}");

        let partial: SynthesisPartial = engine.queue.get_json(&job.id, "synthesis_partial").unwrap().expect("artefact synthesis_partial");
        assert_eq!(partial.parts_done, 1);
        assert_eq!(partial.parts_total, total);
        assert!(partial.stop_reason.as_deref().unwrap_or("").contains("panne simulée"));
        assert!(partial.coverage_pct < 100);

        let usage: Vec<Usage> = engine.queue.get_json(&job.id, "usage").unwrap().expect("usage chunk 1 enregistré");
        assert_eq!(usage.len(), 1);
        assert_eq!(usage[0].input_tokens, 120);
    }

    #[test]
    fn map_reduce_failure_on_chunk_1_propagates_error_without_raw_fallback() {
        let (_dir, engine, inbox) = test_engine();
        let file = inbox.join("long_fail.md");
        std::fs::write(&file, "contenu").unwrap();
        let (job, _) = engine.submit_file(&file, SourceKind::Drop, None).unwrap();

        let text = format!("{}\n\n{}", "alpha ".repeat(500), "beta ".repeat(500));
        let provider = FailOnChunkProvider { fail_at_call: 1, calls: AtomicUsize::new(0) };
        let err = engine.map_reduce_long_text(&job.id, &provider, &None, "local", Sensitivity::Private, &text, 2_000).unwrap_err();
        assert!(err.to_string().contains("panne simulée sur chunk 1"), "{err}");
    }

    #[test]
    fn cost_estimate_defaults_price_known_for_legacy_json() {
        let raw = r#"{"provider":"cloud","model":"m","input_tokens":10,"output_tokens":5,"cost_usd":0.1}"#;
        let est: CostEstimate = serde_json::from_str(raw).unwrap();
        assert!(est.price_known);
    }
}
