//! Étape `Plan` : transforme une décision (règle ou sortie LLM validée) en
//! [`WritePlan`], le **contrat** entre l'intelligence et le disque.
//!
//! * Le plan est construit à partir de données déjà masquées (`Redact`).
//! * Chaque chemin est construit par le code (slug), jamais repris tel quel
//!   du LLM ; les liens proposés sont filtrés sur les notes existantes.
//! * `base` capture l'empreinte des fichiers ciblés → `vk-vault` détecte toute
//!   modification concurrente (Obsidian, synchro) avant d'appliquer.

pub mod actions;
pub mod capture;
pub mod courses;

use vk_types::{today, DistillOutput, Usage, VkError, VkResult, WriteOp, WritePlan};
use vk_vault::{render::slugify, Vault};

/// Entrée commune aux deux chemins (règle déterministe / LLM).
pub struct PlanInput<'a> {
    pub job_id: &'a str,
    pub vault: &'a Vault,
    pub folder: &'a str,
    pub title: &'a str,
    pub note_type: &'a str,
    pub tags: &'a [String],
    pub summary: &'a str,
    pub body: &'a str,
    /// Chemin relatif de l'archive brute (traçabilité P4).
    pub source: &'a str,
    pub links: &'a [(String, String)],
    pub confidence: f32,
    pub rationale: &'a str,
    pub usage: Vec<Usage>,
}

pub(crate) fn tags_value(tags: &[String], note_type: &str) -> String {
    let mut t: Vec<String> = tags
        .iter()
        .map(|t| t.trim().trim_start_matches('#').to_string())
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "-_/".contains(c)))
        .collect();
    if t.is_empty() {
        t.push(note_type.to_string());
    }
    t.dedup();
    format!("[{}]", t.join(", "))
}

/// Chemin de note unique dans le dossier (suffixe ` 2`, ` 3`… si collision).
pub fn unique_note_path(vault: &Vault, folder: &str, title: &str) -> String {
    let slug = slugify(title, 80);
    let mut rel = format!("{folder}/{slug}.md");
    let mut i = 2;
    while vault.exists(&rel) {
        rel = format!("{folder}/{slug} {i}.md");
        i += 1;
    }
    rel
}

pub fn build(input: PlanInput<'_>) -> VkResult<WritePlan> {
    let v = input.vault;
    if !v.folder_allowed(input.folder) {
        return Err(VkError::FolderNotAllowed(input.folder.into()));
    }
    let path = unique_note_path(v, input.folder, input.title);
    let today = today();
    let mut fm = vec![
        ("title".to_string(), input.title.replace(['\n', '\r'], " ")),
        ("type".to_string(), input.note_type.to_string()),
        ("tags".to_string(), tags_value(input.tags, input.note_type)),
    ];
    if !input.source.trim().is_empty() {
        fm.push(("source".to_string(), format!("[[{}]]", input.source.trim())));
    }
    fm.extend([("created".to_string(), today.clone()), ("updated".to_string(), today), ("vk_job".to_string(), input.job_id.to_string())]);
    if !input.summary.trim().is_empty() {
        fm.push(("summary".to_string(), input.summary.trim().to_string()));
    }
    let title_line = format!("# {}", input.title.replace(['\n', '\r'], " "));
    let body = input.body.trim();
    let body = if body.starts_with("# ") { body.to_string() } else { format!("{title_line}\n\n{body}") };
    let mut ops = vec![WriteOp::CreateNote { path: path.clone(), frontmatter: fm, body }];
    // Liens : uniquement vers des notes qui existent (pas de lien fantôme proposé par le LLM).
    let existing = v.iter_notes();
    for (target, label) in input.links {
        let t = target.trim().trim_end_matches(".md");
        if existing.iter().any(|n| n == t) {
            ops.push(WriteOp::AddLink { from: path.clone(), to: t.to_string(), label: label.clone() });
        }
    }
    let base = vec![(path.clone(), v.fingerprint(&path)?)];
    Ok(WritePlan {
        job_id: input.job_id.into(),
        vault: v.id.clone(),
        ops,
        confidence: input.confidence.clamp(0.0, 1.0),
        rationale: input.rationale.chars().take(400).collect(),
        provider_usage: input.usage,
        base,
    })
}

/// Plan issu d'une sortie LLM **déjà validée** (`DistillOutput::validate`).
pub fn from_distill(job_id: &str, vault: &Vault, out: &DistillOutput, source: &str, usage: Vec<Usage>) -> VkResult<WritePlan> {
    out.validate(vault.allowed_folders())?;
    let links: Vec<(String, String)> = out.links.iter().map(|l| (l.target.clone(), l.label.clone())).collect();
    build(PlanInput {
        job_id,
        vault,
        folder: &out.folder,
        title: &out.title,
        note_type: &out.note_type,
        tags: &out.tags,
        summary: &out.summary,
        body: &out.body,
        source,
        links: &links,
        confidence: out.confidence,
        rationale: &out.rationale,
        usage,
    })
}

/// Rafraîchit `base` (après une replanification suite à un conflit).
pub fn rebase(plan: &mut WritePlan, vault: &Vault) -> VkResult<()> {
    rebase_preserving(plan, &[], vault)
}

/// Rafraîchit `base` pour les nouveaux chemins d'un plan édité tout en conservant
/// les empreintes `orig_base` des notes déjà visées (détecte les conflits externes).
pub fn rebase_preserving(plan: &mut WritePlan, orig_base: &[(String, Option<String>)], vault: &Vault) -> VkResult<()> {
    let mut base = vec![];
    for op in &plan.ops {
        let p = Vault::note_rel(op.target());
        if !base.iter().any(|(b, _)| b == &p) {
            let fp = match orig_base.iter().find(|(b, _)| Vault::note_rel(b) == p) {
                Some((_, existing)) => existing.clone(),
                None => vault.fingerprint(&p)?,
            };
            base.push((p, fp));
        }
    }
    plan.base = base;
    Ok(())
}

/// Redirige toutes les opérations du plan vers l'inbox (« envoyer en Inbox » en revue) :
/// aucune note métier existante hors `inbox_dir` n'est modifiée.
pub fn redirect_to_inbox(plan: &mut WritePlan, vault: &Vault) -> VkResult<()> {
    let day = today();
    let inbox_fm = |title: &str, job_id: &str| {
        vec![
            ("title".to_string(), title.to_string()),
            ("type".to_string(), "note".to_string()),
            ("tags".to_string(), "[inbox]".to_string()),
            ("created".to_string(), day.clone()),
            ("updated".to_string(), day.clone()),
            ("vk_job".to_string(), job_id.to_string()),
        ]
    };
    let mut next_ops = Vec::with_capacity(plan.ops.len());
    for op in plan.ops.drain(..) {
        match op {
            WriteOp::CreateNote { path, frontmatter, body } => {
                let stem = path.rsplit('/').next().unwrap_or("note.md").trim_end_matches(".md");
                let inbox_path = unique_note_path(vault, &vault.inbox_dir, stem);
                next_ops.push(WriteOp::CreateNote { path: inbox_path, frontmatter, body });
            }
            WriteOp::AppendSection { path, heading, body } => {
                let stem = path.rsplit('/').next().unwrap_or("note.md").trim_end_matches(".md");
                let inbox_path = unique_note_path(vault, &vault.inbox_dir, stem);
                let title = stem.replace('-', " ");
                next_ops.push(WriteOp::CreateNote {
                    path: inbox_path,
                    frontmatter: inbox_fm(&title, &plan.job_id),
                    body: format!("# {title}\n\n## {heading}\n\n{body}"),
                });
            }
            WriteOp::AppendBullet { path, section, bullet } => {
                let stem = path.rsplit('/').next().unwrap_or("note.md").trim_end_matches(".md");
                let inbox_path = unique_note_path(vault, &vault.inbox_dir, stem);
                let title = stem.replace('-', " ");
                let body = if section.trim().is_empty() {
                    format!("# {title}\n\n- {bullet}")
                } else {
                    format!("# {title}\n\n## {section}\n\n- {bullet}")
                };
                next_ops.push(WriteOp::CreateNote { path: inbox_path, frontmatter: inbox_fm(&title, &plan.job_id), body });
            }
            WriteOp::MoveToInbox { path, reason } => next_ops.push(WriteOp::MoveToInbox { path, reason }),
            WriteOp::AddLink { .. } => {}
        }
    }
    plan.ops = next_ops;
    rebase(plan, vault)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vk_types::DistillLink;

    fn vault() -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("v");
        std::fs::create_dir_all(root.join("01-Cours")).unwrap();
        #[allow(clippy::disallowed_methods)]
        std::fs::write(root.join("01-Cours/Existante.md"), "# E\n").unwrap();
        let v = Vault::open("main", &root, vec!["01-Cours".into()], "00-Inbox", "99-Archives", &d.path().join("l")).unwrap();
        (d, v)
    }

    fn out() -> DistillOutput {
        DistillOutput {
            title: "Algèbre : groupes".into(),
            folder: "01-Cours".into(),
            note_type: "fiche".into(),
            tags: vec!["maths".into(), "algebre".into()],
            summary: "Résumé".into(),
            body: "Contenu".into(),
            links: vec![
                DistillLink { target: "01-Cours/Existante".into(), label: "E".into() },
                DistillLink { target: "01-Cours/Fantome".into(), label: "F".into() },
            ],
            confidence: 0.9,
            rationale: "cours".into(),
        }
    }

    #[test]
    fn plan_from_distill_applies_cleanly() {
        let (_d, v) = vault();
        let p = from_distill("j1", &v, &out(), "99-Archives/2026/11/abc-x.pdf", vec![]).unwrap();
        assert_eq!(p.ops.len(), 2, "lien fantôme filtré");
        assert_eq!(p.ops[0].target(), "01-Cours/Algèbre groupes.md");
        v.apply(&p, "2026-11-20").unwrap();
        let t = v.read("01-Cours/Algèbre groupes.md").unwrap().unwrap();
        assert!(t.contains("tags: [maths, algebre]"));
        assert!(t.contains("source: \"[[99-Archives/2026/11/abc-x.pdf]]\""));
        assert!(t.contains("# Algèbre : groupes\n\nContenu"));
        assert!(t.contains("[[01-Cours/Existante|E]]"));
    }

    #[test]
    fn invalid_llm_output_never_planned() {
        let (_d, v) = vault();
        let mut o = out();
        o.folder = "Hors-liste".into();
        assert!(from_distill("j", &v, &o, "s", vec![]).is_err());
    }

    #[test]
    fn unique_paths_and_inbox_redirect() {
        let (_d, v) = vault();
        assert_eq!(unique_note_path(&v, "01-Cours", "Existante"), "01-Cours/Existante 2.md");
        let mut p = from_distill("j", &v, &out(), "s", vec![]).unwrap();
        redirect_to_inbox(&mut p, &v).unwrap();
        assert_eq!(p.ops.len(), 1);
        assert!(p.ops[0].target().starts_with("00-Inbox/"));
        v.apply(&p, "2026-11-20").unwrap();
    }
}
