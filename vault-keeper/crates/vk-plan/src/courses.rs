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
use vk_ingest::courses::{course_context, nfc, prettify_extracted_text, slugify_legacy, strip_frontmatter, truncate_body, CourseContext};
use vk_types::{today, VkResult, WriteOp, WritePlan};
use vk_vault::{
    render::{is_locked, split_frontmatter},
    sha256_hex, Vault,
};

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
    /// Conservé pour compatibilité appelant : le ciblage de fiche repose désormais sur
    /// l'identité stable `source_rel` (`vk_source`) et l'extension, sans dépendre des
    /// fichiers voisins sur disque.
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

fn join_rel(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

fn normalize_rel(s: &str) -> String {
    let cleaned = s.trim().replace('\\', "/");
    nfc(cleaned.trim_matches('/'))
}

fn default_source_rel(i: &CourseInput<'_>) -> String {
    let folder = normalize_rel(i.folder);
    let name = normalize_rel(i.file_name);
    join_rel(&folder, &name)
}

fn unquote_fm_scalar(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let mut out = String::with_capacity(t.len() - 2);
        let mut chars = t[1..t.len() - 1].chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('t') => out.push('\t'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        t[1..t.len() - 1].replace("''", "'")
    } else {
        t.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ownership {
    /// Fiche appartenant à cette source (`vk_source` ou marqueur legacy).
    SameSource,
    /// Note manuelle verrouillée au chemin canonique sans `vk_source` ni lien d'un autre fichier.
    ManualLocked,
    /// Note appartenant à une autre source (ne jamais y ajouter de contenu).
    Other,
}

fn classify_existing(content: &str, source_rel: &str, file_uri: &str, file_name: &str) -> Ownership {
    let (fields, _, _) = split_frontmatter(content);
    if let Some((_, raw)) = fields.iter().find(|(k, _)| k == "vk_source") {
        let existing = nfc(unquote_fm_scalar(raw).trim());
        return if existing == source_rel { Ownership::SameSource } else { Ownership::Other };
    }
    let open_marker = nfc(&format!("[Ouvrir `{}`]", md_label(file_name)));
    let content_nfc = nfc(content);
    let uri_matches = !file_uri.trim().is_empty() && content.contains(file_uri);
    let label_matches = !file_name.trim().is_empty() && content_nfc.contains(&open_marker);
    if uri_matches || label_matches {
        return Ownership::SameSource;
    }
    if is_locked(content) && !content_nfc.contains("[Ouvrir `") {
        return Ownership::ManualLocked;
    }
    Ownership::Other
}

/// Détermine le chemin (sans `.md`) de la fiche cible à partir de l'identité stable `source_rel`.
///
/// 1. Cherche d'abord une fiche existante possédée par `source_rel` parmi les chemins candidats
///    (canonique, legacy `{folder}/{slug}`, puis `{folder}/{slug}-{short_hash}`).
/// 2. N'ajoute jamais à une fiche appartenant à une autre source : en cas de collision sur le
///    chemin canonique (p. ex. `cours 1.pdf` vs `cours(1).pdf`), alloue de façon déterministe
///    `{folder}/{slug}-{short_hash}`.
fn resolve_fiche_no_md(vault: &Vault, folder: &str, file_name: &str, file_uri: &str, source_rel: &str) -> VkResult<String> {
    let stem = std::path::Path::new(file_name).file_stem().and_then(|s| s.to_str()).unwrap_or(file_name);
    let ext = std::path::Path::new(file_name).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let slug = slugify_legacy(stem);
    let digest = sha256_hex(source_rel.as_bytes());
    let short_hash = &digest[..8];

    let legacy_no_md = join_rel(folder, &slug);
    let canonical_no_md = if ext.is_empty() || ext == "md" { legacy_no_md.clone() } else { join_rel(folder, &format!("{slug}-{ext}")) };
    let hashed_no_md = join_rel(folder, &format!("{slug}-{short_hash}"));

    let mut candidates: Vec<String> = Vec::with_capacity(3);
    for c in [&canonical_no_md, &legacy_no_md, &hashed_no_md] {
        if !candidates.iter().any(|x| x == c) {
            candidates.push(c.clone());
        }
    }

    let mut manual_locked_canonical = false;
    for cand in &candidates {
        let rel = Vault::note_rel(cand);
        if let Some(content) = vault.read(&rel)? {
            match classify_existing(&content, source_rel, file_uri, file_name) {
                Ownership::SameSource => return Ok(cand.clone()),
                Ownership::ManualLocked if cand == &canonical_no_md => {
                    manual_locked_canonical = true;
                }
                Ownership::ManualLocked | Ownership::Other => {}
            }
        }
    }
    // Filet de sécurité si le chemin hashé lui-même a déjà dû être suffixé.
    let mut suffix = 2usize;
    loop {
        let cand = format!("{hashed_no_md}-{suffix}");
        let rel = Vault::note_rel(&cand);
        let Some(content) = vault.read(&rel)? else { break };
        if classify_existing(&content, source_rel, file_uri, file_name) == Ownership::SameSource {
            return Ok(cand);
        }
        suffix += 1;
    }

    if manual_locked_canonical {
        return Ok(canonical_no_md);
    }
    if !vault.exists(&Vault::note_rel(&canonical_no_md)) {
        return Ok(canonical_no_md);
    }
    if !vault.exists(&Vault::note_rel(&hashed_no_md)) {
        return Ok(hashed_no_md);
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{hashed_no_md}-{n}");
        if !vault.exists(&Vault::note_rel(&cand)) {
            return Ok(cand);
        }
        n += 1;
    }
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
/// Délègue à [`build_course_plan_for_source`] avec l'identité `{folder}/{file_name}`.
pub fn build_course_plan(i: &CourseInput<'_>) -> VkResult<Option<CoursePlan>> {
    let source_rel = default_source_rel(i);
    build_course_plan_for_source(i, &source_rel)
}

/// Construit le plan d'un fichier de cours identifié par son chemin source relatif `source_rel`
/// (normalisé en NFC). La fiche cible est déterministe et indépendante des fichiers voisins.
pub fn build_course_plan_for_source(i: &CourseInput<'_>, source_rel: &str) -> VkResult<Option<CoursePlan>> {
    let body = if i.is_pdf { prettify_extracted_text(i.text) } else { strip_frontmatter(i.text) };
    if body.trim().is_empty() {
        return Ok(None);
    }
    let body = truncate_body(&body);
    let folder = normalize_rel(i.folder);
    let file_name = nfc(i.file_name);
    let source_rel = {
        let norm = normalize_rel(source_rel);
        if norm.is_empty() {
            default_source_rel(i)
        } else {
            norm
        }
    };
    let ctx: CourseContext = course_context(&folder);
    let stem = std::path::Path::new(&file_name).file_stem().and_then(|s| s.to_str()).unwrap_or(&file_name);
    let fiche_no_md = resolve_fiche_no_md(i.vault, &folder, &file_name, i.file_uri, &source_rel)?;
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
                ("vk_source".to_string(), source_rel),
                ("created".to_string(), day.clone()),
                ("updated".to_string(), day.clone()),
                ("vk_job".to_string(), i.job_id.to_string()),
            ];
            let text = format!(
                "# {stem}\n\n> [!info] Fiche support · {} / {}\n> **Cours :** {course_link}{home}\n> **Fichier original :** [Ouvrir `{}`]({})\n\n{body}",
                ctx.year,
                ctx.theme,
                md_label(&file_name),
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
        assert!(frontmatter.iter().any(|(k, v)| k == "vk_source" && v == "BA1/INFO/F101 Prog/cours.md"));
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

    #[test]
    fn pdf_target_stable_regardless_of_sibling_ambiguous_stem() {
        let (_d, v) = vault();
        let src = "BA1/INFO/F101 Prog/cours.pdf";

        // 1. Import initial sans fichier voisin `cours.txt` (`ambiguous_stem = false`).
        let mut first = input(&v, "Version 1 du PDF");
        first.file_name = "cours.pdf";
        first.file_uri = "file:///src/cours.pdf";
        first.is_pdf = true;
        first.ambiguous_stem = false;
        let cp1 = build_course_plan_for_source(&first, src).unwrap().unwrap();
        assert_eq!(cp1.plan.ops[0].target(), "BA1/INFO/F101 Prog/cours-pdf.md");
        v.apply(&cp1.plan, "2026-11-26").unwrap();

        // 2. Mise à jour quand un voisin `cours.txt` apparaît (`ambiguous_stem = true`) : même fiche.
        let mut second = input(&v, "Version 2 du PDF");
        second.file_name = "cours.pdf";
        second.file_uri = "file:///src/cours.pdf";
        second.is_pdf = true;
        second.ambiguous_stem = true;
        let cp2 = build_course_plan_for_source(&second, src).unwrap().unwrap();
        assert_eq!(cp2.plan.ops[0].target(), "BA1/INFO/F101 Prog/cours-pdf.md");
        assert!(matches!(cp2.plan.ops[0], WriteOp::AppendSection { .. }));
        v.apply(&cp2.plan, "2026-11-27").unwrap();

        // 3. Le voisin `cours.txt` a sa propre fiche disjointe.
        let mut txt = input(&v, "Notes texte");
        txt.file_name = "cours.txt";
        txt.file_uri = "file:///src/cours.txt";
        txt.is_pdf = false;
        txt.ambiguous_stem = true;
        let cp_txt = build_course_plan_for_source(&txt, "BA1/INFO/F101 Prog/cours.txt").unwrap().unwrap();
        assert_eq!(cp_txt.plan.ops[0].target(), "BA1/INFO/F101 Prog/cours-txt.md");
        v.apply(&cp_txt.plan, "2026-11-27").unwrap();

        let pdf_note = v.read("BA1/INFO/F101 Prog/cours-pdf.md").unwrap().unwrap();
        assert!(pdf_note.contains("Version 1 du PDF") && pdf_note.contains("Version 2 du PDF"), "{pdf_note}");
        assert!(!v.exists("BA1/INFO/F101 Prog/cours.md"), "aucune fiche dupliquée sans suffixe");
    }

    #[test]
    fn distinct_names_with_same_slug_never_collide_and_have_distinct_moc_links() {
        let (_d, v) = vault();
        let src_a = "BA1/INFO/F101 Prog/cours 1.pdf";
        let src_b = "BA1/INFO/F101 Prog/cours(1).pdf";

        let mut a = input(&v, "Contenu A");
        a.file_name = "cours 1.pdf";
        a.file_uri = "file:///src/cours%201.pdf";
        a.is_pdf = true;
        let cp_a = build_course_plan_for_source(&a, src_a).unwrap().unwrap();
        let path_a = cp_a.plan.ops[0].target().to_string();
        assert_eq!(path_a, "BA1/INFO/F101 Prog/cours-1-pdf.md");
        v.apply(&cp_a.plan, "2026-11-26").unwrap();

        let mut b = input(&v, "Contenu B");
        b.file_name = "cours(1).pdf";
        b.file_uri = "file:///src/cours%281%29.pdf";
        b.is_pdf = true;
        let cp_b = build_course_plan_for_source(&b, src_b).unwrap().unwrap();
        let path_b = cp_b.plan.ops[0].target().to_string();
        let hash_b = &sha256_hex(src_b.as_bytes())[..8];
        assert_eq!(path_b, format!("BA1/INFO/F101 Prog/cours-1-{hash_b}.md"));
        assert_ne!(path_a, path_b);
        assert!(matches!(cp_b.plan.ops[0], WriteOp::CreateNote { .. }));
        v.apply(&cp_b.plan, "2026-11-26").unwrap();

        // Mise à jour de B : retrouve sa propre fiche hashée (jamais celle de A).
        b.text = "Contenu B v2";
        let cp_b2 = build_course_plan_for_source(&b, src_b).unwrap().unwrap();
        assert_eq!(cp_b2.plan.ops[0].target(), path_b);
        assert!(matches!(cp_b2.plan.ops[0], WriteOp::AppendSection { .. }));
        v.apply(&cp_b2.plan, "2026-11-27").unwrap();

        // Mise à jour de A : retrouve sa propre fiche canonique.
        a.text = "Contenu A v2";
        let cp_a2 = build_course_plan_for_source(&a, src_a).unwrap().unwrap();
        assert_eq!(cp_a2.plan.ops[0].target(), path_a);
        assert!(matches!(cp_a2.plan.ops[0], WriteOp::AppendSection { .. }));
        v.apply(&cp_a2.plan, "2026-11-27").unwrap();

        let note_a = v.read(&path_a).unwrap().unwrap();
        let note_b = v.read(&path_b).unwrap().unwrap();
        assert!(note_a.contains("Contenu A") && note_a.contains("Contenu A v2") && !note_a.contains("Contenu B"));
        assert!(note_b.contains("Contenu B") && note_b.contains("Contenu B v2") && !note_b.contains("Contenu A"));

        let moc = v.read("BA1/INFO/F101 Prog/INFO-F101---Prog.md").unwrap().unwrap();
        assert!(moc.contains("[[BA1/INFO/F101 Prog/cours-1-pdf|cours 1]]"), "{moc}");
        assert!(moc.contains(&format!("[[BA1/INFO/F101 Prog/cours-1-{hash_b}|cours(1)]]")), "{moc}");
    }

    #[test]
    fn legacy_fiche_without_vk_source_is_adopted_without_duplication() {
        let (d, v) = vault();
        // Fiche historique créée avant `vk_source` au chemin `{folder}/{slug}.md`.
        let legacy = "---\ntitle: cours\ntype: cours\n---\n# cours\n\n> [!info] Fiche support · BA1 / INFO\n> **Fichier original :** [Ouvrir `cours.pdf`](file:///src/cours.pdf)\n\nAncien contenu.\n";
        std::fs::write(d.path().join("v/BA1/INFO/F101 Prog/cours.md"), legacy).unwrap();

        let mut i = input(&v, "Nouveau contenu PDF");
        i.file_name = "cours.pdf";
        i.file_uri = "file:///src/cours.pdf";
        i.is_pdf = true;
        let cp = build_course_plan_for_source(&i, "BA1/INFO/F101 Prog/cours.pdf").unwrap().unwrap();
        assert_eq!(cp.plan.ops[0].target(), "BA1/INFO/F101 Prog/cours.md");
        assert!(matches!(cp.plan.ops[0], WriteOp::AppendSection { .. }));
        v.apply(&cp.plan, "2026-11-27").unwrap();

        assert!(!v.exists("BA1/INFO/F101 Prog/cours-pdf.md"), "pas de doublon créé");
        let updated = v.read("BA1/INFO/F101 Prog/cours.md").unwrap().unwrap();
        assert!(updated.contains("Ancien contenu.") && updated.contains("Nouveau contenu PDF"), "{updated}");
        let moc = v.read("BA1/INFO/F101 Prog/INFO-F101---Prog.md").unwrap().unwrap();
        assert!(moc.contains("[[BA1/INFO/F101 Prog/cours|cours]]"), "{moc}");
    }

    #[test]
    fn nfd_and_nfc_source_rel_target_same_fiche_and_never_append_to_unrelated_note() {
        let (d, v) = vault();
        // Une note manuscrite sans `vk_source` ni lien `[Ouvrir ...]` occupe le chemin canonique.
        std::fs::write(d.path().join("v/BA1/INFO/F101 Prog/Résumé-pdf.md"), "---\ntitle: Résumé manuel\n---\n# Perso\n").unwrap();

        let nfd_name = "Re\u{0301}sume\u{0301}.pdf";
        let nfc_name = "Résumé.pdf";
        let nfd_src = format!("BA1/INFO/F101 Prog/{nfd_name}");
        let nfc_src = format!("BA1/INFO/F101 Prog/{nfc_name}");

        let mut i1 = input(&v, "Contenu NFD");
        i1.file_name = nfd_name;
        i1.file_uri = "file:///src/Resume.pdf";
        i1.is_pdf = true;
        let cp1 = build_course_plan_for_source(&i1, &nfd_src).unwrap().unwrap();
        let hash = &sha256_hex(nfc_src.as_bytes())[..8];
        let expected = format!("BA1/INFO/F101 Prog/Résumé-{hash}.md");
        assert_eq!(cp1.plan.ops[0].target(), expected);
        v.apply(&cp1.plan, "2026-11-26").unwrap();

        // La note manuscrite n'a jamais été touchée.
        assert_eq!(v.read("BA1/INFO/F101 Prog/Résumé-pdf.md").unwrap().unwrap(), "---\ntitle: Résumé manuel\n---\n# Perso\n");

        // Mise à jour avec le chemin NFC : retrouve la même fiche hashée.
        let mut i2 = input(&v, "Contenu NFC");
        i2.file_name = nfc_name;
        i2.file_uri = "file:///src/Resume.pdf";
        i2.is_pdf = true;
        let cp2 = build_course_plan_for_source(&i2, &nfc_src).unwrap().unwrap();
        assert_eq!(cp2.plan.ops[0].target(), expected);
        assert!(matches!(cp2.plan.ops[0], WriteOp::AppendSection { .. }));
        v.apply(&cp2.plan, "2026-11-27").unwrap();
    }
}
