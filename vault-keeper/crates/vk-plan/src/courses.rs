//! Synchro de cours (port de `hooks/watch_courses.py`) : fiche support + MOC, **en ajout seulement**.
//!
//! Un fichier source `BA1/INFO/F101 Prog/cours.pdf` produit un plan :
//! 1. la fiche `<dossier>/<slug>.md` (`CreateNote`, ou `AppendSection` datée si elle existe :
//!    différence assumée avec le script Python, qui réécrivait la fiche) ;
//! 2. le MOC du cours `<année>/<thème>/<cours>/<code - titre>.md` (créé s'il manque) + une puce ;
//! 3. les index `_INDEX-<année>-<thème>` et `_INDEX-<année>` (créés s'ils manquent) + une puce.
//!
//! Une note cible **verrouillée** (`vk_lock` / `kb_lock`) est sautée (jamais d'échec du job) et
//! listée dans [`CoursePlan::skipped_locked`]. Aucun appel LLM : tout est déterministe.

use std::collections::BTreeSet;
use vk_ingest::courses::{course_context, prettify_extracted_text, slugify_legacy, strip_frontmatter, truncate_body, CourseContext};
use vk_types::{today, VkResult, WriteOp, WritePlan};
use vk_vault::{render::is_locked, Vault};

pub struct CourseInput<'a> {
    pub job_id: &'a str,
    pub vault: &'a Vault,
    /// Dossier de la fiche (miroir du dossier source), p. ex. `BA1/INFO/F101 Prog`.
    pub folder: &'a str,
    /// Nom du fichier source (`cours.pdf`).
    pub file_name: &'a str,
    /// URL `file://` du fichier original.
    pub file_uri: &'a str,
    /// Chemin relatif de l'archive brute (traçabilité).
    pub archive: &'a str,
    /// Texte converti **et masqué**.
    pub text: &'a str,
    /// Source PDF : le texte est remis en forme (`prettify_extracted_text`).
    pub is_pdf: bool,
    /// Une source de même nom et d'autre extension existe (`cours.md` + `cours.pdf`) : suffixe `-pdf`.
    pub ambiguous_stem: bool,
}

pub struct CoursePlan {
    pub plan: WritePlan,
    /// Notes cibles verrouillées dont l'opération a été sautée.
    pub skipped_locked: Vec<String>,
}

fn tag(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}

fn one_line(s: &str) -> String {
    s.replace(['\n', '\r'], " ")
}

fn md_label(s: &str) -> String {
    s.replace(['`', '[', ']', '|', '\n', '\r'], " ")
}

struct B<'a> {
    vault: &'a Vault,
    ops: Vec<WriteOp>,
    skipped: Vec<String>,
    base: Vec<(String, Option<String>)>,
    seen: BTreeSet<String>,
}

impl B<'_> {
    /// Existe et verrouillée ? (sinon la cible est utilisable)
    fn locked(&self, rel: &str) -> bool {
        self.vault.read(rel).ok().flatten().is_some_and(|c| is_locked(&c))
    }
    fn track(&mut self, rel: &str) {
        if self.seen.insert(rel.to_string()) {
            self.base.push((rel.to_string(), self.vault.fingerprint(rel).ok().flatten()));
        }
    }
    /// MOC / index : créé s'il manque, puis une puce (anti-doublon par `vk-vault`).
    fn moc(&mut self, rel_no_md: &str, fm: Vec<(String, String)>, body: String, section: &str, bullet: String) {
        let rel = Vault::note_rel(rel_no_md);
        if self.locked(&rel) {
            self.skipped.push(rel);
            return;
        }
        self.track(&rel);
        if !self.vault.exists(&rel) {
            self.ops.push(WriteOp::CreateNote { path: rel.clone(), frontmatter: fm, body });
        }
        self.ops.push(WriteOp::AppendBullet { path: rel, section: section.into(), bullet });
    }
}

/// Construit le plan d'un fichier de cours ; `None` si le texte est vide (rien à écrire).
pub fn build_course_plan(i: &CourseInput<'_>) -> VkResult<Option<CoursePlan>> {
    let body = if i.is_pdf { prettify_extracted_text(i.text) } else { strip_frontmatter(i.text) };
    if body.trim().is_empty() {
        return Ok(None);
    }
    let body = truncate_body(&body);
    let ctx: CourseContext = course_context(i.folder);
    let stem = std::path::Path::new(i.file_name).file_stem().and_then(|s| s.to_str()).unwrap_or(i.file_name);
    let ext = std::path::Path::new(i.file_name).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let mut slug = slugify_legacy(stem);
    if i.ambiguous_stem && !ext.is_empty() {
        slug = format!("{slug}-{ext}");
    }
    let fiche_no_md = format!("{}/{slug}", i.folder.trim_end_matches('/'));
    let fiche = Vault::note_rel(&fiche_no_md);
    let day = today();
    let home = if i.vault.exists("00-Index/MEMORY.md") { " · [[00-Index/MEMORY|Accueil ULB]]" } else { "" };
    let mut b = B { vault: i.vault, ops: vec![], skipped: vec![], base: vec![], seen: BTreeSet::new() };

    // 1. Fiche support.
    let moc_name = ctx.moc_name();
    let course_link = match ctx.course_moc_rel() {
        Some(r) => format!("[[{r}|{}]]", md_label(&moc_name)),
        None => format!("[[{}|{}]]", ctx.theme_moc_rel(), md_label(&ctx.theme)),
    };
    if b.locked(&fiche) {
        b.skipped.push(fiche.clone());
    } else {
        b.track(&fiche);
        if i.vault.exists(&fiche) {
            b.ops.push(WriteOp::AppendSection { path: fiche.clone(), heading: format!("Mise à jour du {day}"), body: body.clone() });
        } else {
            let fm = vec![
                ("title".to_string(), one_line(stem)),
                ("type".to_string(), "cours".to_string()),
                ("tags".to_string(), format!("[cours, {}, {}]", tag(&ctx.year), tag(&ctx.theme))),
                ("annee".to_string(), ctx.year.clone()),
                ("theme".to_string(), ctx.theme.clone()),
                ("code_cours".to_string(), if ctx.full_code.is_empty() { "N/A".into() } else { ctx.full_code.clone() }),
                ("cours".to_string(), one_line(&ctx.title)),
                ("source".to_string(), format!("[[{}]]", i.archive)),
                ("created".to_string(), day.clone()),
                ("updated".to_string(), day.clone()),
                ("vk_job".to_string(), i.job_id.to_string()),
            ];
            let text = format!(
                "# {stem}\n\n> [!info] Fiche support · {} / {}\n> **Cours :** {course_link}{home}\n> **Fichier original :** [Ouvrir `{}`]({})\n\n{body}",
                ctx.year,
                ctx.theme,
                md_label(i.file_name),
                i.file_uri
            );
            b.ops.push(WriteOp::CreateNote { path: fiche.clone(), frontmatter: fm, body: text });
        }
    }

    // 2. MOC du cours.
    let year_moc = ctx.year_moc_rel();
    let theme_moc = ctx.theme_moc_rel();
    let nav_home = if home.is_empty() { String::new() } else { " · [[00-Index/MEMORY|Accueil ULB]]".to_string() };
    if let Some(cm) = ctx.course_moc_rel() {
        let aliases: Vec<String> = [&ctx.short_code, &ctx.full_code, &ctx.title]
            .iter()
            .filter(|a| !a.is_empty())
            .map(|a| format!("\"{}\"", a.replace('"', "'")))
            .collect();
        let fm = vec![
            ("title".to_string(), one_line(&moc_name)),
            ("type".to_string(), "moc".to_string()),
            ("tags".to_string(), format!("[cours-moc, {}, {}]", tag(&ctx.year), tag(&ctx.theme))),
            ("annee".to_string(), ctx.year.clone()),
            ("theme".to_string(), ctx.theme.clone()),
            ("code".to_string(), if ctx.full_code.is_empty() { "N/A".into() } else { ctx.full_code.clone() }),
            ("aliases".to_string(), format!("[{}]", aliases.join(", "))),
        ];
        let body = format!(
            "# {moc_name}\n> [!abstract] Navigation\n> [[{theme_moc}|{}]] · [[{year_moc}|{}]]{nav_home}\n\n## Documents & Supports\n",
            md_label(&ctx.theme),
            md_label(&ctx.year)
        );
        b.moc(&cm, fm, body, "Documents & Supports", format!("[[{fiche_no_md}|{}]]", md_label(stem)));
    }

    // 3. Index du thème puis de l'année.
    let theme_fm = vec![
        ("title".to_string(), format!("{} — {}", ctx.year, ctx.theme)),
        ("type".to_string(), "moc".to_string()),
        ("tags".to_string(), format!("[theme-moc, {}, {}]", tag(&ctx.year), tag(&ctx.theme))),
    ];
    let theme_body = format!(
        "# {} — {}\n> [!abstract] Navigation\n> [[{year_moc}|{}]]{nav_home}\n\n## Cours de la thématique\n",
        ctx.year,
        ctx.theme,
        md_label(&ctx.year)
    );
    let theme_bullet = match ctx.course_moc_rel() {
        Some(cm) => format!("[[{cm}|{}]]", md_label(&moc_name)),
        None => format!("[[{fiche_no_md}|{}]]", md_label(stem)),
    };
    b.moc(&theme_moc, theme_fm, theme_body, "Cours de la thématique", theme_bullet);
    let year_fm = vec![
        ("title".to_string(), format!("Année {}", ctx.year)),
        ("type".to_string(), "moc".to_string()),
        ("tags".to_string(), format!("[annee-moc, {}]", tag(&ctx.year))),
    ];
    let year_body = format!("# Année {}\n> [!abstract] Navigation\n>{}\n\n## Thématiques\n", ctx.year, nav_home.replacen(" ·", "", 1));
    b.moc(&year_moc, year_fm, year_body, "Thématiques", format!("[[{theme_moc}|{} ({})]]", md_label(&ctx.theme), md_label(&ctx.year)));

    Ok(Some(CoursePlan {
        plan: WritePlan {
            job_id: i.job_id.into(),
            vault: i.vault.id.clone(),
            ops: b.ops,
            confidence: 1.0,
            rationale: "synchro de cours (miroir, sans LLM)".into(),
            provider_usage: vec![],
            base: b.base,
        },
        skipped_locked: b.skipped,
    }))
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    fn vault() -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("v");
        std::fs::create_dir_all(root.join("BA1/INFO/F101 Prog")).unwrap();
        let v = Vault::open("main", &root, vec!["BA1".into()], "00-Inbox", "99-Archives", &d.path().join("l")).unwrap();
        (d, v)
    }

    fn input<'a>(v: &'a Vault, text: &'a str) -> CourseInput<'a> {
        CourseInput {
            job_id: "j1",
            vault: v,
            folder: "BA1/INFO/F101 Prog",
            file_name: "cours.md",
            file_uri: "file:///src/cours.md",
            archive: "99-Archives/2026/11/x-cours.md",
            text,
            is_pdf: false,
            ambiguous_stem: false,
        }
    }

    #[test]
    fn plan_complet_puis_ajout_seulement() {
        let (_d, v) = vault();
        let cp = build_course_plan(&input(&v, "---\nx: 1\n---\n# Cours\nTexte")).unwrap().unwrap();
        let paths: Vec<&str> = cp.plan.ops.iter().map(|o| o.target()).collect();
        assert_eq!(paths[0], "BA1/INFO/F101 Prog/cours.md");
        assert!(paths.contains(&"BA1/INFO/F101 Prog/INFO-F101---Prog.md"));
        assert!(paths.contains(&"BA1/INFO/_INDEX-BA1-INFO.md") && paths.contains(&"BA1/_INDEX-BA1.md"));
        let WriteOp::CreateNote { body, frontmatter, .. } = &cp.plan.ops[0] else { panic!() };
        assert!(body.contains("> [!info] Fiche support · BA1 / INFO") && body.contains("(file:///src/cours.md)"));
        assert!(!body.contains("x: 1") && body.ends_with("Texte"));
        assert!(frontmatter.iter().any(|(k, v)| k == "tags" && v == "[cours, ba1, info]"));
        v.apply(&cp.plan, "2026-11-26").unwrap();
        // Source modifiée : section datée (jamais de réécriture), MOC non recréés.
        let cp2 = build_course_plan(&input(&v, "# Cours\nTexte modifié")).unwrap().unwrap();
        assert!(matches!(cp2.plan.ops[0], WriteOp::AppendSection { .. }));
        assert_eq!(cp2.plan.ops.iter().filter(|o| matches!(o, WriteOp::CreateNote { .. })).count(), 0);
        v.apply(&cp2.plan, "2026-11-27").unwrap();
        let f = v.read("BA1/INFO/F101 Prog/cours.md").unwrap().unwrap();
        assert!(f.contains("Texte modifié") && f.contains("## Mise à jour du"), "{f}");
    }

    #[test]
    fn note_verrouillee_sautee() {
        let (d, v) = vault();
        std::fs::write(d.path().join("v/BA1/INFO/F101 Prog/cours.md"), "---\nkb_lock: true\n---\n# main\n").unwrap();
        std::fs::write(d.path().join("v/BA1/_INDEX-BA1.md"), "---\nvk_lock: true\n---\n# y\n").unwrap();
        let cp = build_course_plan(&input(&v, "Texte")).unwrap().unwrap();
        assert_eq!(cp.skipped_locked.len(), 2);
        v.apply(&cp.plan, "2026-11-26").unwrap();
        assert_eq!(v.read("BA1/INFO/F101 Prog/cours.md").unwrap().unwrap(), "---\nkb_lock: true\n---\n# main\n");
        assert!(v.exists("BA1/INFO/F101 Prog/INFO-F101---Prog.md"));
    }

    #[test]
    fn vide_et_homonyme() {
        let (_d, v) = vault();
        assert!(build_course_plan(&input(&v, "---\na: b\n---\n  ")).unwrap().is_none());
        let mut i = input(&v, "x");
        i.file_name = "cours.pdf";
        i.is_pdf = true;
        i.ambiguous_stem = true;
        let cp = build_course_plan(&i).unwrap().unwrap();
        assert_eq!(cp.plan.ops[0].target(), "BA1/INFO/F101 Prog/cours-pdf.md");
    }

    #[test]
    fn hors_cours_deux_niveaux() {
        let (_d, v) = vault();
        let mut i = input(&v, "x");
        i.folder = "BA1/INFO";
        let cp = build_course_plan(&i).unwrap().unwrap();
        // fiche + index thème + index année (pas de MOC de cours)
        assert_eq!(cp.plan.ops.iter().filter(|o| matches!(o, WriteOp::CreateNote { .. })).count(), 3);
    }
}
