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
    std::fs::write(fiche.join("notes.md"), "---\nkb_lock: true\n---\n# Mes notes\nperso\n").unwrap();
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
    assert_eq!(read(&c, &format!("{dir}/notes.md")), "---\nkb_lock: true\n---\n# Mes notes\nperso\n");
    // MOC du cours + index thème / année.
    let moc = read(&c, &format!("{dir}/INFO-F101-Programmation.md"));
    assert!(moc.contains("tags: [cours-moc, ba1, info]") && moc.contains("## Documents & Supports"), "{moc}");
    assert!(moc.contains(&format!("[[{dir}/cours|cours]]")), "{moc}");
    // `notes` est verrouillée mais existe : sa puce est ajoutée au MOC.
    assert!(moc.contains(&format!("[[{dir}/notes|notes]]")), "{moc}");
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
