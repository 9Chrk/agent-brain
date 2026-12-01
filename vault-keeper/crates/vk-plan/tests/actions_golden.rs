//! Tests golden des actions (D4) : `tests/golden/<action>.input.json` →
//! `WritePlan` comparé à `<action>.plan.json`, puis application réelle par
//! `vk-vault` sur un coffre temporaire. `UPDATE_GOLDEN=1` réécrit les attendus.
#![allow(clippy::disallowed_methods)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use vk_plan::actions::{build_action, ActionInput};
use vk_types::actions::{ActionCtx, ActionKind, ActionOutput};
use vk_types::{today, WriteOp, WritePlan};
use vk_vault::Vault;

const DAY: &str = "2026-11-21";

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn load(name: &str) -> Value {
    let p = golden_dir().join(format!("{name}.input.json"));
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap()
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn vault(input: &Value) -> (tempfile::TempDir, Vault) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("v");
    for f in ["01-Cours", "02-Projets", "03-Journal", "00-Inbox"] {
        std::fs::create_dir_all(root.join(f)).unwrap();
    }
    for (rel, content) in input["files"].as_object().unwrap() {
        std::fs::write(root.join(rel), content.as_str().unwrap()).unwrap();
    }
    let allowed = vec!["01-Cours".into(), "02-Projets".into(), "03-Journal".into()];
    let v = Vault::open("main", &root, allowed, "00-Inbox", "99-Archives", &d.path().join("l")).unwrap();
    (d, v)
}

fn plan_for(name: &str, input: &Value, v: &Vault) -> WritePlan {
    let kind = ActionKind::parse(input["kind"].as_str().unwrap()).unwrap();
    let catalog = v.iter_notes();
    let ctx = ActionCtx { allowed_folders: v.allowed_folders(), catalog: &catalog };
    let output = match input.get("output") {
        Some(o) if !o.is_null() => Some(ActionOutput::parse(kind, o, &ctx).unwrap_or_else(|e| panic!("{name}: {e}"))),
        _ => None,
    };
    build_action(ActionInput {
        job_id: "job-golden",
        vault: v,
        kind,
        output: output.as_ref(),
        source: &s(input, "source"),
        original_text: &s(input, "original_text"),
        title_of_source: &s(input, "title_of_source"),
        today: DAY,
        journal_dir: &s(input, "journal_dir"),
        tasks_note: &s(input, "tasks_note"),
        usage: vec![],
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// `create` délègue à `from_distill` qui lit l'horloge (`created` / `updated` du frontmatter) :
/// on ne fige que ces champs de métadonnées pour ne jamais altérer une date dans le contenu
/// (p. ex. une échéance `📅 2026-12-01` quand l'horloge système tombe ce jour-là).
fn normalized(plan: &WritePlan) -> String {
    let now = today();
    let mut plan = plan.clone();
    for op in &mut plan.ops {
        if let WriteOp::CreateNote { frontmatter, .. } = op {
            for (k, v) in frontmatter {
                if (k == "created" || k == "updated") && v == &now {
                    *v = DAY.to_string();
                }
            }
        }
    }
    format!("{}\n", serde_json::to_string_pretty(&plan).unwrap())
}

fn check_golden(name: &str, plan: &WritePlan) {
    let path = golden_dir().join(format!("{name}.plan.json"));
    let got = normalized(plan);
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{name}: golden absent, lancer avec UPDATE_GOLDEN=1"));
    // Windows : git peut extraire les golden en CRLF.
    let want = want.replace("\r\n", "\n");
    assert_eq!(got, want, "{name}: plan différent du golden (UPDATE_GOLDEN=1 pour mettre à jour)");
}

/// Plan golden + application réelle ; renvoie le coffre pour les assertions.
fn run(name: &str) -> (tempfile::TempDir, Vault, WritePlan) {
    let input = load(name);
    let (d, v) = vault(&input);
    let plan = plan_for(name, &input, &v);
    check_golden(name, &plan);
    let before = v.iter_notes();
    v.apply(&plan, DAY).unwrap_or_else(|e| panic!("{name}: apply {e}"));
    for n in &before {
        assert!(v.exists(&format!("{n}.md")), "{name}: {n} supprimée");
    }
    (d, v, plan)
}

fn read(v: &Vault, rel: &str) -> String {
    v.read(rel).unwrap().unwrap_or_else(|| panic!("{rel} absent"))
}

#[test]
fn golden_create() {
    let (_d, v, plan) = run("create");
    let t = read(&v, "01-Cours/Groupes.md");
    assert!(t.contains("Un groupe est un ensemble"));
    assert!(t.contains("[[01-Cours/Existante|E]]"));
    assert!(!t.contains("Fantome"));
    assert_eq!(plan.ops.len(), 2);
}

#[test]
fn golden_enrich() {
    let (_d, v, _) = run("enrich");
    let t = read(&v, "01-Cours/Algèbre.md");
    assert!(t.contains("Base."), "original conservé");
    assert!(t.contains("## Compléments — 2026-11-21"));
    assert!(t.contains("Les anneaux généralisent les groupes."));
    assert!(t.contains("Source : [[99-Archives/2026/11/abc-extra.pdf]]"));
}

#[test]
fn golden_split() {
    let (_d, v, plan) = run("split");
    let moc = read(&v, "01-Cours/Topologie.md");
    assert!(moc.contains("type: moc"));
    for p in ["01-Cours/Ouvert", "01-Cours/Fermé", "01-Cours/Ouvert 2"] {
        assert!(moc.contains(&format!("[[{p}|")), "MOC sans lien vers {p}");
        let n = read(&v, &format!("{p}.md"));
        assert!(n.contains("type: atomic"));
        assert!(n.contains("[[01-Cours/Topologie|Topologie]]"), "{p} sans lien retour");
    }
    assert!(read(&v, "01-Cours/Ouvert 2.md").contains("Doublon de titre."));
    assert_eq!(plan.ops.len(), 7);
}

#[test]
fn golden_merge() {
    let (_d, v, _) = run("merge");
    let m = read(&v, "01-Cours/Groupes.md");
    assert!(m.contains("merged_from:") && m.contains("[[01-Cours/Groupes A]]") && m.contains("[[01-Cours/Groupes B]]"));
    assert!(m.contains("Définitions A et B réunies."));
    for (n, orig) in [("Groupes A", "Définition A."), ("Groupes B", "Définition B.")] {
        let t = read(&v, &format!("01-Cours/{n}.md"));
        assert!(t.contains(orig), "{n}: contenu original perdu");
        assert!(t.contains("## Fusionnée — 2026-11-21"));
        assert!(t.contains("Contenu fusionné dans [[01-Cours/Groupes]]."));
    }
}

#[test]
fn golden_tag_link() {
    let (_d, v, _) = run("tag_link");
    let t = read(&v, "01-Cours/Texte brut.md");
    assert!(t.contains("Texte brut original.\n\nDeuxième paragraphe, intact."), "texte d'origine verbatim");
    assert!(t.contains("[[01-Cours/Existante]]"));
    assert!(!t.contains("Fantome"));
    assert!(t.contains("tags: [brut]"));
}

#[test]
fn golden_journal_and_second_entry_appends() {
    let (_d, v, _) = run("journal");
    let path = format!("03-Journal/{DAY}.md");
    let t = read(&v, &path);
    assert!(t.contains("type: journal"));
    assert!(t.contains("### reunion.md\nRéunion de lancement"));
    // seconde entrée le même jour : section datée, jamais d'écrasement
    let input = load("journal");
    let mut second = input.clone();
    second["output"]["summary"] = Value::String("Point de l'après-midi.".into());
    second["title_of_source"] = Value::String("point.md".into());
    let plan = plan_for("journal2", &second, &v);
    v.apply(&plan, DAY).unwrap();
    let t = read(&v, &path);
    assert!(t.contains("Réunion de lancement") && t.contains("Point de l'après-midi.") && t.contains("Ajout du 2026-11-21"));
}

#[test]
fn golden_tasks() {
    let (_d, v, plan) = run("tasks");
    let t = read(&v, "00-Inbox/Tâches.md");
    assert!(t.contains("\n- [ ] Appeler Paul\n"), "vraie case à cocher : {t}");
    assert!(t.contains("- [ ] Envoyer le rapport"));
    assert!(t.contains("- [ ] Réserver la salle 📅 2026-12-01"));
    assert_eq!(t.matches("Appeler Paul").count(), 1, "doublon LLM/déterministe ignoré");
    assert!(!t.contains("Fait"));
    // relancer avec les mêmes tâches : rien de nouveau
    let input = load("tasks");
    let again = vk_plan::actions::tasks(
        &vk_plan::actions::Common { job_id: "j2", vault: &v, source: "s", today: DAY, usage: vec![] },
        "00-Inbox/Tâches.md",
        vec!["Appeler Paul".into()],
        None,
    );
    assert!(again.is_err());
    let _ = (input, plan);
}

#[test]
fn tasks_without_any_task_is_an_error() {
    let input = load("tasks");
    let (_d, v) = vault(&input);
    let c = vk_plan::actions::Common { job_id: "j", vault: &v, source: "s", today: DAY, usage: vec![] };
    let e = vk_plan::actions::tasks(&c, "00-Inbox/Tâches.md", vec![], None).unwrap_err();
    assert!(e.to_string().contains("aucune tâche"));
}

#[test]
fn malicious_or_mismatched_inputs_never_become_plans() {
    let input = load("enrich");
    let (_d, v) = vault(&input);
    let catalog = v.iter_notes();
    let ctx = ActionCtx { allowed_folders: v.allowed_folders(), catalog: &catalog };
    let evil = serde_json::json!({"target": "../../etc/passwd", "heading": "x", "body": "y", "confidence": 0.5});
    assert!(ActionOutput::parse(ActionKind::Enrich, &evil, &ctx).is_err());
    // sortie d'une autre action
    let out = ActionOutput::parse(ActionKind::Enrich, &input["output"], &ctx).unwrap();
    let r = build_action(ActionInput {
        job_id: "j",
        vault: &v,
        kind: ActionKind::Merge,
        output: Some(&out),
        source: "s",
        original_text: "",
        title_of_source: "",
        today: DAY,
        journal_dir: "",
        tasks_note: "",
        usage: vec![],
    });
    assert!(r.is_err());
    // dossier de journal hors coffre
    let j = serde_json::json!({"summary": "s", "tags": []});
    let out = ActionOutput::parse(ActionKind::Journal, &j, &ctx).unwrap();
    for dir in ["../dehors", "99-Hors-liste"] {
        let r = build_action(ActionInput {
            job_id: "j",
            vault: &v,
            kind: ActionKind::Journal,
            output: Some(&out),
            source: "s",
            original_text: "",
            title_of_source: "t",
            today: DAY,
            journal_dir: dir,
            tasks_note: "",
            usage: vec![],
        });
        assert!(r.is_err(), "{dir}");
    }
}

#[test]
fn normalized_preserves_body_dates_matching_today() {
    let now = today();
    let plan = WritePlan {
        job_id: "j".into(),
        vault: "main".into(),
        ops: vec![
            WriteOp::CreateNote {
                path: "00-Inbox/Tâches.md".into(),
                frontmatter: vec![("created".into(), now.clone()), ("updated".into(), now.clone())],
                body: format!("# Tâches\n- [ ] Échéance 📅 {now}"),
            },
            WriteOp::AppendSection {
                path: "00-Inbox/Tâches.md".into(),
                heading: format!("Tâches — {DAY}"),
                body: format!("- [ ] Réserver la salle 📅 {now}"),
            },
        ],
        confidence: 1.0,
        rationale: "test".into(),
        provider_usage: vec![],
        base: vec![],
    };
    let got = normalized(&plan);
    let parsed: WritePlan = serde_json::from_str(&got).unwrap();
    let WriteOp::CreateNote { frontmatter, body, .. } = &parsed.ops[0] else { panic!() };
    assert!(frontmatter.contains(&("created".into(), DAY.into())));
    assert!(frontmatter.contains(&("updated".into(), DAY.into())));
    assert!(body.contains(&format!("📅 {now}")), "date du corps altérée : {body}");
    let WriteOp::AppendSection { body: sec_body, .. } = &parsed.ops[1] else { panic!() };
    assert!(sec_body.contains(&format!("📅 {now}")), "échéance de tâche altérée : {sec_body}");
}
