//! Actions sur les fichiers (lot D4) : contrat de sortie du LLM pour chaque
//! action, validé **strictement** avant d'être transformé en `WritePlan` par
//! `vk-plan::actions`. Le LLM propose, le code écrit.
//!
//! * Toute cible (`target`, `targets`) doit figurer dans le catalogue transmis
//!   au LLM ([`ActionCtx::catalog`]) : jamais un chemin inventé.
//! * Tout dossier doit figurer dans la liste autorisée.
//! * Tous les champs sont bornés (longueurs, nombres d'éléments) ; les titres
//!   et titres de section sont sur une ligne, sans `[[` ni `]]`.
//! * Les structures refusent les champs inconnus (`deny_unknown_fields`).

use crate::distill::{is_safe_relative, normalize_tag, MAX_BODY, MAX_LINKS, MAX_RATIONALE, MAX_TAGS, MAX_TAG_LEN};
use crate::{DistillOutput, VkError, VkResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MAX_ACTION_TITLE: usize = 200;
pub const MAX_HEADING: usize = 120;
pub const MAX_ATOMIC_BODY: usize = 8_000;
pub const MIN_SPLIT_NOTES: usize = 1;
pub const MAX_SPLIT_NOTES: usize = 12;
pub const MIN_MERGE_TARGETS: usize = 2;
pub const MAX_MERGE_TARGETS: usize = 5;
pub const MAX_TASKS: usize = 50;
pub const MAX_TASK_TEXT: usize = 300;
pub const MAX_JOURNAL_SUMMARY: usize = 1_200;
/// Confiance attribuée aux actions dont la sortie n'en porte pas (journal, tâches).
pub const DEFAULT_CONFIDENCE: f32 = 0.85;

// ------------------------------------------------------------------ ActionKind

/// Action appliquée à un document (choisie par watcher > règle > route > `create`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ActionKind {
    /// Nouvelle note distillée (comportement v0.1).
    #[default]
    Create,
    /// Section ajoutée à une note existante.
    Enrich,
    /// Découpe en notes atomiques + MOC.
    Split,
    /// Fusion de notes existantes dans une nouvelle (originaux conservés).
    Merge,
    /// Étiquetage + liens ; le texte d'origine est conservé tel quel.
    TagLink,
    /// Entrée du journal du jour.
    Journal,
    /// Extraction de tâches vers une note de tâches.
    Tasks,
}

impl ActionKind {
    pub const ALL: [ActionKind; 7] = [
        ActionKind::Create,
        ActionKind::Enrich,
        ActionKind::Split,
        ActionKind::Merge,
        ActionKind::TagLink,
        ActionKind::Journal,
        ActionKind::Tasks,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ActionKind::Create => "create",
            ActionKind::Enrich => "enrich",
            ActionKind::Split => "split",
            ActionKind::Merge => "merge",
            ActionKind::TagLink => "tag_link",
            ActionKind::Journal => "journal",
            ActionKind::Tasks => "tasks",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase().replace('-', "_");
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// `false` : l'action fonctionne sans LLM (`tasks` : extraction déterministe des `- [ ]`).
    pub fn needs_llm(&self) -> bool {
        !matches!(self, ActionKind::Tasks)
    }

    /// L'action cible des notes existantes : le catalogue doit être offert au LLM.
    pub fn needs_catalog(&self) -> bool {
        matches!(self, ActionKind::Enrich | ActionKind::Merge)
    }
}

impl std::fmt::Display for ActionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// ------------------------------------------------------------------ contexte

/// Ce que le LLM a le droit de référencer.
#[derive(Debug, Clone, Copy)]
pub struct ActionCtx<'a> {
    /// Dossiers de premier niveau autorisés.
    pub allowed_folders: &'a [String],
    /// Chemins (sans `.md`) des notes existantes proposées au LLM.
    pub catalog: &'a [String],
}

/// Chemin de note normalisé : espaces et `.md` final retirés.
pub fn norm_target(t: &str) -> &str {
    t.trim().trim_end_matches(".md")
}

impl ActionCtx<'_> {
    fn in_catalog(&self, target: &str) -> bool {
        let t = norm_target(target);
        self.catalog.iter().any(|c| norm_target(c) == t)
    }

    fn catalog_norm(&self) -> Vec<&str> {
        self.catalog.iter().map(|c| norm_target(c)).collect()
    }
}

// ------------------------------------------------------------------ sorties

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnrichOutput {
    /// Note existante (du catalogue) à enrichir.
    pub target: String,
    /// Titre de la section ajoutée (sur une ligne).
    pub heading: String,
    pub body: String,
    #[serde(default)]
    pub rationale: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AtomicNote {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SplitOutput {
    pub moc_title: String,
    pub folder: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub notes: Vec<AtomicNote>,
    #[serde(default)]
    pub rationale: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MergeOutput {
    /// Notes existantes (du catalogue) à fusionner : 2 à 5, distinctes.
    pub targets: Vec<String>,
    pub title: String,
    pub folder: String,
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub rationale: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagLinkOutput {
    pub title: String,
    pub folder: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Notes existantes à lier (filtrées sur le coffre par le plan).
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub rationale: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct JournalOutput {
    pub summary: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TaskItem {
    pub text: String,
    /// Échéance `AAAA-MM-JJ`, si le document en donne une.
    #[serde(default)]
    pub due: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TasksOutput {
    pub tasks: Vec<TaskItem>,
}

// ------------------------------------------------------------------ validations

fn bad<T>(m: impl Into<String>) -> VkResult<T> {
    Err(VkError::InvalidOutput(m.into()))
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Titre / titre de section : non vide, borné, une seule ligne, sans `[[`/`]]`.
fn check_line(label: &str, s: &str, max: usize) -> VkResult<()> {
    if s.trim().is_empty() || len(s) > max {
        return bad(format!("{label} vide ou trop long"));
    }
    if s.chars().any(|c| c.is_control()) {
        return bad(format!("{label} : retour à la ligne ou caractère de contrôle"));
    }
    if s.contains("[[") || s.contains("]]") {
        return bad(format!("{label} : `[[`/`]]` interdits"));
    }
    Ok(())
}

fn check_body(label: &str, s: &str, max: usize) -> VkResult<()> {
    if s.trim().is_empty() {
        return bad(format!("{label} vide"));
    }
    if len(s) > max {
        return bad(format!("{label} trop long"));
    }
    if s.contains('\0') {
        return bad(format!("{label} : octet nul"));
    }
    Ok(())
}

fn check_meta(rationale: &str, confidence: f32) -> VkResult<()> {
    if len(rationale) > MAX_RATIONALE {
        return bad("justification trop longue");
    }
    if confidence.is_nan() || !(0.0..=1.0).contains(&confidence) {
        return bad("confiance hors [0,1]");
    }
    Ok(())
}

fn check_tags(tags: &[String]) -> VkResult<()> {
    if tags.len() > MAX_TAGS || tags.iter().any(|t| len(t) > MAX_TAG_LEN) {
        return bad("trop de tags ou tag trop long");
    }
    if tags.iter().any(|t| t.chars().any(|c| c.is_whitespace() || c.is_control() || "[]{}:#,\"'".contains(c))) {
        return bad("tag avec caractères interdits");
    }
    Ok(())
}

fn check_folder(ctx: &ActionCtx<'_>, folder: &str) -> VkResult<()> {
    if !ctx.allowed_folders.iter().any(|f| f == folder) {
        return bad(format!("dossier hors liste autorisée : {folder}"));
    }
    if !is_safe_relative(folder) {
        return bad(format!("dossier dangereux : {folder}"));
    }
    Ok(())
}

fn check_target(ctx: &ActionCtx<'_>, target: &str) -> VkResult<()> {
    if !is_safe_relative(target) {
        return bad(format!("cible non relative ou dangereuse : {target}"));
    }
    if !ctx.in_catalog(target) {
        return bad(format!("cible absente du catalogue : {target}"));
    }
    Ok(())
}

/// `AAAA-MM-JJ` calendaire valide.
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && s.parse::<jiff::civil::Date>().is_ok()
}

fn tags_schema() -> Value {
    json!({"type": "array", "maxItems": MAX_TAGS, "items": {"type": "string", "maxLength": MAX_TAG_LEN}})
}

impl EnrichOutput {
    pub fn json_schema(ctx: &ActionCtx<'_>) -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["target", "heading", "body", "rationale", "confidence"],
            "properties": {
                "target": {"type": "string", "enum": ctx.catalog_norm()},
                "heading": {"type": "string", "minLength": 1, "maxLength": MAX_HEADING},
                "body": {"type": "string", "minLength": 1, "maxLength": MAX_BODY},
                "rationale": {"type": "string", "maxLength": MAX_RATIONALE},
                "confidence": {"type": "number", "minimum": 0, "maximum": 1}
            }
        })
    }

    pub fn validate(&self, ctx: &ActionCtx<'_>) -> VkResult<()> {
        check_target(ctx, &self.target)?;
        check_line("titre de section", &self.heading, MAX_HEADING)?;
        check_body("corps", &self.body, MAX_BODY)?;
        check_meta(&self.rationale, self.confidence)
    }
}

impl SplitOutput {
    pub fn json_schema(ctx: &ActionCtx<'_>) -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["moc_title", "folder", "tags", "notes", "rationale", "confidence"],
            "properties": {
                "moc_title": {"type": "string", "minLength": 1, "maxLength": MAX_ACTION_TITLE},
                "folder": {"type": "string", "enum": ctx.allowed_folders},
                "tags": tags_schema(),
                "notes": {"type": "array", "minItems": MIN_SPLIT_NOTES, "maxItems": MAX_SPLIT_NOTES, "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["title", "body", "tags"],
                    "properties": {
                        "title": {"type": "string", "minLength": 1, "maxLength": MAX_ACTION_TITLE},
                        "body": {"type": "string", "minLength": 1, "maxLength": MAX_ATOMIC_BODY},
                        "tags": tags_schema()
                    }
                }},
                "rationale": {"type": "string", "maxLength": MAX_RATIONALE},
                "confidence": {"type": "number", "minimum": 0, "maximum": 1}
            }
        })
    }

    pub fn validate(&self, ctx: &ActionCtx<'_>) -> VkResult<()> {
        check_line("titre du MOC", &self.moc_title, MAX_ACTION_TITLE)?;
        check_folder(ctx, &self.folder)?;
        check_tags(&self.tags)?;
        if !(MIN_SPLIT_NOTES..=MAX_SPLIT_NOTES).contains(&self.notes.len()) {
            return bad(format!("nombre de notes atomiques hors [{MIN_SPLIT_NOTES},{MAX_SPLIT_NOTES}]"));
        }
        for n in &self.notes {
            check_line("titre de note", &n.title, MAX_ACTION_TITLE)?;
            check_body("corps de note", &n.body, MAX_ATOMIC_BODY)?;
            check_tags(&n.tags)?;
        }
        check_meta(&self.rationale, self.confidence)
    }
}

impl MergeOutput {
    pub fn json_schema(ctx: &ActionCtx<'_>) -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["targets", "title", "folder", "body", "tags", "rationale", "confidence"],
            "properties": {
                "targets": {"type": "array", "minItems": MIN_MERGE_TARGETS, "maxItems": MAX_MERGE_TARGETS, "uniqueItems": true,
                    "items": {"type": "string", "enum": ctx.catalog_norm()}},
                "title": {"type": "string", "minLength": 1, "maxLength": MAX_ACTION_TITLE},
                "folder": {"type": "string", "enum": ctx.allowed_folders},
                "body": {"type": "string", "minLength": 1, "maxLength": MAX_BODY},
                "tags": tags_schema(),
                "rationale": {"type": "string", "maxLength": MAX_RATIONALE},
                "confidence": {"type": "number", "minimum": 0, "maximum": 1}
            }
        })
    }

    pub fn validate(&self, ctx: &ActionCtx<'_>) -> VkResult<()> {
        if !(MIN_MERGE_TARGETS..=MAX_MERGE_TARGETS).contains(&self.targets.len()) {
            return bad(format!("nombre de notes à fusionner hors [{MIN_MERGE_TARGETS},{MAX_MERGE_TARGETS}]"));
        }
        for t in &self.targets {
            check_target(ctx, t)?;
        }
        let mut seen: Vec<&str> = vec![];
        for t in &self.targets {
            let t = norm_target(t);
            if seen.contains(&t) {
                return bad(format!("cible dupliquée : {t}"));
            }
            seen.push(t);
        }
        check_line("titre", &self.title, MAX_ACTION_TITLE)?;
        check_folder(ctx, &self.folder)?;
        check_body("corps", &self.body, MAX_BODY)?;
        check_tags(&self.tags)?;
        check_meta(&self.rationale, self.confidence)
    }
}

impl TagLinkOutput {
    pub fn json_schema(ctx: &ActionCtx<'_>) -> Value {
        let mut item = json!({"type": "string", "maxLength": 200});
        if !ctx.catalog.is_empty() {
            item["enum"] = json!(ctx.catalog_norm());
        }
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["title", "folder", "tags", "links", "rationale", "confidence"],
            "properties": {
                "title": {"type": "string", "minLength": 1, "maxLength": MAX_ACTION_TITLE},
                "folder": {"type": "string", "enum": ctx.allowed_folders},
                "tags": tags_schema(),
                "links": {"type": "array", "maxItems": MAX_LINKS, "items": item},
                "rationale": {"type": "string", "maxLength": MAX_RATIONALE},
                "confidence": {"type": "number", "minimum": 0, "maximum": 1}
            }
        })
    }

    pub fn validate(&self, ctx: &ActionCtx<'_>) -> VkResult<()> {
        check_line("titre", &self.title, MAX_ACTION_TITLE)?;
        check_folder(ctx, &self.folder)?;
        check_tags(&self.tags)?;
        if self.links.len() > MAX_LINKS {
            return bad("trop de liens");
        }
        for l in &self.links {
            if !is_safe_relative(l) {
                return bad(format!("lien non relatif ou dangereux : {l}"));
            }
        }
        check_meta(&self.rationale, self.confidence)
    }
}

impl JournalOutput {
    pub fn json_schema(_ctx: &ActionCtx<'_>) -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["summary", "tags"],
            "properties": {
                "summary": {"type": "string", "minLength": 1, "maxLength": MAX_JOURNAL_SUMMARY},
                "tags": tags_schema()
            }
        })
    }

    pub fn validate(&self, _ctx: &ActionCtx<'_>) -> VkResult<()> {
        check_body("résumé", &self.summary, MAX_JOURNAL_SUMMARY)?;
        check_tags(&self.tags)
    }
}

impl TasksOutput {
    pub fn json_schema(_ctx: &ActionCtx<'_>) -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["tasks"],
            "properties": {
                "tasks": {"type": "array", "maxItems": MAX_TASKS, "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["text"],
                    "properties": {
                        "text": {"type": "string", "minLength": 1, "maxLength": MAX_TASK_TEXT},
                        "due": {"type": ["string", "null"], "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$"}
                    }
                }}
            }
        })
    }

    pub fn validate(&self, _ctx: &ActionCtx<'_>) -> VkResult<()> {
        if self.tasks.len() > MAX_TASKS {
            return bad("trop de tâches");
        }
        for t in &self.tasks {
            check_line("tâche", &t.text, MAX_TASK_TEXT)?;
            if let Some(d) = &t.due {
                if !valid_date(d) {
                    return bad(format!("échéance invalide (AAAA-MM-JJ attendu) : {d}"));
                }
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ ActionOutput

/// Sortie validée d'une action, étiquetée par l'action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ActionOutput {
    Create(DistillOutput),
    Enrich(EnrichOutput),
    Split(SplitOutput),
    Merge(MergeOutput),
    TagLink(TagLinkOutput),
    Journal(JournalOutput),
    Tasks(TasksOutput),
}

impl ActionOutput {
    pub fn kind(&self) -> ActionKind {
        match self {
            ActionOutput::Create(_) => ActionKind::Create,
            ActionOutput::Enrich(_) => ActionKind::Enrich,
            ActionOutput::Split(_) => ActionKind::Split,
            ActionOutput::Merge(_) => ActionKind::Merge,
            ActionOutput::TagLink(_) => ActionKind::TagLink,
            ActionOutput::Journal(_) => ActionKind::Journal,
            ActionOutput::Tasks(_) => ActionKind::Tasks,
        }
    }

    /// Confiance déclarée (journal et tâches n'en portent pas : [`DEFAULT_CONFIDENCE`]).
    pub fn confidence(&self) -> f32 {
        match self {
            ActionOutput::Create(o) => o.confidence,
            ActionOutput::Enrich(o) => o.confidence,
            ActionOutput::Split(o) => o.confidence,
            ActionOutput::Merge(o) => o.confidence,
            ActionOutput::TagLink(o) => o.confidence,
            ActionOutput::Journal(_) | ActionOutput::Tasks(_) => DEFAULT_CONFIDENCE,
        }
    }

    /// Destination principale, pour comparer deux sorties (vote) : dossier,
    /// note cible (fusion : cibles triées, jointes par `+`), ou nom d'action.
    pub fn primary_target(&self) -> String {
        match self {
            ActionOutput::Create(o) => o.folder.clone(),
            ActionOutput::Enrich(o) => norm_target(&o.target).to_string(),
            ActionOutput::Split(o) => o.folder.clone(),
            ActionOutput::Merge(o) => {
                let mut t: Vec<&str> = o.targets.iter().map(|t| norm_target(t)).collect();
                t.sort_unstable();
                t.join("+")
            }
            ActionOutput::TagLink(o) => o.folder.clone(),
            ActionOutput::Journal(_) => "journal".into(),
            ActionOutput::Tasks(_) => "tasks".into(),
        }
    }

    pub fn validate(&self, ctx: &ActionCtx<'_>) -> VkResult<()> {
        match self {
            ActionOutput::Create(o) => o.validate(ctx.allowed_folders),
            ActionOutput::Enrich(o) => o.validate(ctx),
            ActionOutput::Split(o) => o.validate(ctx),
            ActionOutput::Merge(o) => o.validate(ctx),
            ActionOutput::TagLink(o) => o.validate(ctx),
            ActionOutput::Journal(o) => o.validate(ctx),
            ActionOutput::Tasks(o) => o.validate(ctx),
        }
    }

    /// Désérialise la sortie brute du LLM pour `kind` puis la valide.
    pub fn parse(kind: ActionKind, value: &Value, ctx: &ActionCtx<'_>) -> VkResult<Self> {
        fn de<T: serde::de::DeserializeOwned>(v: &Value) -> VkResult<T> {
            serde_json::from_value(v.clone()).map_err(|e| VkError::InvalidOutput(e.to_string()))
        }
        let mut out = match kind {
            ActionKind::Create => ActionOutput::Create(de(value)?),
            ActionKind::Enrich => ActionOutput::Enrich(de(value)?),
            ActionKind::Split => ActionOutput::Split(de(value)?),
            ActionKind::Merge => ActionOutput::Merge(de(value)?),
            ActionKind::TagLink => ActionOutput::TagLink(de(value)?),
            ActionKind::Journal => ActionOutput::Journal(de(value)?),
            ActionKind::Tasks => ActionOutput::Tasks(de(value)?),
        };
        out.normalize();
        out.validate(ctx)?;
        Ok(out)
    }

    /// Normalise les tags (`#Cours`, `machine learning`… tolérés comme pour
    /// `DistillOutput::normalize`) avant validation. Ne touche à rien d'autre.
    pub fn normalize(&mut self) {
        fn tags(t: &mut Vec<String>) {
            let mut out: Vec<String> = vec![];
            for n in t.iter().filter_map(|x| normalize_tag(x)) {
                if !out.contains(&n) && out.len() < MAX_TAGS {
                    out.push(n);
                }
            }
            *t = out;
        }
        match self {
            ActionOutput::Create(o) => o.normalize("note"),
            ActionOutput::Split(o) => {
                tags(&mut o.tags);
                o.notes.iter_mut().for_each(|n| tags(&mut n.tags));
            }
            ActionOutput::Merge(o) => tags(&mut o.tags),
            ActionOutput::TagLink(o) => tags(&mut o.tags),
            ActionOutput::Journal(o) => tags(&mut o.tags),
            ActionOutput::Enrich(_) | ActionOutput::Tasks(_) => {}
        }
    }

    /// Schéma JSON strict transmis au fournisseur pour `kind`.
    pub fn json_schema(kind: ActionKind, ctx: &ActionCtx<'_>) -> Value {
        match kind {
            ActionKind::Create => DistillOutput::json_schema(ctx.allowed_folders),
            ActionKind::Enrich => EnrichOutput::json_schema(ctx),
            ActionKind::Split => SplitOutput::json_schema(ctx),
            ActionKind::Merge => MergeOutput::json_schema(ctx),
            ActionKind::TagLink => TagLinkOutput::json_schema(ctx),
            ActionKind::Journal => JournalOutput::json_schema(ctx),
            ActionKind::Tasks => TasksOutput::json_schema(ctx),
        }
    }
}

// ------------------------------------------------------------------ tâches déterministes

/// Extrait les cases à cocher non cochées (`- [ ] texte`, aussi `*` et `+`) d'un
/// texte : trim, dédoublonnage (espaces multiples ramenés à un seul), 50 max,
/// 300 caractères max par tâche. Aucun LLM.
pub fn extract_checkbox_tasks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in text.lines() {
        let l = line.trim_start();
        let Some(rest) = l.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix(" [ ] ")) else {
            continue;
        };
        let t: String = rest.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            continue;
        }
        let t: String = t.chars().take(MAX_TASK_TEXT).collect();
        if !out.contains(&t) {
            out.push(t);
            if out.len() >= MAX_TASKS {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folders() -> Vec<String> {
        vec!["01-Cours".into(), "02-Projets".into()]
    }
    fn catalog() -> Vec<String> {
        vec!["01-Cours/Algèbre".into(), "01-Cours/Groupes".into(), "02-Projets/Plan".into()]
    }
    fn ctx<'a>(f: &'a [String], c: &'a [String]) -> ActionCtx<'a> {
        ActionCtx { allowed_folders: f, catalog: c }
    }

    fn parse(kind: ActionKind, v: Value) -> VkResult<ActionOutput> {
        let (f, c) = (folders(), catalog());
        ActionOutput::parse(kind, &v, &ctx(&f, &c))
    }

    fn enrich() -> Value {
        json!({"target": "01-Cours/Algèbre", "heading": "Précisions", "body": "texte", "rationale": "r", "confidence": 0.8})
    }
    fn split() -> Value {
        json!({"moc_title": "MOC", "folder": "01-Cours", "tags": ["maths"],
            "notes": [{"title": "A", "body": "a", "tags": []}, {"title": "B", "body": "b", "tags": ["x"]}],
            "rationale": "", "confidence": 0.7})
    }
    fn merge() -> Value {
        json!({"targets": ["01-Cours/Algèbre", "01-Cours/Groupes"], "title": "Fusion", "folder": "01-Cours",
            "body": "corps", "tags": [], "rationale": "", "confidence": 0.9})
    }

    #[test]
    fn kind_roundtrip() {
        for k in ActionKind::ALL {
            assert_eq!(ActionKind::parse(k.as_str()), Some(k));
            assert_eq!(serde_json::to_value(k).unwrap(), json!(k.as_str()));
        }
        assert_eq!(ActionKind::parse("Tag-Link"), Some(ActionKind::TagLink));
        assert_eq!(ActionKind::parse("delete"), None);
        assert!(!ActionKind::Tasks.needs_llm());
        assert!(ActionKind::Journal.needs_llm());
        assert_eq!(ActionKind::default(), ActionKind::Create);
    }

    #[test]
    fn valid_outputs_pass() {
        assert!(parse(ActionKind::Enrich, enrich()).is_ok());
        assert!(parse(ActionKind::Split, split()).is_ok());
        let m = parse(ActionKind::Merge, merge()).unwrap();
        assert_eq!(m.primary_target(), "01-Cours/Algèbre+01-Cours/Groupes");
        let t =
            json!({"title": "T", "folder": "01-Cours", "tags": ["a"], "links": ["01-Cours/Algèbre"], "rationale": "", "confidence": 1.0});
        assert_eq!(parse(ActionKind::TagLink, t).unwrap().primary_target(), "01-Cours");
        let j = parse(ActionKind::Journal, json!({"summary": "s", "tags": []})).unwrap();
        assert_eq!(j.confidence(), DEFAULT_CONFIDENCE);
        let k = parse(ActionKind::Tasks, json!({"tasks": [{"text": "x", "due": "2026-11-30"}, {"text": "y"}]})).unwrap();
        assert_eq!(k.kind(), ActionKind::Tasks);
    }

    #[test]
    fn rejects_target_outside_catalog_and_traversal() {
        for bad in ["01-Cours/Inventée", "../../etc/passwd", "/etc/passwd", "01-Cours/../Secret/x", "C:/x", "http://evil/x"] {
            let mut v = enrich();
            v["target"] = json!(bad);
            assert!(parse(ActionKind::Enrich, v).is_err(), "{bad}");
            let mut v = merge();
            v["targets"] = json!(["01-Cours/Algèbre", bad]);
            assert!(parse(ActionKind::Merge, v).is_err(), "{bad}");
        }
    }

    #[test]
    fn target_with_md_suffix_matches_catalog() {
        let mut v = enrich();
        v["target"] = json!("01-Cours/Algèbre.md");
        let o = parse(ActionKind::Enrich, v).unwrap();
        assert_eq!(o.primary_target(), "01-Cours/Algèbre");
    }

    #[test]
    fn rejects_unknown_fields_and_wrong_types() {
        let mut v = enrich();
        v["path"] = json!("../x");
        assert!(parse(ActionKind::Enrich, v).is_err());
        let mut v = split();
        v["notes"][0]["extra"] = json!(1);
        assert!(parse(ActionKind::Split, v).is_err());
        assert!(parse(ActionKind::Tasks, json!({"tasks": [{"text": "x", "done": true}]})).is_err());
        assert!(parse(ActionKind::Journal, json!({"summary": 3, "tags": []})).is_err());
    }

    #[test]
    fn rejects_bounds() {
        // trop de notes / aucune note
        let mut v = split();
        v["notes"] = json!((0..13).map(|i| json!({"title": format!("n{i}"), "body": "b", "tags": []})).collect::<Vec<_>>());
        assert!(parse(ActionKind::Split, v).is_err());
        let mut v = split();
        v["notes"] = json!([]);
        assert!(parse(ActionKind::Split, v).is_err());
        // fusion : 1 cible, doublon, 6 cibles
        let mut v = merge();
        v["targets"] = json!(["01-Cours/Algèbre"]);
        assert!(parse(ActionKind::Merge, v).is_err());
        let mut v = merge();
        v["targets"] = json!(["01-Cours/Algèbre", "01-Cours/Algèbre.md"]);
        assert!(parse(ActionKind::Merge, v).is_err());
        let mut v = merge();
        v["targets"] = json!(["a", "b", "c", "d", "e", "f"]);
        assert!(parse(ActionKind::Merge, v).is_err());
        // tâches > 50
        let many: Vec<Value> = (0..51).map(|i| json!({"text": format!("t{i}")})).collect();
        assert!(parse(ActionKind::Tasks, json!({"tasks": many})).is_err());
        // journal trop long
        assert!(parse(ActionKind::Journal, json!({"summary": "x".repeat(1201), "tags": []})).is_err());
        assert!(parse(ActionKind::Journal, json!({"summary": "x".repeat(1200), "tags": []})).is_ok());
        // corps / confiance
        let mut v = enrich();
        v["body"] = json!("x".repeat(MAX_BODY + 1));
        assert!(parse(ActionKind::Enrich, v).is_err());
        let mut v = enrich();
        v["confidence"] = json!(1.5);
        assert!(parse(ActionKind::Enrich, v).is_err());
        let mut v = enrich();
        v["body"] = json!("   ");
        assert!(parse(ActionKind::Enrich, v).is_err());
    }

    #[test]
    fn rejects_bad_folders_titles_headings_dates() {
        let mut v = split();
        v["folder"] = json!("../Hors");
        assert!(parse(ActionKind::Split, v).is_err());
        let mut v = merge();
        v["folder"] = json!("99-Secret");
        assert!(parse(ActionKind::Merge, v).is_err());
        for h in ["a\nb", "[[x]]", "", "x]]", &"h".repeat(121)] {
            let mut v = enrich();
            v["heading"] = json!(h);
            assert!(parse(ActionKind::Enrich, v).is_err(), "{h:?}");
        }
        let mut v = split();
        v["moc_title"] = json!("MOC [[piège]]");
        assert!(parse(ActionKind::Split, v).is_err());
        let mut v = merge();
        v["title"] = json!("a\r\nb");
        assert!(parse(ActionKind::Merge, v).is_err());
        for d in ["2026-13-01", "2026-02-30", "demain", "2026-1-1", "20261121", "2026-11-21T10:00"] {
            assert!(parse(ActionKind::Tasks, json!({"tasks": [{"text": "x", "due": d}]})).is_err(), "{d}");
        }
        // tags mal formatés : normalisés, pas rejetés
        let mut v = split();
        v["tags"] = json!(["#Machine Learning", "machine-learning"]);
        match parse(ActionKind::Split, v).unwrap() {
            ActionOutput::Split(o) => assert_eq!(o.tags, vec!["machine-learning"]),
            _ => unreachable!(),
        }
    }

    #[test]
    fn tag_link_rejects_traversal_links() {
        for bad in ["../x", "/etc/passwd", "~/x"] {
            let t = json!({"title": "T", "folder": "01-Cours", "tags": [], "links": [bad], "confidence": 0.5});
            assert!(parse(ActionKind::TagLink, t).is_err(), "{bad}");
        }
    }

    #[test]
    fn schemas_are_strict() {
        let (f, c) = (folders(), catalog());
        let cx = ctx(&f, &c);
        for k in ActionKind::ALL {
            let s = ActionOutput::json_schema(k, &cx);
            assert_eq!(s["additionalProperties"], json!(false), "{k}");
        }
        let s = ActionOutput::json_schema(ActionKind::Enrich, &cx);
        assert_eq!(s["properties"]["target"]["enum"][0], "01-Cours/Algèbre");
        let s = ActionOutput::json_schema(ActionKind::Merge, &cx);
        assert_eq!(s["properties"]["targets"]["maxItems"], MAX_MERGE_TARGETS);
        assert_eq!(s["properties"]["folder"]["enum"][1], "02-Projets");
        let s = ActionOutput::json_schema(ActionKind::Split, &cx);
        assert_eq!(s["properties"]["notes"]["maxItems"], MAX_SPLIT_NOTES);
        let s = ActionOutput::json_schema(ActionKind::Tasks, &cx);
        assert_eq!(s["properties"]["tasks"]["maxItems"], MAX_TASKS);
    }

    #[test]
    fn output_enum_serde_roundtrip() {
        let o = parse(ActionKind::Enrich, enrich()).unwrap();
        let v = serde_json::to_value(&o).unwrap();
        assert_eq!(v["action"], "enrich");
        let back: ActionOutput = serde_json::from_value(v).unwrap();
        assert_eq!(back, o);
    }

    #[test]
    fn checkbox_extraction() {
        let t = "# Doc\n- [ ] Appeler Paul\n  * [ ] Écrire   le rapport\n+ [ ] Appeler Paul\n- [x] fait\n-[ ] collé\n- [ ] \n  - [ ] sous-tâche\ntexte - [ ] pas une ligne";
        assert_eq!(extract_checkbox_tasks(t), vec!["Appeler Paul", "Écrire le rapport", "sous-tâche"]);
        let many: String = (0..80).map(|i| format!("- [ ] t{i}\n")).collect();
        assert_eq!(extract_checkbox_tasks(&many).len(), MAX_TASKS);
        assert!(extract_checkbox_tasks("rien").is_empty());
    }
}
