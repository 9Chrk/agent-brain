//! Synchro de cours : watcher miroir + pipeline `cours-sync`, sans LLM (aucun réseau).

use super::*;

struct Cours {
    _d: tempfile::TempDir,
    e: Arc<Engine>,
    src: PathBuf,
    vault: PathBuf,
}

fn cours_env() -> Cours {
    let d = tempfile::tempdir().unwrap();
    let (src, vault) = (d.path().join("Cours"), d.path().join("Coffre"));
    let prog = src.join("BA1").join("INFO").join("INFO-F101 Programmation");
    std::fs::create_dir_all(&prog).unwrap();
    std::fs::write(prog.join("cours.md"), "---\ntags: [x]\n---\n# Intro\nLes boucles et les fonctions.").unwrap();
    std::fs::write(prog.join("notes.txt"), "Notes de TD sur la récursivité.").unwrap();
    std::fs::write(prog.join(".cache.md"), "caché").unwrap();
    std::fs::write(prog.join("cours.pdf.icloud"), "x").unwrap();
    std::fs::write(prog.join("image.png"), "x").unwrap();
    // Hors coffre autorisé : doit finir en boîte de réception, jamais dans un dossier `BA2`.
    let ba2 = src.join("BA2").join("MATH").join("M101 Algèbre");
    std::fs::create_dir_all(&ba2).unwrap();
    std::fs::write(ba2.join("groupes.md"), "# Groupes\nUn groupe est un ensemble.").unwrap();
    // Fiche déjà retravaillée à la main : intouchable.
    let fiche = vault.join("BA1").join("INFO").join("INFO-F101 Programmation");
    std::fs::create_dir_all(&fiche).unwrap();
    std::fs::write(fiche.join("notes-txt.md"), "---\nkb_lock: true\n---\n# Mes notes\nperso\n").unwrap();
    let profile = format!(
        r##"
version = 1
[[vaults]]
id = "main"
path = '{v}'
policy = "auto"
auto_threshold = 0.8
  [vaults.folders."BA1"]

[[watchers]]
id = "ulb"
path = '{s}'
vault = "main"
pipeline = "cours-sync"
mirror = true
include = ["*.md", "*.txt", "*.pdf"]

[llm]
policy = "off"
"##,
        v = vault.display(),
        s = src.display()
    );
    let paths = AppPaths::under(&d.path().join("app"));
    paths.ensure().unwrap();
    std::fs::write(paths.profile(), profile).unwrap();
    let e = Engine::open(paths, presets(), Arc::new(vk_secrets::MemoryStore::default())).unwrap();
    Cours { _d: d, e, src, vault }
}

fn read(c: &Cours, rel: &str) -> String {
    std::fs::read_to_string(c.vault.join(rel)).unwrap_or_else(|e| panic!("{rel} : {e}"))
}

#[test]
fn sync_cree_fiches_moc_et_index_sans_toucher_aux_notes_verrouillees() {
    let c = cours_env();
    let r = c.e.sync_watcher("ulb").unwrap();
    assert_eq!((r.scanned, r.enqueued, r.unchanged, r.failed), (3, 3, 0, 0), "{r:?}");
    c.e.run_until_idle(20).unwrap();
    let jobs = c.e.queue.list(None, 50).unwrap();
    assert_eq!(jobs.len(), 3);
    for j in &jobs {
        // Dossier non autorisé (BA2) : repli boîte de réception à confiance basse → revue, comme avant.
        let want = if j.source.name == "groupes.md" { JobState::NeedsReview } else { JobState::Applied };
        assert_eq!(j.state, want, "{} : {:?}", j.source.name, j.last_error);
    }
    let dir = "BA1/INFO/INFO-F101 Programmation";
    // Fiche support (frontmatter source retiré, en-tête, lien vers l'original).
    let f = read(&c, &format!("{dir}/cours.md"));
    assert!(f.contains("tags: [cours, ba1, info]") && f.contains("annee: BA1") && f.contains("theme: INFO"), "{f}");
    assert!(f.contains("> [!info] Fiche support · BA1 / INFO") && f.contains("Les boucles et les fonctions."), "{f}");
    assert!(f.contains("**Fichier original :** [Ouvrir `cours.md`](file://"), "{f}");
    assert!(!f.contains("tags: [x]"));
    // Fiche verrouillée : octets inchangés, job tout de même Applied.
    assert_eq!(read(&c, &format!("{dir}/notes-txt.md")), "---\nkb_lock: true\n---\n# Mes notes\nperso\n");
    // MOC du cours + index thème / année.
    let moc = read(&c, &format!("{dir}/INFO-F101-Programmation.md"));
    assert!(moc.contains("tags: [cours-moc, ba1, info]") && moc.contains("## Documents & Supports"), "{moc}");
    assert!(moc.contains(&format!("[[{dir}/cours|cours]]")), "{moc}");
    // `notes-txt` est verrouillée mais existe : sa puce est ajoutée au MOC.
    assert!(moc.contains(&format!("[[{dir}/notes-txt|notes]]")), "{moc}");
    let theme = read(&c, "BA1/INFO/_INDEX-BA1-INFO.md");
    assert!(theme.contains(&format!("[[{dir}/INFO-F101-Programmation|INFO-F101 Programmation]]")), "{theme}");
    assert!(read(&c, "BA1/_INDEX-BA1.md").contains("[[BA1/INFO/_INDEX-BA1-INFO|INFO (BA1)]]"));
    // Dossier non autorisé : jamais de dossier BA2 ; le plan proposé vise la boîte de réception.
    assert!(!c.vault.join("BA2").exists());
    let g = jobs.iter().find(|j| j.source.name == "groupes.md").unwrap();
    let plan: WritePlan = c.e.queue.get_json(&g.id, "plan").unwrap().unwrap();
    assert!(plan.ops.iter().all(|o| o.target().starts_with("00-Inbox/")), "{plan:?}");

    // Deuxième synchro : rien de nouveau (déduplication par contenu).
    let r2 = c.e.sync_watcher("ulb").unwrap();
    assert_eq!((r2.enqueued, r2.unchanged), (0, 3), "{r2:?}");
    assert!(c.e.run_until_idle(20).unwrap() == 0);

    // Source modifiée : section datée ajoutée à la fiche (jamais de réécriture).
    let src = c.src.join("BA1").join("INFO").join("INFO-F101 Programmation").join("cours.md");
    std::fs::write(&src, "# Intro\nLes boucles, les fonctions et les pointeurs.").unwrap();
    let r3 = c.e.sync_watcher("ulb").unwrap();
    assert_eq!(r3.enqueued, 1);
    c.e.run_until_idle(20).unwrap();
    let f2 = read(&c, &format!("{dir}/cours.md"));
    assert!(f2.contains("Les boucles et les fonctions.") && f2.contains("## Mise à jour du") && f2.contains("pointeurs"), "{f2}");
    let moc2 = read(&c, &format!("{dir}/INFO-F101-Programmation.md"));
    assert_eq!(moc2.matches(&format!("[[{dir}/cours|cours]]")).count(), 1, "{moc2}");
}

#[test]
fn sync_watcher_inconnu() {
    let c = cours_env();
    assert!(c.e.sync_watcher("nope").is_err());
}

fn minimal_pdf(text: &str) -> Vec<u8> {
    let escaped = text.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
    let stream_data = format!("BT /F1 12 Tf 20 100 Td ({escaped}) Tj ET");
    let stream_obj = format!("<< /Length {} >>\nstream\n{stream_data}\nendstream", stream_data.len()).into_bytes();
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream_obj,
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0usize];
    for (idx, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", idx + 1).as_bytes());
        out.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"endobj\n");
    }
    let xref_off = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for off in &offsets[1..] {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

fn empty_cours_env() -> Cours {
    let d = tempfile::tempdir().unwrap();
    let (src, vault) = (d.path().join("Cours"), d.path().join("Coffre"));
    std::fs::create_dir_all(src.join("BA1/INFO/INFO-F101 Programmation")).unwrap();
    std::fs::create_dir_all(&vault).unwrap();
    let profile = format!(
        r##"
version = 1
[[vaults]]
id = "main"
path = '{v}'
policy = "auto"
auto_threshold = 0.8
  [vaults.folders."BA1"]

[[watchers]]
id = "ulb"
path = '{s}'
vault = "main"
pipeline = "cours-sync"
mirror = true
include = ["*.md", "*.txt", "*.pdf"]

[llm]
policy = "off"
"##,
        v = vault.display(),
        s = src.display()
    );
    let paths = AppPaths::under(&d.path().join("app"));
    paths.ensure().unwrap();
    std::fs::write(paths.profile(), profile).unwrap();
    let e = Engine::open(paths, presets(), Arc::new(vk_secrets::MemoryStore::default())).unwrap();
    Cours { _d: d, e, src, vault }
}

#[test]
fn vk76_pdf_fiche_stable_across_sibling_txt_add_and_remove() {
    let c = empty_cours_env();
    let dir = "BA1/INFO/INFO-F101 Programmation";
    let src_dir = c.src.join(dir);
    let pdf_path = src_dir.join("cours.pdf");
    let txt_path = src_dir.join("cours.txt");

    // 1. Import initial de cours.pdf sans fichier voisin.
    std::fs::write(&pdf_path, minimal_pdf("Version 1 du PDF sur les arbres binaires.")).unwrap();
    assert_eq!(c.e.sync_watcher("ulb").unwrap().enqueued, 1);
    c.e.run_until_idle(20).unwrap();

    let fiches_after_1: Vec<String> =
        all_files(&c.vault).into_iter().filter(|f| f.starts_with(dir) && !f.ends_with("INFO-F101-Programmation.md")).collect();
    assert_eq!(fiches_after_1.len(), 1, "une seule fiche pour cours.pdf : {fiches_after_1:?}");
    let pdf_fiche = fiches_after_1[0].clone();

    // 2. Ajout d'un voisin cours.txt + modification de cours.pdf.
    std::fs::write(&txt_path, "Notes texte annexes sur les arbres.").unwrap();
    std::fs::write(&pdf_path, minimal_pdf("Version 2 du PDF avec parcours infixe.")).unwrap();
    assert_eq!(c.e.sync_watcher("ulb").unwrap().enqueued, 2);
    c.e.run_until_idle(20).unwrap();

    // 3. Suppression du voisin cours.txt + nouvelle modification de cours.pdf.
    std::fs::remove_file(&txt_path).unwrap();
    std::fs::write(&pdf_path, minimal_pdf("Version 3 du PDF apres suppression du txt.")).unwrap();
    assert_eq!(c.e.sync_watcher("ulb").unwrap().enqueued, 1);
    c.e.run_until_idle(20).unwrap();

    // cours.pdf doit toujours atterrir dans LA MÊME fiche unique, jamais dédoublée.
    let fiches_final: Vec<String> =
        all_files(&c.vault).into_iter().filter(|f| f.starts_with(dir) && !f.ends_with("INFO-F101-Programmation.md")).collect();
    assert_eq!(fiches_final.len(), 2, "exactement 1 fiche PDF + 1 fiche TXT : {fiches_final:?}");
    let content = read(&c, &pdf_fiche);
    assert!(content.contains("Version 1"), "{content}");
    assert!(content.contains("Version 2"), "{content}");
    assert!(content.contains("Version 3"), "{content}");
    assert!(!content.contains("Notes texte annexes"), "le contenu TXT ne doit pas polluer la fiche PDF");
}

#[test]
fn vk76_same_slug_filenames_produce_distinct_fiches_and_moc_links() {
    let c = empty_cours_env();
    let dir = "BA1/INFO/INFO-F101 Programmation";
    let src_dir = c.src.join(dir);

    std::fs::write(src_dir.join("cours 1.pdf"), minimal_pdf("Contenu alpha de cours espace 1.")).unwrap();
    std::fs::write(src_dir.join("cours(1).pdf"), minimal_pdf("Contenu beta de cours parentheses 1.")).unwrap();

    let rep = c.e.sync_watcher("ulb").unwrap();
    assert_eq!(rep.enqueued, 2, "{rep:?}");
    c.e.run_until_idle(20).unwrap();

    for j in c.e.queue.list(None, 20).unwrap() {
        assert_eq!(j.state, JobState::Applied, "{} : {:?}", j.source.name, j.last_error);
    }

    let fiches: Vec<String> =
        all_files(&c.vault).into_iter().filter(|f| f.starts_with(dir) && !f.ends_with("INFO-F101-Programmation.md")).collect();
    assert_eq!(fiches.len(), 2, "deux fiches distinctes attendues : {fiches:?}");
    let body_a = read(&c, &fiches[0]);
    let body_b = read(&c, &fiches[1]);
    assert!(
        (body_a.contains("Contenu alpha") && body_b.contains("Contenu beta"))
            || (body_a.contains("Contenu beta") && body_b.contains("Contenu alpha")),
        "les contenus ne doivent pas se mélanger :\nA={body_a}\nB={body_b}"
    );

    let moc = read(&c, &format!("{dir}/INFO-F101-Programmation.md"));
    for fiche in &fiches {
        let stem_path = fiche.trim_end_matches(".md");
        assert!(moc.contains(&format!("[[{stem_path}|")), "lien manquant pour {stem_path} dans :\n{moc}");
    }
}
