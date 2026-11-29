//! Shell Tauri : commandes IPC **minces** (aucune logique métier ici), tray,
//! raccourci global de pause, notifications discrètes, pont d'événements.
//!
//! Sécurité : aucune commande ne renvoie de clé API ; le front n'a accès à
//! aucun plugin http/shell/fs (voir `capabilities/default.json` et la CSP).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use vk_config::{AppPaths, Profile};
use vk_engine::{Engine, PurgeReport, Status};
use vk_onboarding::{Answer, Questionnaire};
use vk_types::*;

mod tray;

struct AppState {
    engine: Arc<Engine>,
    daemon: Mutex<DaemonState>,
    /// Fil d'échantillonnage thermique : arrêté à la destruction de l'état de l'app.
    _thermal: vk_engine::thermal::ThermalHandle,
}

#[derive(Default)]
struct DaemonState {
    handle: Option<vk_engine::vk_watch_handle::Handle>,
    error: Option<String>,
}

type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

fn restart_daemon(s: &AppState) -> R<()> {
    let mut daemon = s.daemon.lock().map_err(e)?;
    let result = if let Some(handle) = daemon.handle.as_mut() {
        handle.reload_watchers()
    } else if !s.engine.profile().vaults.is_empty() {
        s.engine.spawn_daemon().map(|handle| daemon.handle = Some(handle))
    } else {
        Ok(())
    };
    daemon.error = result.as_ref().err().map(|error| format!("démon d'ingestion : {error}"));
    result.map_err(e)
}

// ------------------------------------------------------------------ commandes

#[tauri::command]
fn status(s: State<'_, AppState>) -> R<Status> {
    let mut status = s.engine.status().map_err(e)?;
    if let Some(error) = &s.daemon.lock().map_err(e)?.error {
        status.profile_errors.push(error.clone());
    }
    Ok(status)
}

#[tauri::command]
fn list_jobs(s: State<'_, AppState>, state: Option<JobState>, limit: Option<usize>) -> R<Vec<Job>> {
    s.engine.queue.list(state, limit.unwrap_or(200).min(2000)).map_err(e)
}

#[tauri::command]
fn submit_paths(s: State<'_, AppState>, paths: Vec<String>, vault: Option<String>) -> R<Vec<Job>> {
    let mut out = vec![];
    let mut dirs = vec![];
    for p in paths.into_iter().take(1000) {
        let pb = PathBuf::from(&p);
        if pb.is_dir() {
            dirs.push(p);
            continue;
        }
        match s.engine.submit_file(&pb, SourceKind::Drop, vault.as_deref()) {
            Ok((j, _)) => out.push(j),
            Err(err) => s.engine.hub.log("warn", format!("{p} : {err}")),
        }
    }
    if !dirs.is_empty() {
        let msg = format!("{} dossier(s) ignoré(s) : ajoute un dossier dans l'écran Sources pour le surveiller", dirs.len());
        s.engine.hub.log("warn", msg.clone());
        if out.is_empty() {
            return Err(msg);
        }
    }
    Ok(out)
}

#[tauri::command]
fn submit_text(s: State<'_, AppState>, title: String, text: String, vault: Option<String>) -> R<Job> {
    s.engine.submit_text(&title, &text, vault.as_deref(), None).map(|(j, _)| j).map_err(e)
}

#[tauri::command]
fn preview(s: State<'_, AppState>, job: String) -> R<Vec<OpPreview>> {
    s.engine.preview(&job).map_err(e)
}

#[tauri::command]
fn plan_of(s: State<'_, AppState>, job: String) -> R<Option<WritePlan>> {
    s.engine.plan_of(&job).map_err(e)
}

#[tauri::command]
fn prompt_of(s: State<'_, AppState>, job: String) -> R<Option<String>> {
    s.engine.prompt_of(&job).map_err(e)
}

#[tauri::command]
async fn review_snapshot(s: State<'_, AppState>, job: String) -> R<vk_engine::ReviewSnapshot> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.review_snapshot(&job)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn approve(s: State<'_, AppState>, job: String, plan: Option<WritePlan>, expected_revision: Option<String>) -> R<Job> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.approve_review(&job, plan, expected_revision.as_deref())).await.map_err(e)?.map_err(e)
}

#[tauri::command]
fn reject(s: State<'_, AppState>, job: String) -> R<()> {
    s.engine.reject(&job).map_err(e)
}

#[tauri::command]
async fn send_to_inbox(s: State<'_, AppState>, job: String, expected_revision: Option<String>) -> R<Job> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.send_review_to_inbox(&job, expected_revision.as_deref())).await.map_err(e)?.map_err(e)
}

#[tauri::command]
fn ack_jobs(s: State<'_, AppState>, ids: Vec<String>, acked: bool) -> R<usize> {
    s.engine.ack_jobs(&ids, acked).map_err(e)
}

#[tauri::command]
fn list_open_failures(s: State<'_, AppState>, limit: Option<usize>) -> R<Vec<Job>> {
    s.engine.list_open_failures(limit.unwrap_or(2000).min(2000)).map_err(e)
}

#[tauri::command]
fn mark_notifications_seen(s: State<'_, AppState>, at: Option<String>) -> R<()> {
    s.engine.mark_notifications_seen(at).map_err(e)
}

#[tauri::command]
fn retry(s: State<'_, AppState>, job: String) -> R<()> {
    s.engine.retry(&job).map_err(e)
}

/// Relance tous les jobs échoués (et ignorés faute d'outil local) ; renvoie leur nombre.
#[tauri::command]
fn retry_failed(s: State<'_, AppState>) -> R<usize> {
    s.engine.retry_failed().map_err(e)
}

#[tauri::command]
fn cancel(s: State<'_, AppState>, job: String) -> R<()> {
    s.engine.cancel(&job).map_err(e)
}

#[tauri::command]
async fn purge(s: State<'_, AppState>, job: String) -> R<PurgeReport> {
    // Hors du fil principal : la purge attend le verrou d'écriture du pipeline.
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.purge(&job)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn history(s: State<'_, AppState>, limit: Option<usize>) -> R<Vec<HistoryEntry>> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.history(limit.unwrap_or(50).clamp(1, 500))).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn history_diff(s: State<'_, AppState>, job: String, path: String) -> R<HistoryDiff> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.history_diff(&job, &path)).await.map_err(e)?.map_err(e)
}

/// Ouvre une note écrite par `job` dans Obsidian. Le chemin est validé contre le journal du job
/// (par le moteur) et l'URL doit être un `obsidian://open?` ; l'ouverture est faite côté Rust
/// uniquement (aucune permission `opener:*` n'est donnée à la fenêtre).
#[tauri::command]
fn open_in_obsidian(app: AppHandle, s: State<'_, AppState>, job: String, path: String) -> R<()> {
    let url = s.engine.obsidian_url_for(&job, &path).map_err(e)?;
    if !url.starts_with("obsidian://open?") {
        return Err("URL Obsidian invalide".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(e)
}

#[tauri::command]
fn set_priority(s: State<'_, AppState>, job: String, priority: i32) -> R<()> {
    s.engine.set_priority(&job, priority).map_err(e)
}

#[tauri::command]
async fn undo_job(s: State<'_, AppState>, job: String) -> R<(usize, Vec<String>)> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.undo_job(&job)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn undo_hours(s: State<'_, AppState>, hours: i64) -> R<(usize, Vec<String>)> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.undo_since_hours(hours.clamp(1, 24 * 90))).await.map_err(e)?.map_err(e)
}

#[tauri::command]
fn set_pause(s: State<'_, AppState>, scope: PauseScope, paused: bool) -> R<()> {
    s.engine.set_pause(scope, paused).map_err(e)
}

#[tauri::command]
fn toggle_provider(s: State<'_, AppState>, id: String, enabled: bool) -> R<()> {
    s.engine.toggle_provider(&id, enabled).map_err(e)
}

#[tauri::command]
fn thermal_status(s: State<'_, AppState>) -> system::ThermalStatus {
    s.engine.thermal_status()
}

#[tauri::command]
fn set_thermal_mode(s: State<'_, AppState>, mode: system::ThermalMode) -> R<system::ThermalStatus> {
    s.engine.set_thermal_mode(mode).map_err(e)
}

/// Explique le routage d'un texte (classification, route, action, coût estimé) : aucun appel LLM.
#[tauri::command]
fn explain_route(
    s: State<'_, AppState>,
    file_name: String,
    text: String,
    vault: Option<String>,
) -> R<vk_engine::actions::RouteExplanation> {
    s.engine.explain_route(&file_name, &text, vault.as_deref()).map_err(e)
}

/// Analyse en lecture seule du dossier choisi pour le coffre (onboarding).
#[tauri::command]
async fn scan_vault_path(path: String) -> R<vk_types::VaultScan> {
    tauri::async_runtime::spawn_blocking(move || vk_onboarding::scan_vault_path(&path)).await.map_err(e)
}

#[tauri::command]
async fn detect_llms(s: State<'_, AppState>) -> R<LlmDetection> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.detect_llms()).await.map_err(e)
}

#[tauri::command]
fn get_profile(s: State<'_, AppState>) -> R<String> {
    s.engine.profile().to_toml().map_err(e)
}

#[tauri::command]
fn save_profile(s: State<'_, AppState>, toml: String) -> R<()> {
    let p = Profile::parse(&toml).map_err(e)?;
    s.engine.set_profile(p).map_err(e)?;
    restart_daemon(&s)
}

#[tauri::command]
fn profile_json(s: State<'_, AppState>) -> R<Profile> {
    Ok(s.engine.profile())
}

#[tauri::command]
fn save_profile_json(s: State<'_, AppState>, profile: Profile) -> R<()> {
    s.engine.set_profile(profile).map_err(e)?;
    restart_daemon(&s)
}

// ------------------------------------------------------------ coffres (multi-coffres)

/// Un dossier est-il un coffre, ou en contient-il plusieurs ? (lecture seule)
#[tauri::command]
async fn detect_vaults(s: State<'_, AppState>, path: String) -> R<vk_config::VaultDetection> {
    let p = s.engine.profile();
    tauri::async_runtime::spawn_blocking(move || vk_config::vaults::detect_vaults(&p, &path)).await.map_err(e)
}

#[tauri::command]
fn vaults_health(s: State<'_, AppState>) -> Vec<vk_config::VaultHealth> {
    s.engine.profile().vaults_health()
}

#[derive(serde::Deserialize)]
struct NewVault {
    id: String,
    path: String,
    #[serde(default)]
    folders: Vec<String>,
}

/// Ajoute des coffres existants (profil seul : aucun fichier touché).
#[tauri::command]
fn add_vaults(s: State<'_, AppState>, vaults: Vec<NewVault>) -> R<Profile> {
    let mut p = s.engine.profile();
    for v in vaults.into_iter().take(50) {
        p.add_vault(vk_config::VaultCfg::new_existing(&v.id, &v.path, &v.folders)).map_err(e)?;
    }
    s.engine.set_profile(p).map_err(e)?;
    restart_daemon(&s)?;
    Ok(s.engine.profile())
}

#[tauri::command]
fn rename_vault(s: State<'_, AppState>, old: String, new: String) -> R<Profile> {
    s.engine.rename_vault(&old, &new).map_err(e)?;
    restart_daemon(&s)?;
    Ok(s.engine.profile())
}

/// Retire un coffre du profil (refusé tant qu'une source y mène ; aucun fichier touché).
#[tauri::command]
fn remove_vault(s: State<'_, AppState>, id: String) -> R<Profile> {
    let mut p = s.engine.profile();
    p.remove_vault(&id).map_err(e)?;
    s.engine.set_profile(p).map_err(e)?;
    restart_daemon(&s)?;
    Ok(s.engine.profile())
}

/// Écriture seule : la clé va au trousseau ; aucune commande ne la relit.
#[tauri::command]
fn set_secret(s: State<'_, AppState>, provider: String, key: String) -> R<()> {
    if s.engine.profile().provider(&provider).is_none() {
        return Err(format!("fournisseur inconnu : {provider}"));
    }
    s.engine.set_secret(&provider, &key).map_err(e)
}

#[tauri::command]
fn delete_secret(s: State<'_, AppState>, provider: String) -> R<()> {
    s.engine.delete_secret(&provider).map_err(e)
}

#[tauri::command]
async fn test_provider(s: State<'_, AppState>, id: String) -> R<Usage> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.test_provider(&id)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
fn recent_usage(s: State<'_, AppState>, limit: usize) -> R<Vec<Usage>> {
    s.engine.queue.recent_usage(limit.min(5000)).map_err(e)
}

#[tauri::command]
fn audit(s: State<'_, AppState>, limit: usize) -> R<Vec<EgressRecord>> {
    s.engine.queue.list_egress(limit.min(5000)).map_err(e)
}

#[tauri::command]
async fn lint(s: State<'_, AppState>, vault: String) -> R<vk_garden::LintReport> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.lint(&vault)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn garden(s: State<'_, AppState>, vault: String) -> R<usize> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.garden(&vault)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
async fn search_notes(s: State<'_, AppState>, query: String, vault: Option<String>, limit: Option<usize>) -> R<Vec<vk_queue::SearchHit>> {
    let eng = s.engine.clone();
    let lim = limit.unwrap_or(10).clamp(1, 100);
    tauri::async_runtime::spawn_blocking(move || eng.search(&query, vault.as_deref(), lim)).await.map_err(e)?.map_err(e)
}

/// Ouvre une note trouvée par la recherche (coffre + chemin relatif). Le moteur
/// vérifie que la note existe dans la jail du coffre ; schéma `obsidian://` seul.
#[tauri::command]
fn open_note(app: AppHandle, s: State<'_, AppState>, vault: String, path: String) -> R<()> {
    let url = s.engine.obsidian_url_for_note(&vault, &path).map_err(e)?;
    if !url.starts_with("obsidian://open?") {
        return Err("URL Obsidian invalide".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(e)
}

/// Lit le contenu Markdown brut d'une note du coffre (lecture seule, bornée par la jail).
#[tauri::command]
async fn read_note(s: State<'_, AppState>, vault: String, path: String) -> R<String> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.read_note(&vault, &path)).await.map_err(e)?.map_err(e)
}

/// Capture Web opt-in (`app.allow_url_fetch = true`, HTTPS uniquement, auditée).
#[tauri::command]
async fn clip_url(s: State<'_, AppState>, url: String, vault: Option<String>) -> R<vk_types::Job> {
    let eng = s.engine.clone();
    let (j, _) = tauri::async_runtime::spawn_blocking(move || eng.clip_url(&url, vault.as_deref())).await.map_err(e)?.map_err(e)?;
    Ok(j)
}

/// Sauvegarde Git locale des coffres (`git_snapshot = true`, ou un coffre précis).
#[tauri::command]
async fn backup_vaults(s: State<'_, AppState>, vault: Option<String>) -> R<Vec<String>> {
    let eng = s.engine.clone();
    let reps = tauri::async_runtime::spawn_blocking(move || eng.backup(vault.as_deref(), false)).await.map_err(e)?.map_err(e)?;
    Ok(reps.into_iter().map(|r| format!("{} : {:?}", r.vault, r.outcome)).collect())
}

#[tauri::command]
async fn reindex_notes(s: State<'_, AppState>, vault: Option<String>) -> R<usize> {
    let eng = s.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.reindex(vault.as_deref())).await.map_err(e)?.map_err(e)
}

/// Graphe réel des coffres pour le Cortex (Option A : notes, dossiers, vrais wikilinks).
#[tauri::command]
async fn cortex_graph(s: State<'_, AppState>, max_nodes: Option<usize>) -> R<vk_engine::CortexGraphData> {
    let eng = s.engine.clone();
    let cap = max_nodes.unwrap_or(260).clamp(24, 600);
    tauri::async_runtime::spawn_blocking(move || eng.cortex_graph(cap)).await.map_err(e)?.map_err(e)
}

#[tauri::command]
fn route_test(s: State<'_, AppState>, name: String, content: String) -> R<vk_route::RouteDecision> {
    s.engine.route_test(&name, &content, None).map_err(e)
}

fn questionnaire_of(s: &AppState) -> R<Questionnaire> {
    let t = std::fs::read_to_string(s.engine.presets_dir.join("questionnaire.yaml")).map_err(e)?;
    Questionnaire::parse(&t).map_err(e)
}

#[tauri::command]
fn questionnaire(s: State<'_, AppState>) -> R<Vec<vk_onboarding::Question>> {
    Ok(questionnaire_of(&s)?.questions)
}

/// Construit et enregistre le profil ; renvoie le contenu de CUSTOM_NEEDS.md s'il y a lieu.
#[tauri::command]
fn finish_onboarding(s: State<'_, AppState>, answers: BTreeMap<String, Answer>) -> R<Option<String>> {
    let q = questionnaire_of(&s)?;
    let cur = s.engine.profile();
    let base = (!cur.vaults.is_empty()).then_some(&cur);
    let mut p = q.build_profile(&answers, &s.engine.presets_dir, base).map_err(e)?;
    vk_onboarding::detect_folders(&mut p);
    s.engine.set_profile(p.clone()).map_err(e)?;
    restart_daemon(&s)?;
    if let Some(Answer::Free(need)) = answers.get(vk_onboarding::CUSTOM_NEEDS_ID) {
        if !need.trim().is_empty() {
            let docs = vk_onboarding::extending_index(&s.engine.presets_dir.join("../docs/extending"));
            let md = vk_onboarding::custom_needs_md(need, &p, &docs);
            vk_onboarding::write_custom_needs(&s.engine.paths.config_dir.join("CUSTOM_NEEDS.md"), &md).map_err(e)?;
            return Ok(Some(md));
        }
    }
    Ok(None)
}

/// Presets d'usage (règles préfaites) et leur état par rapport au profil courant.
#[tauri::command]
fn list_presets(s: State<'_, AppState>) -> R<Vec<vk_types::PresetInfo>> {
    vk_onboarding::list_usage_presets(&s.engine.presets_dir, &s.engine.profile()).map_err(e)
}

/// Ce que l'ajout d'un preset changerait (aucune écriture).
#[tauri::command]
fn preview_preset(s: State<'_, AppState>, id: String) -> R<vk_types::PresetDiff> {
    vk_onboarding::preview_usage_preset(&s.engine.presets_dir, &s.engine.profile(), &id).map_err(e)
}

/// Ajoute un preset au profil (idempotent, n'écrase rien) ; `vk-config` écrit le profil.
#[tauri::command]
fn apply_preset(s: State<'_, AppState>, id: String) -> R<vk_types::PresetDiff> {
    let (p, diff) = vk_onboarding::apply_usage_preset(&s.engine.presets_dir, &s.engine.profile(), &id).map_err(e)?;
    if !diff.is_empty() {
        s.engine.set_profile(p).map_err(e)?;
        restart_daemon(&s)?;
    }
    Ok(diff)
}

// ------------------------------------------------------------------ démarrage

fn presets_dir(app: &AppHandle) -> PathBuf {
    if let Ok(r) = app.path().resource_dir() {
        let p = r.join("presets");
        if p.join("questionnaire.yaml").is_file() {
            return p;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets")
}

pub(crate) fn toggle_pause(engine: &Engine) {
    let paused = engine.queue.is_paused(&PauseScope::Global).unwrap_or(false);
    let _ = engine.set_pause(PauseScope::Global, !paused);
}

/// Événements du cœur → UI, et notifications natives discrètes (au plus une toutes les 30 s).
fn bridge_events(app: AppHandle, engine: Arc<Engine>, tray: tray::TrayRefresh) {
    let rx = engine.subscribe();
    std::thread::spawn(move || {
        let mut last_notif = Instant::now() - Duration::from_secs(60);
        // Échecs non annoncés (limite de 30 s) : cumulés, annoncés « (+N autres) » au prochain envoi.
        let mut suppressed: usize = 0;
        for ev in rx {
            let is_failure = matches!(&ev, Event::JobUpdated { job } if job.state == JobState::Failed && job.acked_at.is_none());
            let notif = match &ev {
                Event::JobUpdated { job } if job.state == JobState::NeedsReview => Some(format!("À revoir : {}", job.source.name)),
                Event::JobUpdated { job } if job.state == JobState::WaitingBudget => {
                    Some("Budget atteint : les jobs attendent".to_string())
                }
                Event::JobUpdated { job } if job.state == JobState::Failed && job.acked_at.is_none() => {
                    Some(format!("Échec : {}", job.source.name))
                }
                _ => None,
            };
            if let Some(mut body) = notif {
                if last_notif.elapsed() > Duration::from_secs(30) {
                    last_notif = Instant::now();
                    if is_failure && suppressed > 0 {
                        body = format!("{body} (+{suppressed} autres)");
                    }
                    if is_failure {
                        suppressed = 0;
                    }
                    let _ = app.notification().builder().title("Vault Keeper").body(body).show();
                } else if is_failure {
                    suppressed += 1;
                }
            }
            // Tray : rafraîchi par événement (fusionné côté fil dédié), jamais par sondage.
            if matches!(
                ev,
                Event::JobUpdated { .. } | Event::UsageRecorded { .. } | Event::PauseChanged { .. } | Event::SystemChanged { .. }
            ) {
                tray.request();
            }
            let _ = app.emit("vk-event", ev);
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if ev.state() != ShortcutState::Pressed {
                        return;
                    }
                    let Some(s) = app.try_state::<AppState>() else { return };
                    let cfg = s.engine.profile().app;
                    if let Some(raw) = cfg.global_pause_shortcut.as_deref() {
                        if raw.parse::<Shortcut>().ok().as_ref() == Some(sc) {
                            toggle_pause(&s.engine);
                            return;
                        }
                    }
                    if let Some(raw) = cfg.quick_capture_shortcut.as_deref() {
                        if raw.parse::<Shortcut>().ok().as_ref() == Some(sc) {
                            tray::show_window(app, Some("drop"));
                        }
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let paths = AppPaths::resolve()?;
            let secrets: Arc<dyn vk_secrets::SecretStore> = Arc::from(vk_secrets::default_store());
            let engine = Engine::open(paths, presets_dir(app.handle()), secrets)?;
            let refresh = tray::install(app.handle(), engine.clone())?;
            bridge_events(app.handle().clone(), engine.clone(), refresh);
            let mut daemon = DaemonState::default();
            if !engine.profile().vaults.is_empty() {
                match engine.spawn_daemon() {
                    Ok(handle) => daemon.handle = Some(handle),
                    Err(error) => {
                        let error = format!("démon d'ingestion indisponible : {error}");
                        engine.hub.log("error", &error);
                        daemon.error = Some(error);
                    }
                }
            }
            let thermal = engine.spawn_thermal(Box::new(vk_system::OsProbe::new()));
            let app_cfg = engine.profile().app;
            app.manage(AppState { engine: engine.clone(), daemon: Mutex::new(daemon), _thermal: thermal });
            // Raccourcis globaux OS : opt-in uniquement (ne détourne pas ⌘⇧P de VS Code / Obsidian).
            for raw in [app_cfg.global_pause_shortcut, app_cfg.quick_capture_shortcut].into_iter().flatten() {
                if let Ok(sc) = raw.parse::<Shortcut>() {
                    let _ = app.global_shortcut().register(sc);
                }
            }

            Ok(())
        })
        .on_window_event(|w, ev| {
            // Fermer la fenêtre garde l'app dans le tray (watchers actifs).
            if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                let _ = w.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            status,
            list_jobs,
            submit_paths,
            submit_text,
            preview,
            plan_of,
            prompt_of,
            review_snapshot,
            approve,
            reject,
            send_to_inbox,
            retry,
            retry_failed,
            ack_jobs,
            list_open_failures,
            mark_notifications_seen,
            cancel,
            purge,
            history,
            history_diff,
            open_in_obsidian,
            set_priority,
            undo_job,
            undo_hours,
            set_pause,
            toggle_provider,
            thermal_status,
            set_thermal_mode,
            explain_route,
            detect_llms,
            scan_vault_path,
            get_profile,
            save_profile,
            profile_json,
            save_profile_json,
            detect_vaults,
            vaults_health,
            add_vaults,
            rename_vault,
            remove_vault,
            set_secret,
            delete_secret,
            test_provider,
            recent_usage,
            audit,
            lint,
            garden,
            search_notes,
            open_note,
            read_note,
            clip_url,
            backup_vaults,
            reindex_notes,
            cortex_graph,
            route_test,
            questionnaire,
            finish_onboarding,
            list_presets,
            preview_preset,
            apply_preset
        ])
        .build(tauri::generate_context!())
        .expect("erreur au lancement de Vault Keeper");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = event {
            tray::show_window(app_handle, None);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
