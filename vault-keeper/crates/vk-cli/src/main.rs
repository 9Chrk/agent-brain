//! `vk` — CLI headless de Vault Keeper. Même cœur que l'app : utile sur un
//! serveur, dans un script, depuis un hook d'agent, et pour qu'un agent teste
//! une modification sans lancer l'interface.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vk_config::{AppPaths, Profile};
use vk_engine::Engine;
use vk_onboarding::{Answer, Answers, Questionnaire};
use vk_types::*;

mod capture;
mod guard;
mod search;

#[derive(Parser)]
#[command(name = "vk", version, about = "Vault Keeper — ingestion sûre vers des coffres Obsidian")]
struct Cli {
    /// Sortie JSON (pour scripts et agents).
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Questionnaire d'onboarding → profile.toml (et CUSTOM_NEEDS.md si besoin).
    Init {
        /// Réponses pré-remplies (JSON : {"id_question": "texte" | ["option", …]}).
        #[arg(long)]
        answers: Option<PathBuf>,
        /// Écraser un profil existant.
        #[arg(long)]
        force: bool,
    },
    /// État : file, pauses, fournisseurs, tokens du jour / du mois.
    Status,
    /// Déposer des fichiers.
    Add {
        files: Vec<PathBuf>,
        #[arg(long)]
        vault: Option<String>,
    },
    /// Déposer un texte lu sur stdin (hooks d'agents).
    Text {
        #[arg(long)]
        title: String,
        #[arg(long)]
        vault: Option<String>,
        #[arg(long)]
        pipeline: Option<String>,
    },
    /// Traiter la file jusqu'à ce qu'elle soit vide.
    Run {
        #[arg(long, default_value_t = 1000)]
        max: usize,
    },
    /// Garde-fou PreToolUse de Claude Code : JSON du hook sur stdin, code 2 = bloquer.
    /// Chemin rapide : n'ouvre ni profil ni base.
    Guard,
    /// Capture d'une session d'agent (hooks Stop / PreCompact / SessionEnd) : faits durables + récap.
    Capture(capture::CaptureArgs),
    /// Contexte mémoire du projet courant (hook SessionStart, lecture seule).
    Context(capture::ContextArgs),
    /// Watchers + worker en continu (service launchd / systemd).
    Daemon,
    /// Régulation thermique : état courant (JSON) ou changement de profil (`--mode`).
    Thermal {
        /// `performance`, `balanced`, `quiet` ou `auto` (persisté dans le profil).
        #[arg(long)]
        mode: Option<String>,
    },
    /// Lister les jobs.
    Queue {
        #[arg(long)]
        state: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Revue des WritePlan.
    Review {
        #[command(subcommand)]
        action: ReviewCmd,
    },
    /// Relancer un job échoué / annulé / bloqué, ou `--failed` : tous les échecs et les jobs
    /// ignorés faute d'outil (OCR / transcription).
    Retry {
        /// Identifiant du job (inutile avec `--failed`).
        #[arg(conflicts_with = "failed")]
        job: Option<String>,
        /// Relancer tous les jobs échoués (et ignorés faute d'outil local).
        #[arg(long)]
        failed: bool,
    },
    /// Annuler un job (en attente) ou défaire ses écritures (`--undo`).
    Cancel { job: String },
    /// Purger un job : annule ses écritures dans le coffre et supprime son archive brute.
    Purge { job: String },
    /// Défaire : un job, ou les N dernières heures.
    Undo {
        job: Option<String>,
        #[arg(long)]
        hours: Option<i64>,
    },
    /// Mettre en pause : `global`, `provider:<id>`, `source:<watcher>` ou `source:vault:<id>`.
    Pause { scope: Option<String> },
    /// Reprendre (même syntaxe que pause).
    Resume { scope: Option<String> },
    /// Clés API dans le trousseau de l'OS.
    Secrets {
        #[command(subcommand)]
        action: SecretCmd,
    },
    /// Tester la connexion d'un fournisseur.
    TestProvider { id: String },
    /// Rapport qualité d'un coffre.
    Lint { vault: Option<String> },
    /// Jardinage : liens automatiques + couleurs du graphe.
    Garden { vault: Option<String> },
    /// Sauvegarde git des coffres `git_backup = true` (push vers origin si `git_push = true`).
    Backup {
        #[arg(long)]
        vault: Option<String>,
        /// Commit local seulement, même pour les coffres `git_push = true`.
        #[arg(long)]
        no_push: bool,
    },
    /// Journal des sorties réseau.
    Audit {
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Où irait ce fichier ?
    RouteTest {
        name: String,
        #[arg(long, default_value = "")]
        content: String,
    },
    /// Importer kb/config.json (pipeline Python) en profil.
    ImportKbConfig {
        path: PathBuf,
        #[arg(long)]
        force: bool,
        /// Affiche le profil qui serait créé (TOML) et les avertissements, sans rien écrire.
        #[arg(long)]
        dry_run: bool,
    },
    /// Exporter / importer le profil (sans secret) pour recréer un setup.
    Profile {
        #[command(subcommand)]
        action: ProfileCmd,
    },
    /// Recherche plein texte locale (FTS5, classement BM25) dans les coffres.
    Search {
        /// Mots recherchés (saisie libre, préfixes acceptés).
        #[arg(required = true)]
        query: Vec<String>,
        #[arg(long)]
        vault: Option<String>,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// Reconstruit/rafraîchit l'index de recherche (incrémental).
    Reindex {
        #[arg(long)]
        vault: Option<String>,
    },
    /// Synchro one-shot d'un dossier suivi : met en file tous les fichiers éligibles
    /// (globs du watcher, hors cachés / `.icloud`) ; les fichiers inchangés sont dédupliqués.
    Sync {
        /// Identifiant du watcher (`[[watchers]]` du profil).
        watcher: String,
        /// Traite aussitôt les jobs mis en file (sinon `vk run` / `vk daemon`).
        #[arg(long)]
        run: bool,
    },
    /// Diagnostic : profil, coffres, trousseau, fournisseurs, outils (`--bundle` = JSON sans secret).
    Doctor {
        /// Affiche un rapport diagnostique JSON sans secret (redirigeable vers un fichier).
        #[arg(long)]
        bundle: bool,
    },
}

#[derive(Subcommand)]
enum ReviewCmd {
    List,
    Show { job: String },
    Approve { job: String },
    Reject { job: String },
    Inbox { job: String },
}

#[derive(Subcommand)]
enum SecretCmd {
    /// Lit la clé sans écho (ou sur stdin si redirigé).
    Set {
        provider: String,
    },
    Delete {
        provider: String,
    },
    Has {
        provider: String,
    },
}

#[derive(Subcommand)]
enum ProfileCmd {
    Show,
    Export {
        path: PathBuf,
    },
    Import {
        path: PathBuf,
        #[arg(long)]
        force: bool,
    },
    Validate {
        path: Option<PathBuf>,
    },
}

/// Presets livrés : `VK_PRESETS`, à côté du binaire, ou dans les sources.
fn presets_dir() -> PathBuf {
    if let Ok(p) = std::env::var("VK_PRESETS") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        for c in ["../presets", "../share/vault-keeper/presets", "../Resources/presets", "presets"] {
            if let Some(d) = exe.parent().map(|p| p.join(c)) {
                if d.join("questionnaire.yaml").is_file() {
                    return d;
                }
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets")
}

fn engine_for(paths: AppPaths) -> Result<Arc<Engine>> {
    let secrets: Arc<dyn vk_secrets::SecretStore> = Arc::from(vk_secrets::default_store());
    Ok(Engine::open(paths, presets_dir(), secrets)?)
}

fn engine() -> Result<Arc<Engine>> {
    engine_for(AppPaths::resolve()?)
}

fn out<T: serde::Serialize>(json: bool, v: &T, human: impl FnOnce()) {
    if json {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    } else {
        human();
    }
}

fn parse_scope(s: Option<&str>) -> Result<PauseScope> {
    let s = s.unwrap_or("global");
    if s == "global" {
        return Ok(PauseScope::Global);
    }
    PauseScope::from_key(s).with_context(|| format!("portée inconnue « {s} » (global | provider:<id> | source:<id>)"))
}

fn vault_or_default(e: &Engine, v: Option<String>) -> Result<String> {
    v.or_else(|| e.default_vault()).context("aucun coffre : lancez `vk init`")
}

fn prompt_line(q: &str, default: Option<&str>) -> Result<String> {
    print!("{q}{} ", default.map(|d| format!(" [{d}]")).unwrap_or_default());
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().lock().read_line(&mut s)?;
    let s = s.trim().to_string();
    Ok(if s.is_empty() { default.unwrap_or("").to_string() } else { s })
}

fn ask(q: &vk_onboarding::Question) -> Result<Option<Answer>> {
    use vk_onboarding::Kind;
    println!("\n▸ {}", q.question);
    if let Some(h) = &q.help {
        println!("  ({h})");
    }
    match q.kind {
        Kind::Single | Kind::Multi => {
            for (i, o) in q.options.iter().enumerate() {
                println!("  {}. {}", i + 1, o.label);
            }
            let hint = if q.kind == Kind::Multi { "numéros séparés par des virgules" } else { "numéro" };
            let def = q.default.as_ref().and_then(|d| q.options.iter().position(|o| &o.id == d)).map(|i| (i + 1).to_string());
            loop {
                let a = prompt_line(&format!("  → {hint} :"), def.as_deref())?;
                if a.is_empty() {
                    return Ok(None);
                }
                let ids: Option<Vec<String>> = a
                    .split(',')
                    .map(|x| x.trim().parse::<usize>().ok().and_then(|n| q.options.get(n.wrapping_sub(1))).map(|o| o.id.clone()))
                    .collect();
                match ids {
                    Some(v) if !v.is_empty() && (q.kind == Kind::Multi || v.len() == 1) => return Ok(Some(Answer::Choices(v))),
                    _ => println!("  réponse invalide"),
                }
            }
        }
        _ => {
            let a = prompt_line("  →", q.default.as_deref())?;
            Ok(if a.is_empty() { None } else { Some(Answer::Free(a)) })
        }
    }
}

fn cmd_init(e: &Engine, answers: Option<PathBuf>, force: bool) -> Result<()> {
    if e.paths.profile().exists() && !force {
        bail!("un profil existe déjà ({}) : --force pour le remplacer", e.paths.profile().display());
    }
    let presets = presets_dir();
    let q = Questionnaire::parse(&std::fs::read_to_string(presets.join("questionnaire.yaml"))?)?;
    let mut a: Answers = match &answers {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(p)?)?,
        None => Answers::new(),
    };
    if answers.is_none() {
        println!("Vault Keeper — configuration (≈ 3 min). Entrée = valeur par défaut.");
        let mut cur: Option<String> = None;
        while let Some(question) = q.next_after(cur.as_deref(), &a).cloned() {
            if let Some(ans) = ask(&question)? {
                a.insert(question.id.clone(), ans);
            }
            cur = Some(question.id);
        }
    }
    let cur_prof = e.profile();
    let base = (!cur_prof.vaults.is_empty()).then_some(&cur_prof);
    let mut p = q.build_profile(&a, &presets, base)?;
    vk_onboarding::detect_folders(&mut p);
    e.set_profile(p.clone())?;
    for v in &p.vaults {
        e.bootstrap_vault(&v.id)?;
    }
    println!("✓ profil écrit : {}", e.paths.profile().display());
    if let Some(Answer::Free(need)) = a.get(vk_onboarding::CUSTOM_NEEDS_ID) {
        if !need.trim().is_empty() {
            let docs = vk_onboarding::extending_index(&presets.join("../docs/extending"));
            let md = vk_onboarding::custom_needs_md(need, &p, &docs);
            let path = e.paths.config_dir.join("CUSTOM_NEEDS.md");
            vk_onboarding::write_custom_needs(&path, &md)?;
            println!("✓ besoin spécifique décrit dans {} (prompt prêt à coller dans ton agent)", path.display());
        }
    }
    for pc in p.providers.iter().filter(|x| x.kind == ProviderKind::Api) {
        println!("→ enregistre la clé de {} : vk secrets set {}", pc.id, pc.id);
        if pc.model_fast.as_deref() == Some("A-RENSEIGNER") {
            println!("→ renseigne model_fast / model_smart de {} dans {}", pc.id, e.paths.profile().display());
        }
    }
    Ok(())
}

fn print_job(j: &Job) {
    println!(
        "{}  {:<14} {:<8} {:<30} {}",
        j.id,
        j.state.as_str(),
        j.stage.as_str(),
        j.source.name.chars().take(30).collect::<String>(),
        j.last_error.clone().unwrap_or_default().chars().take(80).collect::<String>()
    );
}

fn import_kb_config(path: &std::path::Path, destination: Option<(&Engine, bool)>) -> Result<()> {
    let report = vk_config::kb_import::from_kb_json_report(&std::fs::read_to_string(path)?)?;
    if let Some((engine, force)) = destination {
        if engine.paths.profile().exists() && !force {
            bail!("un profil existe déjà : --force pour le remplacer");
        }
        engine.set_profile(report.profile)?;
        println!("✓ profil importé depuis {}", path.display());
    } else {
        println!("{}", report.profile.to_toml()?);
    }
    for note in report.notes {
        println!("ℹ {note}");
    }
    for warning in report.warnings {
        println!("⚠ {warning}");
    }
    Ok(())
}

fn main() -> Result<()> {
    // `vk guard` passe avant clap : une dérive de drapeaux ne doit jamais renvoyer 2
    // (= bloquer tous les appels d'outils). Il ne lit que stdin.
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "guard") {
        std::process::exit(guard::run());
    }
    // Hooks capture / contexte : une erreur d'usage ne doit jamais bloquer l'agent (code 0).
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) if args.iter().any(|a| a == "--hook") && e.use_stderr() => {
            eprintln!("{e}");
            std::process::exit(0);
        }
        Err(e) => e.exit(),
    };
    let json = cli.json;
    // Hooks : jamais d'échec bruyant (code 0).
    match &cli.cmd {
        Cmd::Capture(a) if a.hook => std::process::exit(capture::run_capture_hook(json, a)),
        Cmd::Context(a) if a.hook => std::process::exit(capture::run_context_hook(a)),
        _ => {}
    }
    if matches!(cli.cmd, Cmd::Guard) {
        std::process::exit(guard::run());
    }
    if std::env::var("VK_CHILD").is_ok() && matches!(cli.cmd, Cmd::Text { .. } | Cmd::Add { .. }) {
        // Appel depuis un agent lancé par Vault Keeper lui-même : pas de boucle.
        return Ok(());
    }
    if let Cmd::ImportKbConfig { path, dry_run: true, .. } = &cli.cmd {
        return import_kb_config(path, None);
    }
    let e = engine()?;
    match cli.cmd {
        Cmd::Init { answers, force } => cmd_init(&e, answers, force)?,
        Cmd::Status => {
            let s = e.status()?;
            out(json, &s, || {
                println!("File : {:?}", s.counts);
                println!("En attente : {} job(s) ≈ {} tokens", s.pending_jobs, s.pending_tokens);
                println!("Pauses : {:?}", s.paused.iter().map(|p| p.key()).collect::<Vec<_>>());
                for p in &s.providers {
                    println!(
                        "  {:<14} {:?}{}  aujourd'hui {} tok / {:.3} $  ·  mois {} tok / {:.3} $",
                        p.id,
                        p.kind,
                        if p.paused { " [PAUSE]" } else { "" },
                        p.tokens_today,
                        p.cost_today,
                        p.tokens_month,
                        p.cost_month
                    );
                }
                println!("Hôtes réseau autorisés : {:?}", s.allowed_hosts);
                for err in &s.profile_errors {
                    println!("⚠ {err}");
                }
            });
        }
        Cmd::Add { files, vault } => {
            let mut failed = 0;
            for f in files {
                match e.submit_file(&f, SourceKind::Cli, vault.as_deref()) {
                    Ok((j, true)) => println!("+ {} {}", j.id, f.display()),
                    Ok((j, false)) => println!("= {} déjà en file ({})", j.id, f.display()),
                    Err(err) => {
                        failed += 1;
                        eprintln!("✗ {} : {err}", f.display());
                    }
                }
            }
            if failed > 0 {
                bail!("{failed} fichier(s) n'ont pas été ajoutés");
            }
        }
        Cmd::Text { title, vault, pipeline } => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s)?;
            let (j, created) = e.submit_text(&title, &s, vault.as_deref(), pipeline.as_deref())?;
            out(json, &j, || println!("{} {}", if created { "+" } else { "=" }, j.id));
        }
        Cmd::Run { max } => {
            let n = e.run_until_idle(max)?;
            println!("{n} job(s) traité(s)");
            for scope in e.queue.paused_scopes()? {
                if let PauseScope::Provider(id) = scope {
                    eprintln!("Fournisseur {id} en pause. Reprise : vk resume provider:{id}");
                }
            }
        }
        Cmd::Capture(a) => capture::cmd_capture(&e, json, &a)?,
        Cmd::Context(a) => capture::run_context(&a, Some(&e))?,
        Cmd::Guard => unreachable!("traité avant l'ouverture du moteur"),
        Cmd::Daemon => {
            let rx = e.subscribe();
            let _h = e.spawn_daemon()?;
            let _thermal = e.spawn_thermal(Box::new(vk_system::OsProbe::new()));
            println!("vault-keeper : watchers actifs (Ctrl+C pour arrêter)");
            for ev in rx {
                match ev {
                    Event::JobUpdated { job } => print_job(&job),
                    Event::Log { level, message } => println!("[{level}] {message}"),
                    Event::Egress { record } => println!("[réseau] {} → {} ({})", record.provider, record.host, record.reason),
                    _ => {}
                }
            }
        }
        Cmd::Thermal { mode } => {
            let status = match mode {
                Some(m) => {
                    let mode = serde_json::from_value(serde_json::Value::String(m.clone()))
                        .with_context(|| format!("mode inconnu {m} (performance, balanced, quiet, auto)"))?;
                    e.set_thermal_mode(mode)?
                }
                None => {
                    // Un processus court n'a pas d'historique : deux mesures espacées (la charge CPU en exige deux).
                    e.set_system_probe(Box::new(vk_system::OsProbe::new()));
                    e.thermal_tick()?;
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    e.thermal_tick()?;
                    e.thermal_status()
                }
            };
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
        Cmd::Queue { state, limit } => {
            let st = state.as_deref().map(|s| JobState::parse(s).with_context(|| format!("état inconnu {s}"))).transpose()?;
            let jobs = e.queue.list(st, limit)?;
            out(json, &jobs, || jobs.iter().for_each(print_job));
        }
        Cmd::Review { action } => match action {
            ReviewCmd::List => {
                let jobs = e.queue.list(Some(JobState::NeedsReview), 500)?;
                out(json, &jobs, || jobs.iter().for_each(print_job));
            }
            ReviewCmd::Show { job } => {
                let plan = e.plan_of(&job)?.context("aucun plan")?;
                let pv = e.preview(&job)?;
                out(json, &(plan.clone(), pv.clone()), || {
                    println!("Confiance {:.2} — {}", plan.confidence, plan.rationale);
                    for p in &pv {
                        println!("\n── {} {} ──", p.op, p.path);
                        println!("{}", p.after);
                    }
                    if let Ok(Some(pr)) = e.prompt_of(&job) {
                        println!("\n── prompt envoyé ({} caractères) ──", pr.chars().count());
                    }
                });
            }
            ReviewCmd::Approve { job } => print_job(&e.approve(&job, None)?),
            ReviewCmd::Reject { job } => e.reject(&job)?,
            ReviewCmd::Inbox { job } => print_job(&e.send_to_inbox(&job)?),
        },
        Cmd::Retry { job: Some(job), .. } => e.retry(&job)?,
        Cmd::Retry { job: None, failed: true } => {
            let n = e.retry_failed()?;
            out(json, &serde_json::json!({ "relances": n }), || println!("{n} jobs relancés"));
        }
        Cmd::Retry { job: None, failed: false } => {
            bail!("indiquez un job (`vk retry <job>`) ou `--failed` pour relancer tous les échecs");
        }
        Cmd::Cancel { job } => e.cancel(&job)?,
        Cmd::Purge { job } => {
            let r = e.purge(&job)?;
            println!(
                "purgé : {} écriture(s) annulée(s), archive {}",
                r.reverted,
                if r.archive_removed { "supprimée" } else { "conservée" }
            );
            if let Some(n) = &r.archive_note {
                println!("note archive : {n}");
            }
            for k in &r.kept {
                println!("conservée (modifiée depuis) : {k}");
            }
        }
        Cmd::Undo { job, hours } => {
            let (n, conflicts) = match (job, hours) {
                (Some(j), _) => e.undo_job(&j)?,
                (None, Some(h)) => e.undo_since_hours(h)?,
                _ => bail!("préciser un job ou --hours N"),
            };
            println!("{n} écriture(s) annulée(s)");
            for c in conflicts {
                println!("⚠ {c} modifié depuis : non annulé (vérifiez à la main)");
            }
        }
        Cmd::Pause { scope } => {
            let s = parse_scope(scope.as_deref())?;
            e.set_pause(s.clone(), true)?;
            println!("⏸ {}", s.key());
        }
        Cmd::Resume { scope } => {
            let s = parse_scope(scope.as_deref())?;
            e.set_pause(s.clone(), false)?;
            println!("▶ {}", s.key());
        }
        Cmd::Secrets { action } => match action {
            SecretCmd::Set { provider } => {
                if e.profile().provider(&provider).is_none() {
                    bail!("fournisseur inconnu dans le profil : {provider}");
                }
                let key = if atty_stdin() {
                    rpassword::prompt_password(format!("Clé pour {provider} (masquée) : "))?
                } else {
                    let mut s = String::new();
                    std::io::stdin().read_line(&mut s)?;
                    s
                };
                e.secrets().set(&provider, key.trim())?;
                println!("✓ clé enregistrée dans le trousseau de l'OS (jamais sur disque en clair)");
            }
            SecretCmd::Delete { provider } => e.secrets().delete(&provider)?,
            SecretCmd::Has { provider } => println!("{}", e.secrets().has(&provider)),
        },
        Cmd::TestProvider { id } => {
            let u = e.test_provider(&id)?;
            out(json, &u, || {
                println!("✓ {} répond ({} ms, {} tokens{})", id, u.latency_ms, u.total_tokens(), if u.measured { "" } else { ", estimés" })
            });
        }
        Cmd::Lint { vault } => {
            let v = vault_or_default(&e, vault)?;
            let r = e.lint(&v)?;
            out(json, &r, || {
                println!("{} notes, {} problème(s)", r.notes, r.issues());
                for (n, m) in &r.missing_fields {
                    println!("  champs manquants {n} : {}", m.join(", "));
                }
                for (n, l) in &r.broken_links {
                    println!("  lien cassé {n} → [[{l}]]");
                }
                for n in &r.orphans {
                    println!("  orpheline {n}");
                }
                for n in &r.outside_allowed {
                    println!("  hors dossiers autorisés {n}");
                }
                for (n, h) in &r.duplicate_sections {
                    println!("  sections dupliquées {n} : {}", h.join(" | "));
                }
            });
        }
        Cmd::Garden { vault } => {
            let v = vault_or_default(&e, vault)?;
            println!("{} fichier(s) mis à jour (annulable : vk undo --hours 1)", e.garden(&v)?);
        }
        Cmd::Backup { vault, no_push } => {
            let r = e.backup(vault.as_deref(), !no_push)?;
            out(json, &r, || {
                if r.is_empty() {
                    println!("aucun coffre avec git_backup = true");
                }
                for b in &r {
                    println!("{:<16} {}", b.vault, b.summary());
                }
            });
        }
        Cmd::Audit { limit } => {
            let r = e.queue.list_egress(limit)?;
            out(json, &r, || {
                for x in &r {
                    println!(
                        "{} {:<5} {:<12} {:<28} ↑{} ↓{} {} {}",
                        x.at,
                        if x.allowed { "OK" } else { "REFUS" },
                        x.provider,
                        x.host,
                        x.bytes_out,
                        x.bytes_in,
                        &x.payload_sha256[..12.min(x.payload_sha256.len())],
                        x.reason
                    );
                }
            });
        }
        Cmd::RouteTest { name, content } => {
            let d = e.route_test(&name, &content, None)?;
            out(json, &d, || println!("{d:?}"));
        }
        Cmd::ImportKbConfig { path, force, .. } => {
            import_kb_config(&path, Some((&e, force)))?;
        }
        Cmd::Profile { action } => match action {
            ProfileCmd::Show => println!("{}", e.profile().to_toml()?),
            ProfileCmd::Export { path } => {
                export_profile(&e.profile(), &path)?;
                println!("✓ exporté (sans secret) : {}", path.display());
            }
            ProfileCmd::Import { path, force } => {
                if e.paths.profile().exists() && !force {
                    bail!("un profil existe déjà : --force pour le remplacer");
                }
                e.set_profile(Profile::load(&path)?)?;
                println!("✓ importé. Ressaisis les clés API : vk secrets set <id>");
            }
            ProfileCmd::Validate { path } => {
                let p = match path {
                    Some(p) => Profile::load(&p)?,
                    None => e.profile(),
                };
                let errs = p.validate();
                if errs.is_empty() {
                    println!("✓ profil valide");
                } else {
                    for x in &errs {
                        println!("✗ {x}");
                    }
                    std::process::exit(1);
                }
            }
        },
        Cmd::Search { query, vault, limit } => search::cmd_search(&e, json, &query, vault, limit)?,
        Cmd::Reindex { vault } => search::cmd_reindex(&e, json, vault)?,
        Cmd::Sync { watcher, run } => {
            let r = e.sync_watcher(&watcher)?;
            let done = if run { Some(e.run_until_idle(usize::MAX)?) } else { None };
            out(json, &serde_json::json!({ "report": r, "processed": done }), || {
                println!(
                    "{} fichier(s) éligible(s) : {} mis en file, {} inchangé(s), {} en échec",
                    r.scanned, r.enqueued, r.unchanged, r.failed
                );
                if let Some(n) = done {
                    println!("{n} job(s) traité(s)");
                }
            });
        }
        Cmd::Doctor { bundle } => doctor(&e, bundle)?,
    }
    Ok(())
}

fn atty_stdin() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}

fn export_profile(p: &Profile, path: &Path) -> Result<()> {
    // `save` valide (refuse un secret) et écrit de façon atomique.
    p.save(path)?;
    Ok(())
}

fn auto_vacuum_label(v: u32) -> &'static str {
    match v {
        0 => "none",
        1 => "full",
        2 => "incremental",
        _ => "unknown",
    }
}

fn format_storage_stats(stats: &vk_queue::StorageStats) -> String {
    let total_bytes = stats.page_count.saturating_mul(stats.page_size);
    let by_state = if stats.artifacts_by_state.is_empty() {
        "aucun".to_string()
    } else {
        stats.artifacts_by_state.iter().map(|(st, bytes)| format!("{st}={bytes} B")).collect::<Vec<_>>().join(", ")
    };
    format!(
        "pages={} ({total_bytes} B), freelist={}, auto_vacuum={} ({}), artefacts par état : {by_state}",
        stats.page_count,
        stats.freelist_count,
        auto_vacuum_label(stats.auto_vacuum),
        stats.auto_vacuum
    )
}

fn app_updates_notice(p: &Profile) -> Option<&'static str> {
    p.app.updates.then_some(
        "app.updates = true : ce réglage est actuellement réservé et ne déclenche aucune mise à jour automatique — les mises à jour s'effectuent manuellement via GitHub Releases",
    )
}

fn format_hook_diag_notice(summary: &capture::HookDiagSummary) -> Option<String> {
    if summary.failure_count == 0 {
        return None;
    }
    let breakdown = summary.by_status.iter().map(|(st, n)| format!("{st}={n}")).collect::<Vec<_>>().join(", ");
    Some(format!("{} incident(s) récent(s) dans {} ({breakdown})", summary.failure_count, summary.path.display()))
}

fn doctor_bundle_json(e: &Engine) -> Result<serde_json::Value> {
    let p = e.profile();
    let status = e.status()?;
    let ocr = vk_agents::tools::ocr_status();
    let storage_stats = e.queue.storage_stats().ok();
    let hook_diagnostics = capture::summarize_hook_diagnostics(&e.paths);
    let log_file = e.paths.logs_dir.join("vk.log");
    let recent_logs: Vec<String> = std::fs::read_to_string(&log_file)
        .map(|s| s.lines().rev().take(80).map(String::from).collect::<Vec<_>>().into_iter().rev().collect())
        .unwrap_or_default();
    Ok(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "profile_exists": e.paths.profile().exists(),
        "profile_errors": p.validate(),
        "counts": status.counts,
        "failed_open": status.failed_open,
        "storage_stats": storage_stats,
        "app_updates_notice": app_updates_notice(&p),
        "hook_diagnostics": hook_diagnostics,
        "vaults": p.vaults_health(),
        "providers": status.providers,
        "tools": vk_agents::tools::available(),
        "agent_sandbox": vk_agents::agent_sandbox_label(),
        "ocr": { "tesseract": ocr.tesseract, "fra": ocr.fra },
        "legacy_coexistence": detect_legacy_coexistence(),
        "recent_logs": recent_logs,
    }))
}

fn doctor(e: &Engine, bundle: bool) -> Result<()> {
    if bundle {
        let report = doctor_bundle_json(e)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    let mut ok = true;
    let mut line = |good: bool, msg: String| {
        println!("{} {msg}", if good { "✓" } else { "✗" });
        ok &= good;
    };
    let p = e.profile();
    line(e.paths.profile().exists(), format!("profil : {}", e.paths.profile().display()));
    let errs = p.validate();
    line(errs.is_empty(), format!("profil valide{}", if errs.is_empty() { String::new() } else { format!(" : {}", errs.join(" ; ")) }));
    line(!p.vaults.is_empty(), format!("{} coffre(s) configuré(s)", p.vaults.len()));
    for v in &p.vaults {
        let r = v.root();
        let writable = std::fs::metadata(&r).map(|m| !m.permissions().readonly()).unwrap_or(false);
        line(r.is_dir() && writable, format!("coffre {} : {} {}", v.id, r.display(), if r.is_dir() { "" } else { "(introuvable)" }));
    }
    for w in &p.watchers {
        line(w.root().is_dir(), format!("watcher {} : {}", w.id, w.root().display()));
    }
    for pc in &p.providers {
        match pc.kind {
            ProviderKind::Api => line(e.secrets().has(&pc.id), format!("{} : clé dans le trousseau", pc.id)),
            ProviderKind::Agent => {
                let command = pc.command.as_deref().unwrap_or("");
                let sandbox = vk_agents::agent_sandbox_label();
                line(
                    vk_agents::which(command).is_some() && sandbox.is_some(),
                    format!("{} : commande « {command} », confinement {}", pc.id, sandbox.unwrap_or("indisponible")),
                );
            }
            ProviderKind::Local => line(
                true,
                format!("{} : local ({}) — testez avec `vk test-provider {}`", pc.id, pc.base_url.clone().unwrap_or_default(), pc.id),
            ),
        }
    }
    for (t, present) in vk_agents::tools::available() {
        if !t.starts_with("ocr") {
            println!("{} outil optionnel {t}", if present { "✓" } else { "·" });
        }
    }
    // OCR : tesseract + données françaises ; rasterisation des PDF intégrée (hayro, Rust pur).
    let ocr = vk_agents::tools::ocr_status();
    match &ocr.tesseract {
        Some(v) => println!("✓ OCR : tesseract ({v})"),
        None => println!("✗ OCR : tesseract absent"),
    }
    println!("{} OCR : données de langue française (fra)", if ocr.fra { "✓" } else { "✗" });
    println!("✓ OCR : rasterisation des PDF intégrée (hayro)");
    if ocr.tesseract.is_none() || !ocr.fra {
        println!("  → pour activer l'OCR : {} (puis `vk retry --failed`)", vk_agents::tools::OCR_INSTALL_HINT);
    }
    println!("{} git (snapshots optionnels)", if vk_agents::which("git").is_some() { "✓" } else { "·" });
    println!("· agents détectés : {:?}", vk_agents::detect_agents().iter().map(|a| a.0.clone()).collect::<Vec<_>>());
    println!("· presets : {}", presets_dir().display());
    println!("· données : {}", e.paths.data_dir.display());
    match e.queue.storage_stats() {
        Ok(stats) => println!("· stockage SQLite : {}", format_storage_stats(&stats)),
        Err(err) => println!("! stockage SQLite : indisponible ({err})"),
    }
    if let Some(notice) = app_updates_notice(&p) {
        println!("! {notice}");
    }
    if let Some(summary) = capture::summarize_hook_diagnostics(&e.paths) {
        if let Some(notice) = format_hook_diag_notice(&summary) {
            println!("! diagnostics hooks : {notice}");
        }
    }
    for w in detect_legacy_coexistence() {
        println!("! coexistence legacy : {w}");
    }
    if !ok {
        std::process::exit(1);
    }
    Ok(())
}

/// Détecte si les anciens jobs launchd ou hooks Python (`lifecycle.sh`) sont encore branchés
/// en parallèle de Vault Keeper (risque de double écriture sur les coffres).
fn detect_legacy_coexistence() -> Vec<String> {
    let mut warns = vec![];
    let launch_dir = vk_config::expand_home("~/Library/LaunchAgents");
    if let Ok(rd) = std::fs::read_dir(&launch_dir) {
        let plists: Vec<String> = rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".plist") && n.contains(".obsidian."))
            .collect();
        if !plists.is_empty() {
            warns.push(format!(
                "{} plist(s) launchd legacy présent(s) dans {} ({}) — pensez à les décharger (`launchctl bootout`) avant d'activer `vk daemon`",
                plists.len(),
                launch_dir.display(),
                plists.join(", ")
            ));
        }
    }
    let claude_settings = vk_config::expand_home("~/.claude/settings.json");
    if let Ok(txt) = std::fs::read_to_string(&claude_settings) {
        if txt.contains("lifecycle.sh") {
            warns.push(format!(
                "{} référence encore `lifecycle.sh` (pipeline Python legacy) — lancez `agent-config/hooks/install-vk-hooks.sh` pour basculer",
                claude_settings.display()
            ));
        }
    }
    warns
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;

    #[test]
    fn doctor_helpers_cover_storage_updates_and_hook_diagnostics() {
        let stats = vk_queue::StorageStats {
            page_count: 10,
            freelist_count: 2,
            page_size: 4096,
            auto_vacuum: 2,
            artifacts_by_key: vec![("raw".into(), 512)],
            artifacts_by_state: vec![("queued".into(), 512), ("applied".into(), 128)],
        };
        let rendered = format_storage_stats(&stats);
        assert!(rendered.contains("pages=10 (40960 B)"), "{rendered}");
        assert!(rendered.contains("freelist=2"), "{rendered}");
        assert!(rendered.contains("auto_vacuum=incremental (2)"), "{rendered}");
        assert!(rendered.contains("queued=512 B, applied=128 B"), "{rendered}");

        let p_default = Profile::parse("version = 2\n").unwrap();
        assert!(app_updates_notice(&p_default).is_none());
        let p_updates = Profile::parse("version = 2\n[app]\nupdates = true\n").unwrap();
        let notice = app_updates_notice(&p_updates).unwrap();
        assert!(notice.contains("app.updates") && notice.contains("GitHub Releases"), "{notice}");

        let d = tempfile::tempdir().unwrap();
        let paths = AppPaths::under(&d.path().join("vk-home"));
        capture::record_hook_diag(&paths, "claude", "Stop", "queued", Some("job1"));
        capture::record_hook_diag(&paths, "claude", "Stop", "skipped", Some("below_threshold"));
        let clean = capture::summarize_hook_diagnostics(&paths).unwrap();
        assert!(format_hook_diag_notice(&clean).is_none());

        capture::record_hook_diag(&paths, "codex", "Stop", "unknown_transcript_format", None);
        capture::record_hook_diag(&paths, "codex", "Stop", "engine_unavailable", None);
        let with_failures = capture::summarize_hook_diagnostics(&paths).unwrap();
        let diag_line = format_hook_diag_notice(&with_failures).unwrap();
        assert!(diag_line.contains("2 incident(s) récent(s)"), "{diag_line}");
        assert!(diag_line.contains("engine_unavailable=1"), "{diag_line}");
        assert!(diag_line.contains("unknown_transcript_format=1"), "{diag_line}");
    }

    #[test]
    fn doctor_bundle_includes_storage_updates_notice_and_hook_diag_summary() {
        let d = tempfile::tempdir().unwrap();
        let vault = d.path().join("Mem");
        std::fs::create_dir_all(&vault).unwrap();
        let paths = AppPaths::under(&d.path().join("vk-home"));
        paths.ensure().unwrap();
        let profile = format!("version = 2\n[app]\nupdates = true\n[[vaults]]\nid = 'mem'\npath = '{}'\n", vault.display());
        std::fs::write(paths.profile(), profile).unwrap();
        capture::record_hook_diag(&paths, "codex", "Stop", "missing_transcript_path", None);

        let e = Engine::open(paths, presets_dir(), Arc::new(vk_secrets::MemoryStore::default())).unwrap();
        let bundle = doctor_bundle_json(&e).unwrap();
        assert!(bundle["storage_stats"]["page_count"].as_u64().unwrap_or(0) > 0);
        assert!(bundle["app_updates_notice"].as_str().unwrap().contains("GitHub Releases"));
        assert_eq!(bundle["hook_diagnostics"]["failure_count"].as_u64(), Some(1));
    }
}
