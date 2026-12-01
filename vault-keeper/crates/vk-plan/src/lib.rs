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

use std::collections::{BTreeMap, BTreeSet};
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

fn strip_md(path: &str) -> &str {
    if path.len() >= 3 && path[path.len() - 3..].eq_ignore_ascii_case(".md") {
        &path[..path.len() - 3]
    } else {
        path
    }
}

/// Chemin de note unique dans le dossier, en réservant aussi les chemins déjà
/// attribués dans le même plan.
fn unique_in_plan(vault: &Vault, folder: &str, title: &str, taken: &[String]) -> String {
    let slug = slugify(title, 80);
    let mut rel = format!("{folder}/{slug}.md");
    let mut i = 2;
    while vault.exists(&rel) || taken.contains(&rel) {
        rel = format!("{folder}/{slug} {i}.md");
        i += 1;
    }
    rel
}

/// Réécrit en une passe les wikiliens internes (`[[ancien]]`, `[[ancien|label]]`,
/// `[[ancien#ancre|label]]`) selon `remap_no_md`.
fn rewrite_wikilinks(text: &str, remap_no_md: &BTreeMap<String, String>) -> String {
    if remap_no_md.is_empty() || !text.contains("[[") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("[[") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("]]") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after_open[..close];
        if inner.contains("[[") || inner.contains('\n') || inner.contains('\r') {
            out.push_str("[[");
            rest = after_open;
            continue;
        }
        let (target_and_anchor, pipe_rest) = match inner.find('|') {
            Some(i) => (&inner[..i], &inner[i..]),
            None => (inner, ""),
        };
        let (raw_target, anchor) = match target_and_anchor.find('#') {
            Some(i) => (&target_and_anchor[..i], &target_and_anchor[i..]),
            None => (target_and_anchor, ""),
        };
        let normalized_target = raw_target.trim().replace('\\', "/");
        let lookup = strip_md(&normalized_target);
        if let Some(new_target) = remap_no_md.get(lookup) {
            out.push_str("[[");
            out.push_str(new_target);
            out.push_str(anchor);
            out.push_str(pipe_rest);
            out.push_str("]]");
        } else {
            out.push_str("[[");
            out.push_str(inner);
            out.push_str("]]");
        }
        rest = &after_open[close + 2..];
    }
    out.push_str(rest);
    out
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

    // Passe 1 : réserver un chemin unique en Inbox pour chaque cible distincte du plan.
    let mut remap: BTreeMap<String, String> = BTreeMap::new();
    let mut taken: Vec<String> = Vec::new();
    for op in &plan.ops {
        let orig = match op {
            WriteOp::CreateNote { path, .. } | WriteOp::AppendSection { path, .. } | WriteOp::AppendBullet { path, .. } => path,
            WriteOp::AddLink { .. } | WriteOp::MoveToInbox { .. } => continue,
        };
        let key = Vault::note_rel(orig);
        if remap.contains_key(&key) {
            continue;
        }
        let stem = strip_md(key.rsplit('/').next().unwrap_or("note.md"));
        let inbox_path = unique_in_plan(vault, &vault.inbox_dir, stem, &taken);
        taken.push(inbox_path.clone());
        remap.insert(key, inbox_path);
    }
    let remap_no_md: BTreeMap<String, String> =
        remap.iter().map(|(old, new)| (strip_md(old).to_string(), strip_md(new).to_string())).collect();

    // Passe 2 : fusionner les opérations ciblant une même note déjà créée et réécrire
    // les wikiliens internes pour qu'ils pointent vers les notes créées en Inbox.
    let mut created_targets: BTreeSet<String> = BTreeSet::new();
    let mut next_ops = Vec::with_capacity(plan.ops.len());
    for op in plan.ops.drain(..) {
        match op {
            WriteOp::CreateNote { path, frontmatter, body } => {
                let key = Vault::note_rel(&path);
                let inbox_path = remap[&key].clone();
                let body = rewrite_wikilinks(&body, &remap_no_md);
                created_targets.insert(inbox_path.clone());
                next_ops.push(WriteOp::CreateNote { path: inbox_path, frontmatter, body });
            }
            WriteOp::AppendSection { path, heading, body } => {
                let key = Vault::note_rel(&path);
                let inbox_path = remap[&key].clone();
                let body = rewrite_wikilinks(&body, &remap_no_md);
                if created_targets.contains(&inbox_path) {
                    next_ops.push(WriteOp::AppendSection { path: inbox_path, heading, body });
                } else {
                    let stem = strip_md(key.rsplit('/').next().unwrap_or("note.md"));
                    let title = stem.replace('-', " ");
                    created_targets.insert(inbox_path.clone());
                    next_ops.push(WriteOp::CreateNote {
                        path: inbox_path,
                        frontmatter: inbox_fm(&title, &plan.job_id),
                        body: format!("# {title}\n\n## {heading}\n\n{body}"),
                    });
                }
            }
            WriteOp::AppendBullet { path, section, bullet } => {
                let key = Vault::note_rel(&path);
                let inbox_path = remap[&key].clone();
                let bullet = rewrite_wikilinks(&bullet, &remap_no_md);
                if created_targets.contains(&inbox_path) {
                    next_ops.push(WriteOp::AppendBullet { path: inbox_path, section, bullet });
                } else {
                    let stem = strip_md(key.rsplit('/').next().unwrap_or("note.md"));
                    let title = stem.replace('-', " ");
                    let body = if section.trim().is_empty() {
                        format!("# {title}\n\n- {bullet}")
                    } else {
                        format!("# {title}\n\n## {section}\n\n- {bullet}")
                    };
                    created_targets.insert(inbox_path.clone());
                    next_ops.push(WriteOp::CreateNote { path: inbox_path, frontmatter: inbox_fm(&title, &plan.job_id), body });
                }
            }
            WriteOp::MoveToInbox { path, reason } => next_ops.push(WriteOp::MoveToInbox { path, reason }),
            WriteOp::AddLink { from, to, label } => {
                let from_key = Vault::note_rel(&from);
                if let Some(new_from) = remap.get(&from_key) {
                    let to_norm = strip_md(to.trim());
                    let new_to = remap_no_md.get(&to_norm.replace('\\', "/")).cloned().unwrap_or_else(|| to_norm.to_string());
                    next_ops.push(WriteOp::AddLink { from: new_from.clone(), to: new_to, label });
                }
            }
        }
    }
    plan.ops = next_ops;
    rebase(plan, vault)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::actions::{split, tasks, Common};
    use vk_types::actions::{AtomicNote, SplitOutput, TaskItem, TasksOutput};
    use vk_types::DistillLink;

    fn vault() -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("v");
        std::fs::create_dir_all(root.join("01-Cours")).unwrap();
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
        assert_eq!(p.ops.len(), 2, "CreateNote + AddLink sur la note redirigée");
        assert!(p.ops.iter().all(|o| o.target().starts_with("00-Inbox/")));
        v.apply(&p, "2026-11-20").unwrap();
        let note = v.read(p.ops[0].target()).unwrap().unwrap();
        assert!(note.contains("[[01-Cours/Existante|E]]"), "lien vers note existante conservé");
        assert_eq!(v.read("01-Cours/Existante.md").unwrap().unwrap(), "# E\n", "note existante intacte");
    }

    #[test]
    fn redirect_tasks_on_empty_vault_merges_ops_and_applies() {
        let (_d, v) = vault();
        let c = Common { job_id: "j-tasks", vault: &v, source: "99-Archives/2026/11/todo.md", today: "2026-11-21", usage: vec![] };
        let llm = TasksOutput {
            tasks: vec![
                TaskItem { text: "Réserver la salle".into(), due: Some("2026-12-01".into()) },
                TaskItem { text: "Envoyer le rapport".into(), due: None },
            ],
        };
        let mut plan = tasks(&c, "00-Inbox/Tâches.md", vec!["Appeler Paul".into()], Some(&llm)).unwrap();
        redirect_to_inbox(&mut plan, &v).unwrap();
        assert_eq!(plan.ops.len(), 2);
        assert!(matches!(plan.ops[0], WriteOp::CreateNote { .. }));
        assert!(matches!(plan.ops[1], WriteOp::AppendSection { .. }));
        assert_eq!(plan.ops[0].target(), plan.ops[1].target());
        assert!(plan.ops[0].target().starts_with("00-Inbox/"));

        v.preview(&plan, "2026-11-21").unwrap();
        v.apply(&plan, "2026-11-21").unwrap();

        let created = v.read(plan.ops[0].target()).unwrap().unwrap();
        assert!(created.contains("- [ ] Appeler Paul"), "{created}");
        assert!(created.contains("- [ ] Réserver la salle 📅 2026-12-01"), "{created}");
        assert!(created.contains("- [ ] Envoyer le rapport"), "{created}");
    }

    #[test]
    fn redirect_split_rewrites_moc_and_backlinks_without_collision() {
        let (d, v) = vault();
        // Une note homonyme existe déjà en Inbox pour tester la réservation intra-plan.
        std::fs::create_dir_all(d.path().join("v/00-Inbox")).unwrap();
        std::fs::write(d.path().join("v/00-Inbox/Ouvert.md"), "# Ancienne note Inbox\n").unwrap();

        let c = Common { job_id: "j-split", vault: &v, source: "99-Archives/2026/11/topo.pdf", today: "2026-11-21", usage: vec![] };
        let split_out = SplitOutput {
            folder: "01-Cours".into(),
            moc_title: "Topologie".into(),
            tags: vec!["maths".into()],
            notes: vec![
                AtomicNote { title: "Ouvert".into(), tags: vec!["topo".into()], body: "Définition d'un ouvert.".into() },
                AtomicNote { title: "Fermé".into(), tags: vec!["topo".into()], body: "Complémentaire d'un ouvert.".into() },
                AtomicNote { title: "Ouvert".into(), tags: vec!["topo".into()], body: "Doublon de titre.".into() },
            ],
            confidence: 0.9,
            rationale: "découpage".into(),
        };
        let mut plan = split(&c, &split_out).unwrap();
        redirect_to_inbox(&mut plan, &v).unwrap();
        assert!(plan.ops.iter().all(|o| o.target().starts_with("00-Inbox/")));

        v.preview(&plan, "2026-11-21").unwrap();
        v.apply(&plan, "2026-11-21").unwrap();

        let created_paths: Vec<String> = plan
            .ops
            .iter()
            .filter_map(|op| match op {
                WriteOp::CreateNote { path, .. } => Some(path.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(created_paths.len(), 4);
        let unique: BTreeSet<&String> = created_paths.iter().collect();
        assert_eq!(unique.len(), 4, "chemins distincts sans collision : {created_paths:?}");

        let moc_path = &created_paths[3];
        let moc_no_md = strip_md(moc_path);
        let moc_text = v.read(moc_path).unwrap().unwrap();
        assert!(!moc_text.contains("[[01-Cours/"), "aucun lien restant vers 01-Cours : {moc_text}");
        for atomic_path in &created_paths[..3] {
            let atomic_no_md = strip_md(atomic_path);
            assert!(moc_text.contains(&format!("[[{atomic_no_md}|")), "MOC sans lien vers {atomic_no_md} :\n{moc_text}");
            let atomic_text = v.read(atomic_path).unwrap().unwrap();
            assert!(
                atomic_text.contains(&format!("[[{moc_no_md}|Topologie]]")),
                "note atomique {atomic_path} sans lien retour vers {moc_no_md} :\n{atomic_text}"
            );
        }
        // La note préexistante en Inbox n'a pas été écrasée.
        assert_eq!(v.read("00-Inbox/Ouvert.md").unwrap().unwrap(), "# Ancienne note Inbox\n");
    }

    #[test]
    fn redirect_multiple_appends_to_same_external_note_and_drops_orphan_add_link() {
        let (_d, v) = vault();
        let mut plan = WritePlan {
            job_id: "j-mix".into(),
            vault: v.id.clone(),
            ops: vec![
                WriteOp::AppendBullet {
                    path: "01-Cours/Existante.md".into(),
                    section: "Notes".into(),
                    bullet: "Première décision validée".into(),
                },
                WriteOp::AppendBullet {
                    path: "01-Cours/Existante".into(),
                    section: "Notes".into(),
                    bullet: "Action de suivi planifiée".into(),
                },
                WriteOp::AddLink { from: "01-Cours/Autre".into(), to: "01-Cours/Existante".into(), label: "E".into() },
            ],
            confidence: 0.8,
            rationale: "test".into(),
            provider_usage: vec![],
            base: vec![],
        };
        redirect_to_inbox(&mut plan, &v).unwrap();
        assert_eq!(plan.ops.len(), 2, "AddLink dont `from` n'est pas remappé est ignoré");
        assert!(matches!(plan.ops[0], WriteOp::CreateNote { .. }));
        assert!(matches!(plan.ops[1], WriteOp::AppendBullet { .. }));
        assert_eq!(plan.ops[0].target(), plan.ops[1].target());
        v.apply(&plan, "2026-11-21").unwrap();
        let txt = v.read(plan.ops[0].target()).unwrap().unwrap();
        assert!(txt.contains("Première décision validée") && txt.contains("Action de suivi planifiée"), "{txt}");
        assert_eq!(v.read("01-Cours/Existante.md").unwrap().unwrap(), "# E\n");
    }
}
