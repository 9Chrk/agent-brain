//! Actions sur les fichiers (lot D4) : transforme une sortie LLM **validée**
//! (`vk_types::actions`) en `WritePlan`. Comme pour `from_distill` : chemins
//! construits par le code (slug unique), frontmatter (`title`, `type`, `tags`,
//! `source` → archive brute, `vk_job`…), liens filtrés sur les notes existantes,
//! `base` = empreintes. Aucune suppression, aucun écrasement : l'enrichissement
//! et la fusion n'ajoutent que des sections.

use crate::{from_distill, rebase, tags_value, unique_note_path};
use vk_types::actions::{
    extract_checkbox_tasks, norm_target, ActionCtx, ActionKind, ActionOutput, EnrichOutput, JournalOutput, MergeOutput, SplitOutput,
    TagLinkOutput, TasksOutput, DEFAULT_CONFIDENCE, MAX_TASKS, MAX_TASK_TEXT,
};
use vk_types::distill::is_safe_relative;
use vk_types::{Usage, VkError, VkResult, WriteOp, WritePlan};
use vk_vault::{render::slugify, Vault};

/// Titre de section de la note de tâches (et de l'ajout daté).
pub const TASKS_HEADING: &str = "Tâches";

/// Entrées communes du dispatcher [`build_action`].
pub struct ActionInput<'a> {
    pub job_id: &'a str,
    pub vault: &'a Vault,
    pub kind: ActionKind,
    /// Sortie LLM validée ; `None` autorisé uniquement pour `tasks` (extraction seule).
    pub output: Option<&'a ActionOutput>,
    /// Chemin relatif de l'archive brute.
    pub source: &'a str,
    /// Texte d'origine (déjà masqué par `Redact`).
    pub original_text: &'a str,
    pub title_of_source: &'a str,
    /// `AAAA-MM-JJ`.
    pub today: &'a str,
    pub journal_dir: &'a str,
    pub tasks_note: &'a str,
    pub usage: Vec<Usage>,
}

fn invalid<T>(m: impl Into<String>) -> VkResult<T> {
    Err(VkError::InvalidOutput(m.into()))
}

/// Contexte de validation tiré du coffre (dossiers autorisés + catalogue des notes).
fn with_ctx<R>(vault: &Vault, f: impl FnOnce(&ActionCtx<'_>) -> R) -> R {
    let catalog = vault.iter_notes();
    f(&ActionCtx { allowed_folders: vault.allowed_folders(), catalog: &catalog })
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Titre sûr pour un contenu : une ligne, sans `[[`/`]]`.
fn clean_title(s: &str) -> String {
    one_line(s).replace("[[", "").replace("]]", "")
}

fn unique_in_plan(vault: &Vault, folder: &str, title: &str, taken: &[String]) -> String {
    let mut path = unique_note_path(vault, folder, title);
    let slug = slugify(title, 80);
    let mut i = 2;
    while taken.contains(&path) {
        path = format!("{folder}/{slug} {i}.md");
        i += 1;
    }
    path
}

fn no_md(p: &str) -> &str {
    p.trim_end_matches(".md")
}

fn frontmatter(title: &str, note_type: &str, tags: &[String], source: &str, job_id: &str, today: &str) -> Vec<(String, String)> {
    let mut fm =
        vec![("title".into(), clean_title(title)), ("type".into(), note_type.into()), ("tags".into(), tags_value(tags, note_type))];
    if !source.trim().is_empty() {
        fm.push(("source".into(), format!("[[{}]]", source.trim())));
    }
    fm.extend([("created".into(), today.into()), ("updated".into(), today.into()), ("vk_job".into(), job_id.into())]);
    fm
}

fn finish(input: &Common<'_>, ops: Vec<WriteOp>, confidence: f32, rationale: &str) -> VkResult<WritePlan> {
    let mut plan = WritePlan {
        job_id: input.job_id.into(),
        vault: input.vault.id.clone(),
        ops,
        confidence: confidence.clamp(0.0, 1.0),
        rationale: rationale.chars().take(400).collect(),
        provider_usage: input.usage.clone(),
        base: vec![],
    };
    rebase(&mut plan, input.vault)?;
    Ok(plan)
}

/// Paramètres partagés par les constructeurs.
pub struct Common<'a> {
    pub job_id: &'a str,
    pub vault: &'a Vault,
    pub source: &'a str,
    pub today: &'a str,
    pub usage: Vec<Usage>,
}

fn source_line(source: &str) -> String {
    format!("Source : [[{source}]]")
}

fn link_ops(vault: &Vault, from: &str, links: &[(String, String)]) -> Vec<WriteOp> {
    let existing = vault.iter_notes();
    let from_n = no_md(from);
    let mut seen: Vec<String> = vec![];
    let mut ops = vec![];
    for (target, label) in links {
        let t = norm_target(target).to_string();
        if t != from_n && existing.contains(&t) && !seen.contains(&t) {
            ops.push(WriteOp::AddLink { from: from.into(), to: t.clone(), label: label.clone() });
            seen.push(t);
        }
    }
    ops
}

/// `enrich` → section « {heading} — {date} » ajoutée à la note cible.
pub fn enrich(c: &Common<'_>, out: &EnrichOutput) -> VkResult<WritePlan> {
    with_ctx(c.vault, |ctx| out.validate(ctx))?;
    let target = norm_target(&out.target).to_string();
    if !c.vault.exists(&Vault::note_rel(&target)) {
        return invalid(format!("la note cible n'existe plus : {target}"));
    }
    let body = format!("{}\n\n{}", out.body.trim(), source_line(c.source));
    let ops = vec![WriteOp::AppendSection { path: target, heading: format!("{} — {}", clean_title(&out.heading), c.today), body }];
    finish(c, ops, out.confidence, &out.rationale)
}

/// `split` → une note atomique par élément + un MOC qui les liste (chaque note renvoie au MOC).
pub fn split(c: &Common<'_>, out: &SplitOutput) -> VkResult<WritePlan> {
    with_ctx(c.vault, |ctx| out.validate(ctx))?;
    let mut taken: Vec<String> = vec![];
    let mut atomic: Vec<(String, &str)> = vec![];
    for n in &out.notes {
        let p = unique_in_plan(c.vault, &out.folder, &n.title, &taken);
        taken.push(p.clone());
        atomic.push((p, &n.title));
    }
    let moc_path = unique_in_plan(c.vault, &out.folder, &out.moc_title, &taken);
    let mut ops = vec![];
    for (note, (path, title)) in out.notes.iter().zip(&atomic) {
        let fm = frontmatter(title, "atomic", &note.tags, c.source, c.job_id, c.today);
        let body = format!("# {}\n\n{}", clean_title(title), note.body.trim());
        ops.push(WriteOp::CreateNote { path: path.clone(), frontmatter: fm, body });
    }
    let moc_title = clean_title(&out.moc_title);
    let mut list = String::new();
    for (path, title) in &atomic {
        list.push_str(&format!("- [[{}|{}]]\n", no_md(path), clean_title(title)));
    }
    let fm = frontmatter(&moc_title, "moc", &out.tags, c.source, c.job_id, c.today);
    ops.push(WriteOp::CreateNote { path: moc_path.clone(), frontmatter: fm, body: format!("# {moc_title}\n\n{}", list.trim_end()) });
    for (path, _) in &atomic {
        ops.push(WriteOp::AddLink { from: path.clone(), to: no_md(&moc_path).into(), label: moc_title.clone() });
    }
    finish(c, ops, out.confidence, &out.rationale)
}

/// `merge` → note fusionnée (`merged_from`) + section « Fusionnée » dans chaque original (rien n'est supprimé).
pub fn merge(c: &Common<'_>, out: &MergeOutput) -> VkResult<WritePlan> {
    with_ctx(c.vault, |ctx| out.validate(ctx))?;
    let targets: Vec<String> = out.targets.iter().map(|t| norm_target(t).to_string()).collect();
    if let Some(t) = targets.iter().find(|t| !c.vault.exists(&Vault::note_rel(t))) {
        return invalid(format!("la note à fusionner n'existe plus : {t}"));
    }
    let path = unique_note_path(c.vault, &out.folder, &out.title);
    let mut fm = frontmatter(&out.title, "note", &out.tags, c.source, c.job_id, c.today);
    let from = targets.iter().map(|t| format!("\"[[{}]]\"", t.replace('"', "'"))).collect::<Vec<_>>().join(", ");
    fm.push(("merged_from".into(), format!("[{from}]")));
    let title = clean_title(&out.title);
    let body = format!("# {title}\n\n{}", out.body.trim());
    let mut ops = vec![WriteOp::CreateNote { path: path.clone(), frontmatter: fm, body }];
    for t in &targets {
        ops.push(WriteOp::AppendSection {
            path: t.clone(),
            heading: format!("Fusionnée — {}", c.today),
            body: format!("Contenu fusionné dans [[{}]].", no_md(&path)),
        });
    }
    finish(c, ops, out.confidence, &out.rationale)
}

/// `tag_link` → note dont le corps est le texte d'origine **verbatim** ; liens uniquement vers des notes existantes.
pub fn tag_link(c: &Common<'_>, out: &TagLinkOutput, original_text: &str) -> VkResult<WritePlan> {
    with_ctx(c.vault, |ctx| out.validate(ctx))?;
    if original_text.trim().is_empty() {
        return invalid("texte d'origine vide");
    }
    let path = unique_note_path(c.vault, &out.folder, &out.title);
    let fm = frontmatter(&out.title, "note", &out.tags, c.source, c.job_id, c.today);
    let mut ops = vec![WriteOp::CreateNote { path: path.clone(), frontmatter: fm, body: original_text.trim().to_string() }];
    let links: Vec<(String, String)> = out.links.iter().map(|l| (l.clone(), String::new())).collect();
    ops.extend(link_ops(c.vault, &path, &links));
    finish(c, ops, out.confidence, &out.rationale)
}

/// `journal` → entrée du jour dans `{journal_dir}/{today}.md` (le coffre ajoute une section datée si le fichier existe).
pub fn journal(c: &Common<'_>, out: &JournalOutput, journal_dir: &str, title_of_source: &str) -> VkResult<WritePlan> {
    with_ctx(c.vault, |ctx| out.validate(ctx))?;
    let dir = journal_dir.trim().trim_end_matches('/');
    if !is_safe_relative(dir) {
        return invalid(format!("dossier de journal dangereux : {journal_dir}"));
    }
    let path = format!("{dir}/{}.md", c.today);
    if !c.vault.folder_allowed(&path) {
        return Err(VkError::FolderNotAllowed(path));
    }
    let fm = frontmatter(c.today, "journal", &out.tags, c.source, c.job_id, c.today);
    let heading = match clean_title(title_of_source) {
        t if t.is_empty() => "Document".to_string(),
        t => t,
    };
    let body = format!("### {heading}\n{}\n\n{}", out.summary.trim(), source_line(c.source));
    finish(c, vec![WriteOp::CreateNote { path, frontmatter: fm, body }], DEFAULT_CONFIDENCE, "entrée de journal")
}

fn task_key(s: &str) -> String {
    one_line(s).to_lowercase()
}

/// `tasks` → cases `- [ ]` ajoutées à la note de tâches (créée si absente).
///
/// `AppendBullet` produirait `- AAAA-MM-JJ : …` (pas une case à cocher) : on
/// utilise donc une `AppendSection` « Tâches — {date} » dont le corps est une
/// liste de vraies cases `- [ ] texte` (+ ` 📅 échéance`). Les tâches déjà
/// présentes dans la note sont ignorées.
pub fn tasks(c: &Common<'_>, tasks_note: &str, deterministic: Vec<String>, llm: Option<&TasksOutput>) -> VkResult<WritePlan> {
    if let Some(l) = llm {
        with_ctx(c.vault, |ctx| l.validate(ctx))?;
    }
    let note = no_md(tasks_note.trim()).to_string();
    if !is_safe_relative(&note) {
        return invalid(format!("note de tâches dangereuse : {tasks_note}"));
    }
    let rel = Vault::note_rel(&note);
    if !c.vault.folder_allowed(&rel) {
        return Err(VkError::FolderNotAllowed(rel));
    }
    let current = c.vault.read(&rel)?;
    let mut known: Vec<String> = current.as_deref().map(extract_checkbox_tasks).unwrap_or_default().iter().map(|t| task_key(t)).collect();
    let mut lines: Vec<String> = vec![];
    let all = deterministic
        .into_iter()
        .map(|t| (t, None))
        .chain(llm.into_iter().flat_map(|l| l.tasks.iter().map(|t| (t.text.clone(), t.due.clone()))));
    let mut any = false;
    for (text, due) in all {
        let text: String = one_line(&text).chars().take(MAX_TASK_TEXT).collect();
        if text.is_empty() {
            continue;
        }
        any = true;
        let key = task_key(&text);
        if known.contains(&key) || lines.len() >= MAX_TASKS {
            continue;
        }
        known.push(key);
        lines.push(match due {
            Some(d) => format!("- [ ] {text} 📅 {d}"),
            None => format!("- [ ] {text}"),
        });
    }
    if !any {
        return invalid("aucune tâche");
    }
    if lines.is_empty() {
        return invalid("aucune tâche nouvelle (déjà présentes dans la note)");
    }
    let mut ops = vec![];
    if current.is_none() {
        let fm = frontmatter(TASKS_HEADING, "tasks", &[], c.source, c.job_id, c.today);
        ops.push(WriteOp::CreateNote { path: rel.clone(), frontmatter: fm, body: format!("# {TASKS_HEADING}") });
    }
    ops.push(WriteOp::AppendSection {
        path: rel,
        heading: format!("{TASKS_HEADING} — {}", c.today),
        body: format!("{}\n\n{}", lines.join("\n"), source_line(c.source)),
    });
    finish(c, ops, DEFAULT_CONFIDENCE, "tâches extraites")
}

/// Dispatcher : `create` délègue à `from_distill` ; les autres à leur constructeur.
pub fn build_action(input: ActionInput<'_>) -> VkResult<WritePlan> {
    let c = Common { job_id: input.job_id, vault: input.vault, source: input.source, today: input.today, usage: input.usage.clone() };
    if let Some(o) = input.output {
        if o.kind() != input.kind {
            return invalid(format!("sortie « {} » pour l'action « {} »", o.kind(), input.kind));
        }
    }
    let missing = || invalid(format!("sortie LLM absente pour l'action « {} »", input.kind));
    match (input.kind, input.output) {
        (ActionKind::Create, Some(ActionOutput::Create(o))) => from_distill(input.job_id, input.vault, o, input.source, input.usage),
        (ActionKind::Enrich, Some(ActionOutput::Enrich(o))) => enrich(&c, o),
        (ActionKind::Split, Some(ActionOutput::Split(o))) => split(&c, o),
        (ActionKind::Merge, Some(ActionOutput::Merge(o))) => merge(&c, o),
        (ActionKind::TagLink, Some(ActionOutput::TagLink(o))) => tag_link(&c, o, input.original_text),
        (ActionKind::Journal, Some(ActionOutput::Journal(o))) => journal(&c, o, input.journal_dir, input.title_of_source),
        (ActionKind::Tasks, out) => {
            let llm = match out {
                Some(ActionOutput::Tasks(t)) => Some(t),
                _ => None,
            };
            tasks(&c, input.tasks_note, extract_checkbox_tasks(input.original_text), llm)
        }
        _ => missing(),
    }
}
