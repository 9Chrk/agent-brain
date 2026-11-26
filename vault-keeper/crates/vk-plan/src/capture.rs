//! Capture de sessions : [`CaptureOutput`] **validé** → `WritePlan` (un par coffre).
//!
//! Mapping déterministe (port de `kb/worker.py` `apply_fact` / `apply_recap`) :
//! tous les chemins sont construits ici à partir de titres slugifiés et de la
//! configuration ; le LLM ne choisit jamais un chemin.
//!
//! Amélioration par rapport à kb : les faits `hypothesis` ne sont plus jetés,
//! ils sont consignés dans `<inbox>/a-valider` (section « À valider ») du coffre
//! de mémoire pour relecture humaine.

use crate::{rebase, unique_note_path};
use std::collections::BTreeSet;
use vk_config::CaptureCfg;
use vk_types::{CaptureOutput, CapturedFact, FactKind, FactStatus, Usage, VkResult, WriteOp, WritePlan};
use vk_vault::{
    render::{is_locked, slugify},
    Vault,
};

/// Confiance des plans de capture (extraction déterministe d'une sortie validée).
pub const CAPTURE_CONFIDENCE: f32 = 0.9;

pub struct CaptureCtx<'a> {
    pub job_id: &'a str,
    pub cfg: &'a CaptureCfg,
    /// Coffre de mémoire des agents.
    pub memory: &'a Vault,
    /// Coffre des préférences (peut être le même id que `memory`, ou absent).
    pub prefs: Option<&'a Vault>,
    /// Projet détecté (chaîne vide = éphémère : pas de fiche projet).
    pub project: &'a str,
    pub session_id: &'a str,
    /// `YYYY-MM-DD`.
    pub date: &'a str,
    pub usage: Vec<Usage>,
}

/// Opérations d'un coffre, avec suivi des notes créées dans ce plan.
struct Builder<'a> {
    vault: &'a Vault,
    ops: Vec<WriteOp>,
    created: BTreeSet<String>,
    /// Notes existantes verrouillées (`vk_lock` / `kb_lock`) : ajouts sautés à la planification.
    skipped: BTreeSet<String>,
}

impl<'a> Builder<'a> {
    fn new(vault: &'a Vault) -> Self {
        Self { vault, ops: vec![], created: BTreeSet::new(), skipped: BTreeSet::new() }
    }
    /// Cible existante et verrouillée ? (`vk-vault` refuserait tout le plan : on saute l'opération.)
    fn locked(&mut self, rel: &str) -> bool {
        if self.created.contains(rel) {
            return false;
        }
        let locked = self.vault.read(rel).ok().flatten().is_some_and(|c| is_locked(&c));
        if locked {
            self.skipped.insert(format!("{}:{rel}", self.vault.id));
        }
        locked
    }
    fn exists(&self, rel: &str) -> bool {
        let r = Vault::note_rel(rel);
        self.created.contains(&r) || self.vault.exists(&r)
    }
    fn create(&mut self, path: &str, frontmatter: Vec<(String, String)>, body: String) {
        self.created.insert(Vault::note_rel(path));
        self.ops.push(WriteOp::CreateNote { path: Vault::note_rel(path), frontmatter, body });
    }
    fn section(&mut self, path: &str, heading: String, body: String) {
        let path = Vault::note_rel(path);
        if !self.locked(&path) {
            self.ops.push(WriteOp::AppendSection { path, heading, body });
        }
    }
    fn bullet(&mut self, path: &str, section: &str, bullet: String) {
        let path = Vault::note_rel(path);
        if !self.locked(&path) {
            self.ops.push(WriteOp::AppendBullet { path, section: section.into(), bullet });
        }
    }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Étiquette de lien : sans `|`, `[`, `]`.
fn label(s: &str) -> String {
    one_line(&s.replace(['|', '[', ']'], " "))
}

fn tag_of(s: &str) -> String {
    let t: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    t.trim_matches('-').to_string()
}

fn tags(base: &[&str], project: &str) -> String {
    let mut t: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    let p = tag_of(project);
    if !p.is_empty() {
        t.push(p);
    }
    t.push("auto-capture".into());
    format!("[{}]", t.join(", "))
}

fn fm(title: &str, ty: &str, tags: String, source: &str, date: &str, job: &str) -> Vec<(String, String)> {
    vec![
        ("title".into(), one_line(title)),
        ("type".into(), ty.into()),
        ("tags".into(), tags),
        ("source".into(), source.into()),
        ("created".into(), date.into()),
        ("updated".into(), date.into()),
        ("vk_job".into(), job.into()),
    ]
}

fn refs_md(f: &CapturedFact, source: &str) -> String {
    if f.source_refs.is_empty() {
        format!("- {source}")
    } else {
        f.source_refs.iter().map(|r| format!("- {}", one_line(r))).collect::<Vec<_>>().join("\n")
    }
}

/// Fiche projet existante (`lic-booking` ↔ `LIC Booking.md`), sinon `None`.
fn find_project_note(vault: &Vault, dir: &str, project: &str) -> Option<String> {
    let norm = |s: &str| -> String {
        let l: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        l.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
    };
    let want = norm(project);
    let prefix = format!("{dir}/");
    vault
        .iter_notes()
        .into_iter()
        .find(|n| n.strip_prefix(&prefix).is_some_and(|r| !r.contains('/') && norm(r) == want))
        .map(|n| format!("{n}.md"))
}

/// Un plan par coffre touché (mémoire d'abord, puis préférences si distinct). Vide si rien à écrire.
pub fn plans_from_capture(out: &CaptureOutput, ctx: &CaptureCtx<'_>) -> VkResult<Vec<WritePlan>> {
    plans_from_capture_report(out, ctx).map(|(plans, _)| plans)
}

/// Comme [`plans_from_capture`], avec la liste des notes verrouillées sautées (`coffre:chemin`).
pub fn plans_from_capture_report(out: &CaptureOutput, ctx: &CaptureCtx<'_>) -> VkResult<(Vec<WritePlan>, Vec<String>)> {
    out.validate()?;
    let cfg = ctx.cfg;
    let source = format!(
        "session {} · {}",
        ctx.session_id.chars().take(8).collect::<String>(),
        if ctx.project.is_empty() { "sans projet" } else { ctx.project }
    );
    let mut mem = Builder::new(ctx.memory);
    // Préférences : même coffre que la mémoire → mêmes opérations (un seul plan).
    let same_vault = ctx.prefs.is_none_or(|p| p.id == ctx.memory.id);
    let mut prefs = ctx.prefs.filter(|p| p.id != ctx.memory.id).map(Builder::new);
    let mut project_note: Option<String> = None;
    let mut project_resolved = false;

    for f in &out.facts {
        if f.status != FactStatus::Confirmed {
            // Hypothèse : à valider par l'humain plutôt que jetée.
            let inbox = ctx.memory.inbox_dir.clone();
            let path = format!("{inbox}/a-valider");
            if !mem.exists(&path) {
                mem.create(
                    &path,
                    fm("À valider", "a-valider", tags(&["a-valider"], ""), &source, ctx.date, ctx.job_id),
                    "# À valider\n\nFaits capturés mais non vérifiés : à confirmer ou supprimer.\n\n## À valider\n".into(),
                );
            }
            let kind = f.kind.as_str();
            mem.bullet(&path, "À valider", format!("`{kind}` **{}** : {} ({source})", one_line(&f.title), one_line(&f.content)));
            continue;
        }
        let title = one_line(&f.title);
        match f.kind {
            FactKind::ResolvedBug | FactKind::ArchitectureDecision => {
                let bug = f.kind == FactKind::ResolvedBug;
                let dir = if bug { &cfg.runbooks_dir } else { &cfg.architecture_dir };
                let rel = format!("{dir}/{}", slugify(&title, 60));
                if !ctx.memory.folder_allowed(&rel) {
                    continue;
                }
                let body_md = if bug {
                    format!(
                        "## Symptômes & Problème\n{title}\n\n## Cause & Solution\n{}\n\n{}## Preuves & Références\n{}",
                        f.content.trim(),
                        if f.rationale.trim().is_empty() { String::new() } else { format!("## Justification\n{}\n\n", f.rationale.trim()) },
                        refs_md(f, &source)
                    )
                } else {
                    format!(
                        "## Contexte\n{}\n\n## Décision\n{}\n\n## Validation & Références\n{}",
                        if f.rationale.trim().is_empty() { &title } else { f.rationale.trim() },
                        f.content.trim(),
                        refs_md(f, &source)
                    )
                };
                if mem.exists(&rel) {
                    mem.section(&rel, format!("{} — {}", if bug { "Mise à jour" } else { "Complément" }, ctx.date), body_md);
                } else {
                    let (ty, base_tag) = if bug { ("runbook", "runbook") } else { ("note", "architecture") };
                    mem.create(
                        &rel,
                        fm(&title, ty, tags(&[base_tag], ctx.project), &source, ctx.date, ctx.job_id),
                        format!("# {title}\n\n{body_md}"),
                    );
                    let index = &cfg.index_note;
                    if ctx.memory.exists(&Vault::note_rel(index)) {
                        let (sec, what) =
                            if bug { ("Runbooks récents", "Bug résolu") } else { ("Décisions d'architecture", "Décision") };
                        mem.bullet(index, sec, format!("[[{rel}|{}]] — {what}", label(&title)));
                    }
                }
            }
            FactKind::TechnicalConstraint | FactKind::BusinessRule | FactKind::ProjectMilestone | FactKind::OpenTask => {
                if ctx.project.is_empty() {
                    continue; // dossier jetable : pas de fiche projet poubelle
                }
                if !project_resolved {
                    project_resolved = true;
                    let dir = &cfg.projects_dir;
                    project_note = find_project_note(ctx.memory, dir, ctx.project).or_else(|| {
                        let rel = format!("{dir}/{}.md", slugify(ctx.project, 60));
                        ctx.memory.folder_allowed(&rel).then_some(rel)
                    });
                    if let Some(p) = &project_note {
                        if !mem.exists(p) {
                            mem.create(
                                p,
                                fm(ctx.project, "projet", tags(&["projet"], ctx.project).replace(", auto-capture", ""), &source, ctx.date, ctx.job_id),
                                format!(
                                    "# {}\n\n> Fiche de suivi du projet `{}`.\n\n## Contraintes & Règles\n\n## Jalons\n\n## Tâches ouvertes\n",
                                    one_line(ctx.project),
                                    one_line(ctx.project)
                                ),
                            );
                        }
                    }
                }
                let Some(p) = &project_note else { continue };
                let sec = match f.kind {
                    FactKind::ProjectMilestone => "Jalons",
                    FactKind::OpenTask => "Tâches ouvertes",
                    _ => "Contraintes & Règles",
                };
                mem.bullet(p, sec, format!("**{title}** : {}", one_line(&f.content)));
            }
            FactKind::UserPreference => {
                let Some(pv) = ctx.prefs else { continue };
                let note = &cfg.prefs_note;
                if !pv.exists(&Vault::note_rel(note)) {
                    continue; // jamais de création d'un profil perso à la volée
                }
                let b = if same_vault {
                    &mut mem
                } else if let Some(b) = prefs.as_mut() {
                    b
                } else {
                    continue;
                };
                b.bullet(note, "Préférences techniques (auto)", format!("**{title}** : {}", one_line(&f.content)));
            }
        }
    }

    if let Some(r) = &out.recap {
        let title = one_line(&r.title);
        let month = ctx.date.chars().take(7).collect::<String>();
        let folder = format!("{}/{month}", cfg.sessions_dir);
        if ctx.memory.folder_allowed(&folder) {
            let rel = unique_note_path(ctx.memory, &folder, &format!("{}-{}", ctx.date, slugify(&title, 50)));
            let mut body = format!("# {title}\n\n## Résumé\n{}\n", r.summary.trim());
            if !r.decisions.is_empty() {
                body += &format!(
                    "\n## Décisions prises\n{}\n",
                    r.decisions.iter().map(|d| format!("- {}", one_line(d))).collect::<Vec<_>>().join("\n")
                );
            }
            if !r.next_steps.is_empty() {
                body += &format!(
                    "\n## Prochaines étapes\n{}\n",
                    r.next_steps.iter().map(|d| format!("- [ ] {}", one_line(d))).collect::<Vec<_>>().join("\n")
                );
            }
            mem.create(&rel, fm(&title, "session", tags(&["session"], ctx.project), &source, ctx.date, ctx.job_id), body);
            // Lien dans la fiche projet (existante ou créée par ce plan), comme kb.
            if !ctx.project.is_empty() {
                let pn = project_note.clone().or_else(|| find_project_note(ctx.memory, &cfg.projects_dir, ctx.project));
                if let Some(p) = pn.filter(|p| mem.exists(p)) {
                    mem.bullet(&p, "Sessions récentes", format!("[[{}|{}]]", rel.trim_end_matches(".md"), label(&title)));
                }
            }
        }
    }

    // L'usage LLM n'est rattaché qu'au premier plan (pas de double comptage).
    let mut plans = vec![];
    let mut push = |b: Builder<'_>| -> VkResult<()> {
        if b.ops.is_empty() {
            return Ok(());
        }
        let mut plan = WritePlan {
            job_id: ctx.job_id.into(),
            vault: b.vault.id.clone(),
            ops: b.ops,
            confidence: CAPTURE_CONFIDENCE,
            rationale: format!("Capture de {source}"),
            provider_usage: if plans.is_empty() { ctx.usage.clone() } else { vec![] },
            base: vec![],
        };
        rebase(&mut plan, b.vault)?;
        plans.push(plan);
        Ok(())
    };
    let mut skipped: Vec<String> = mem.skipped.iter().cloned().collect();
    push(mem)?;
    if let Some(p) = prefs {
        skipped.extend(p.skipped.iter().cloned());
        push(p)?;
    }
    Ok((plans, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vk_types::SessionRecap;

    fn mk(d: &std::path::Path, id: &str, notes: &[(&str, &str)]) -> Vault {
        let root = d.join(id);
        for dir in ["00-Inbox", "00-Index", "01-Projets", "02-Architecture", "03-Debug-Runbooks", "03-Ressources", "05-Sessions"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for (rel, text) in notes {
            #[allow(clippy::disallowed_methods)]
            std::fs::write(root.join(rel), text).unwrap();
        }
        let allowed =
            ["00-Index", "01-Projets", "02-Architecture", "03-Debug-Runbooks", "03-Ressources", "05-Sessions"].map(String::from).to_vec();
        Vault::open(id, &root, allowed, "00-Inbox", "99-Archives", &d.join("lock")).unwrap()
    }

    fn fact(kind: FactKind, status: FactStatus, title: &str) -> CapturedFact {
        CapturedFact {
            kind,
            status,
            title: title.into(),
            content: "contenu utile".into(),
            rationale: "pourquoi".into(),
            source_refs: vec!["git commit abc".into()],
        }
    }

    fn ctx<'a>(cfg: &'a CaptureCfg, m: &'a Vault, p: Option<&'a Vault>, project: &'a str) -> CaptureCtx<'a> {
        CaptureCtx { job_id: "j1", cfg, memory: m, prefs: p, project, session_id: "abcdef123456", date: "2026-11-21", usage: vec![] }
    }

    fn out() -> CaptureOutput {
        CaptureOutput {
            facts: vec![
                fact(FactKind::ResolvedBug, FactStatus::Confirmed, "Fuite du worker"),
                fact(FactKind::ArchitectureDecision, FactStatus::Confirmed, "File SQLite"),
                fact(FactKind::OpenTask, FactStatus::Confirmed, "Écrire la doc"),
                fact(FactKind::TechnicalConstraint, FactStatus::Confirmed, "Pas de réseau"),
                fact(FactKind::UserPreference, FactStatus::Confirmed, "Commits courts"),
                fact(FactKind::ResolvedBug, FactStatus::Hypothesis, "Peut-être un deadlock"),
            ],
            recap: Some(SessionRecap {
                title: "Debug du worker".into(),
                summary: "Résumé".into(),
                decisions: vec!["d1".into()],
                next_steps: vec!["n1".into()],
            }),
        }
    }

    #[test]
    fn full_mapping_applies_cleanly() {
        let d = tempfile::tempdir().unwrap();
        let idx = "---\ntitle: MEMORY\n---\n# MEMORY\n\n## Runbooks récents\n\n## Décisions d'architecture\n";
        let m = mk(d.path(), "AgentMemory", &[("00-Index/MEMORY.md", idx)]);
        let p = mk(d.path(), "PersonalVault", &[("03-Ressources/profil-et-preferences.md", "# Profil\n")]);
        let cfg = CaptureCfg::default();
        let plans = plans_from_capture(&out(), &ctx(&cfg, &m, Some(&p), "mon-projet")).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!((plans[0].vault.as_str(), plans[1].vault.as_str()), ("AgentMemory", "PersonalVault"));
        assert!((plans[0].confidence - 0.9).abs() < 1e-6);
        m.apply(&plans[0], "2026-11-21").unwrap();
        p.apply(&plans[1], "2026-11-21").unwrap();
        let rb = m.read("03-Debug-Runbooks/Fuite du worker.md").unwrap().unwrap();
        assert!(rb.contains("type: runbook") && rb.contains("## Cause & Solution\ncontenu utile") && rb.contains("- git commit abc"));
        assert!(m.read("02-Architecture/File SQLite.md").unwrap().unwrap().contains("## Décision\ncontenu utile"));
        let index = m.read("00-Index/MEMORY.md").unwrap().unwrap();
        assert!(
            index.contains("[[03-Debug-Runbooks/Fuite du worker|Fuite du worker]]")
                && index.contains("[[02-Architecture/File SQLite|File SQLite]]")
        );
        let proj = m.read("01-Projets/mon-projet.md").unwrap().unwrap();
        assert!(proj.contains("**Écrire la doc**") && proj.contains("**Pas de réseau**") && proj.contains("## Sessions récentes"));
        assert!(proj.contains("[[05-Sessions/2026-11/2026-11-21-Debug du worker|Debug du worker]]"));
        assert!(m.read("05-Sessions/2026-11/2026-11-21-Debug du worker.md").unwrap().unwrap().contains("- [ ] n1"));
        let av = m.read("00-Inbox/a-valider.md").unwrap().unwrap();
        assert!(av.contains("Peut-être un deadlock") && av.contains("## À valider"));
        assert!(p.read("03-Ressources/profil-et-preferences.md").unwrap().unwrap().contains("Préférences techniques (auto)"));
        assert!(!p.read("03-Ressources/profil-et-preferences.md").unwrap().unwrap().contains("deadlock"));
    }

    #[test]
    fn existing_notes_get_sections_and_ephemeral_skips_project() {
        let d = tempfile::tempdir().unwrap();
        let m =
            mk(d.path(), "AgentMemory", &[("03-Debug-Runbooks/Fuite du worker.md", "# Fuite\n"), ("01-Projets/Mon Projet.md", "# P\n")]);
        let cfg = CaptureCfg::default();
        // préférence sans coffre perso, index absent : ignorés sans erreur
        let plans = plans_from_capture(&out(), &ctx(&cfg, &m, None, "")).unwrap();
        assert_eq!(plans.len(), 1);
        m.apply(&plans[0], "2026-11-21").unwrap();
        assert!(m.read("03-Debug-Runbooks/Fuite du worker.md").unwrap().unwrap().contains("## Mise à jour — 2026-11-21"));
        assert_eq!(m.read("01-Projets/Mon Projet.md").unwrap().unwrap(), "# P\n");
        assert!(!m.exists("01-Projets/.md"));
        // projet existant retrouvé par nom normalisé
        let plans = plans_from_capture(&out(), &ctx(&cfg, &m, None, "mon-projet")).unwrap();
        m.apply(&plans[0], "2026-11-21").unwrap();
        assert!(m.read("01-Projets/Mon Projet.md").unwrap().unwrap().contains("**Pas de réseau**"));
        assert!(!m.exists("01-Projets/mon-projet.md"));
    }

    #[test]
    fn locked_notes_are_skipped_not_fatal() {
        let d = tempfile::tempdir().unwrap();
        let idx = "---\nvk_lock: true\n---\n# MEMORY\n\n## Runbooks récents\n\n## Décisions d'architecture\n";
        let rb = "---\nkb_lock: true\n---\n# Fuite\n";
        let proj = "---\nvk_lock: true\n---\n# P\n";
        let m = mk(
            d.path(),
            "AgentMemory",
            &[("00-Index/MEMORY.md", idx), ("03-Debug-Runbooks/Fuite du worker.md", rb), ("01-Projets/Mon Projet.md", proj)],
        );
        let p = mk(d.path(), "PersonalVault", &[("03-Ressources/profil-et-preferences.md", "---\nvk_lock: true\n---\n# Profil\n")]);
        let cfg = CaptureCfg::default();
        let (plans, skipped) = plans_from_capture_report(&out(), &ctx(&cfg, &m, Some(&p), "mon-projet")).unwrap();
        assert!(skipped.iter().any(|s| s.ends_with("00-Index/MEMORY.md")), "{skipped:?}");
        assert!(skipped.iter().any(|s| s.ends_with("03-Ressources/profil-et-preferences.md")), "{skipped:?}");
        assert!(skipped.iter().any(|s| s.ends_with("01-Projets/Mon Projet.md")), "{skipped:?}");
        assert!(skipped.iter().any(|s| s.ends_with("03-Debug-Runbooks/Fuite du worker.md")), "{skipped:?}");
        // Le plan restant s'applique sans refus `Locked` et ne touche aucune note verrouillée.
        for pl in &plans {
            let v = if pl.vault == "AgentMemory" { &m } else { &p };
            v.apply(pl, "2026-11-21").unwrap();
        }
        assert_eq!(m.read("00-Index/MEMORY.md").unwrap().unwrap(), idx);
        assert_eq!(m.read("03-Debug-Runbooks/Fuite du worker.md").unwrap().unwrap(), rb);
        assert_eq!(m.read("01-Projets/Mon Projet.md").unwrap().unwrap(), proj);
        assert!(m.exists("02-Architecture/File SQLite.md"), "le reste de la capture est écrit");
    }

    #[test]
    fn duplicate_titles_in_one_plan_and_empty_output() {
        let d = tempfile::tempdir().unwrap();
        let m = mk(d.path(), "AgentMemory", &[]);
        let cfg = CaptureCfg::default();
        let mut second = fact(FactKind::ResolvedBug, FactStatus::Confirmed, "Même bug");
        second.content = "autre solution".into();
        let o = CaptureOutput { facts: vec![fact(FactKind::ResolvedBug, FactStatus::Confirmed, "Même bug"), second], recap: None };
        let plans = plans_from_capture(&o, &ctx(&cfg, &m, None, "p")).unwrap();
        m.apply(&plans[0], "2026-11-21").unwrap();
        assert!(m.read("03-Debug-Runbooks/Même bug.md").unwrap().unwrap().contains("## Mise à jour"));
        let empty = CaptureOutput { facts: vec![], recap: None };
        assert!(plans_from_capture(&empty, &ctx(&cfg, &m, None, "p")).unwrap().is_empty());
    }

    #[test]
    fn invalid_output_is_refused_and_paths_come_from_titles_only() {
        let d = tempfile::tempdir().unwrap();
        let m = mk(d.path(), "AgentMemory", &[]);
        let cfg = CaptureCfg::default();
        let mut o = out();
        o.facts[0].title = "x [[y]]".into();
        assert!(plans_from_capture(&o, &ctx(&cfg, &m, None, "p")).is_err());
        let mut o = out();
        o.facts[0].title = "../../etc/passwd".into();
        let plans = plans_from_capture(&o, &ctx(&cfg, &m, None, "p")).unwrap();
        for op in &plans[0].ops {
            let t = op.target();
            assert!(!t.contains(".."), "{t}");
        }
        m.apply(&plans[0], "2026-11-21").unwrap();
    }
}
