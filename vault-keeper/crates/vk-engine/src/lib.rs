//! Orchestrateur : pipeline par étapes, file, pause à 3 niveaux, budgets,
//! bus d'événements. Le même cœur sert l'app Tauri et la CLI `vk`.
//!
//! Ce crate ne fait **ni réseau ni écriture directe** : il délègue à
//! `vk-llm` (réseau), `vk-agents` (sous-process), `vk-vault` (coffres) et
//! `vk-queue` (base interne).

pub mod actions;
pub mod backup;
pub mod budget;
pub mod capture;
pub mod classify;
pub mod courses;
pub mod graph;
pub mod history;
mod ocr;
pub mod pipeline;
pub mod prompts;
pub mod search;
pub mod thermal;
pub mod tray;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use vk_config::{AppPaths, Profile};
use vk_ingest::{redact::Redactor, Registry};
use vk_llm::{EgressGuard, EgressSink, GuardedHttp, Pricing};
use vk_queue::Queue;
use vk_secrets::SecretStore;
use vk_types::provider::{CancelToken, Provider};
use vk_types::*;
use vk_vault::Vault;

pub use courses::SyncReport;
pub use graph::{CortexGraphData, CortexNoteEdge, CortexNoteNode, CortexVaultInfo};
pub use pipeline::{PipelineCfg, PipelineOutput};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

/// Diffuseur d'événements (UI, CLI `--follow`) avec journalisation disque rotative (2 Mio, masquée).
#[derive(Default)]
pub struct EventHub {
    subs: Mutex<Vec<mpsc::Sender<Event>>>,
    log_path: RwLock<Option<PathBuf>>,
    log_lock: Mutex<()>,
}

impl EventHub {
    pub fn set_log_file(&self, path: PathBuf) {
        *self.log_path.write().unwrap_or_else(|p| p.into_inner()) = Some(path);
    }

    fn write_log_line(&self, level: &str, message: &str) {
        let Some(path) = self.log_path.read().unwrap_or_else(|p| p.into_inner()).clone() else {
            return;
        };
        let _guard = self.log_lock.lock().unwrap_or_else(|p| p.into_inner());
        let clean = Redactor::default().scrub(message);
        let line = format!("{} [{}] {}", now_iso(), level.to_uppercase(), clean.replace(['\n', '\r'], " "));
        vk_queue::append_rotating_log(&path, MAX_LOG_BYTES, &line);
    }

    pub fn subscribe(&self) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        self.subs.lock().unwrap_or_else(|p| p.into_inner()).push(tx);
        rx
    }
    pub fn emit(&self, e: Event) {
        self.subs.lock().unwrap_or_else(|p| p.into_inner()).retain(|s| s.send(e.clone()).is_ok());
    }
    pub fn log(&self, level: &str, message: impl Into<String>) {
        let msg = message.into();
        self.write_log_line(level, &msg);
        self.emit(Event::Log { level: level.into(), message: msg });
    }
}

/// Puits d'audit réseau : base interne + événement UI.
struct AuditSink {
    queue: Arc<Queue>,
    hub: Arc<EventHub>,
}

impl EgressSink for AuditSink {
    fn record(&self, r: EgressRecord) {
        let _ = self.queue.record_egress(&r);
        self.hub.emit(Event::Egress { record: r });
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProviderStatus {
    pub id: String,
    pub kind: ProviderKind,
    pub model: String,
    pub paused: bool,
    /// `false` = désactivé dans le profil (ignoré par la sélection).
    pub enabled: bool,
    /// Plus petit = essayé d'abord, à type égal.
    pub priority: i32,
    pub has_key: bool,
    pub tokens_today: u64,
    pub cost_today: f64,
    pub tokens_month: u64,
    pub cost_month: f64,
    pub calls_today: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Status {
    pub counts: BTreeMap<String, u64>,
    pub pending_jobs: u64,
    pub pending_tokens: u64,
    pub paused: Vec<PauseScope>,
    pub providers: Vec<ProviderStatus>,
    pub vaults: Vec<(String, String, bool)>,
    pub allowed_hosts: Vec<(String, String)>,
    pub profile_errors: Vec<String>,
    /// Échecs non acquittés (notifications ouvertes).
    #[serde(default)]
    pub failed_open: u64,
    /// Échecs non acquittés modifiés après l'horizon « lu ».
    #[serde(default)]
    pub failed_unseen: u64,
    /// Horizon « lu » des notifications (date ISO).
    #[serde(default)]
    pub notif_seen_at: Option<String>,
}

pub struct Engine {
    pub paths: AppPaths,
    /// Presets livrés avec l'app (les presets utilisateur sont prioritaires).
    pub presets_dir: PathBuf,
    profile: RwLock<Profile>,
    pub queue: Arc<Queue>,
    pub hub: Arc<EventHub>,
    registry: Registry,
    pricing: Arc<Pricing>,
    http: RwLock<GuardedHttp>,
    /// Cache compilé du masqueur de secrets (invalidé dans `commit_profile`).
    redactor_cache: RwLock<Arc<Redactor>>,
    secrets: Arc<dyn SecretStore>,
    /// Cache de présence de clé API (évite d'interroger le trousseau OS toutes les 5 s dans `status()`).
    secret_presence: RwLock<BTreeMap<String, bool>>,
    overrides: RwLock<BTreeMap<String, Arc<dyn Provider>>>,
    cancel_global: RwLock<CancelToken>,
    cancel_provider: Mutex<BTreeMap<String, CancelToken>>,
    /// Jobs en cours de traitement : jeton d'annulation propre au job + drapeau « purgé ».
    active: Mutex<BTreeMap<String, ActiveJob>>,
    lock_dir: PathBuf,
    /// Régulation thermique (Lot E1) : gouverneur + sonde, voir `thermal.rs`.
    pub(crate) thermal: Arc<thermal::Thermal>,
}

#[derive(Debug, Default)]
pub(crate) struct ActiveJob {
    pub token: CancelToken,
    pub purged: bool,
}

/// Résultat d'une purge.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PurgeReport {
    /// Écritures du coffre annulées.
    pub reverted: u32,
    /// Fichiers modifiés depuis par l'utilisateur : conservés.
    pub kept: Vec<String>,
    /// L'archive brute a été supprimée.
    pub archive_removed: bool,
    /// Pourquoi l'archive n'a pas été supprimée (partagée, empreinte différente…).
    pub archive_note: Option<String>,
}

pub type ReviewSnapshot = (Vec<OpPreview>, WritePlan, Option<String>, String);

impl Engine {
    /// Ouvre le moteur et reprend les jobs abandonnés si aucun exécutant n'est actif.
    pub fn open(paths: AppPaths, presets_dir: PathBuf, secrets: Arc<dyn SecretStore>) -> VkResult<Arc<Self>> {
        paths.ensure()?;
        let profile = if paths.profile().exists() { Profile::load(&paths.profile())? } else { Profile::default() };
        let queue = Arc::new(Queue::open(&paths.db())?);
        let lock_dir = paths.data_dir.join("locks");
        let hub = Arc::new(EventHub::default());
        hub.set_log_file(paths.logs_dir.join("vk.log"));
        let pricing = Arc::new(load_pricing(&paths, &presets_dir));
        let sink: Arc<dyn EgressSink> = Arc::new(AuditSink { queue: queue.clone(), hub: hub.clone() });
        let http = GuardedHttp::new(EgressGuard::from_profile(&profile)?, sink);
        let redactor_cache = Arc::new(Redactor::new(&profile.redact.extra_patterns, profile.redact.entropy));
        let thermal = Arc::new(thermal::Thermal::new(profile.app.thermal_mode));
        let cancel_global = CancelToken::new();
        if queue.is_paused(&PauseScope::Global)? {
            cancel_global.cancel();
        }
        let e = Arc::new(Self {
            paths,
            presets_dir,
            profile: RwLock::new(profile),
            queue,
            hub,
            registry: Registry::default(),
            pricing,
            http: RwLock::new(http),
            redactor_cache: RwLock::new(redactor_cache),
            secrets,
            secret_presence: RwLock::new(BTreeMap::new()),
            overrides: RwLock::new(BTreeMap::new()),
            cancel_global: RwLock::new(cancel_global),
            cancel_provider: Mutex::new(BTreeMap::new()),
            active: Mutex::new(BTreeMap::new()),
            lock_dir,
            thermal,
        });
        e.recover_abandoned_jobs()?;
        Ok(e)
    }

    fn recover_abandoned_jobs(&self) -> VkResult<()> {
        if vk_vault::is_file_locked(&self.lock_dir.join("daemon.lock")) {
            return Ok(());
        }
        let Some(_owner) = vk_vault::try_lock_exclusive(&self.lock_dir.join("jobs.lock"))? else {
            return Ok(());
        };
        let pending = self.queue.pending_write_jobs()?;
        if !pending.is_empty() {
            let _gate = self.lock_writes()?;
            for id in pending {
                if let Err(err) = self.rollback_pending_write(&id) {
                    let msg = self.redactor().scrub(&format!("écriture interrompue : {err}"));
                    if let Some(mut job) = self.queue.get(&id)? {
                        job.state = JobState::Failed;
                        job.last_error = Some(msg.clone());
                        self.queue.update_unless_cancelled(&job)?;
                    }
                    self.hub.log("error", format!("{id} : {msg}"));
                }
            }
        }
        let recovered = self.queue.recover()? + self.recover_derived()?;
        if recovered > 0 {
            self.hub.log("info", format!("{recovered} job(s) repris après un arrêt inattendu"));
        }
        Ok(())
    }

    pub fn profile(&self) -> Profile {
        self.profile.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// Remplace le profil (validé), le sauvegarde et reconstruit la liste blanche réseau.
    pub fn set_profile(&self, p: Profile) -> VkResult<()> {
        let mode = p.app.thermal_mode;
        let thermal = {
            let mut slot = self.profile.write().unwrap_or_else(|x| x.into_inner());
            self.commit_profile(&mut slot, p)?;
            // Le mode thermique édité via le profil s'applique sans redémarrage.
            self.sync_thermal_mode_locked(mode)
        };
        if let Some((was_paused, status)) = thermal {
            self.apply_thermal(was_paused, status)?;
        }
        let _ = self.requeue_budget_jobs();
        Ok(())
    }

    /// Valide, sauvegarde et installe `p` ; l'appelant tient le verrou d'écriture du profil.
    fn commit_profile(&self, slot: &mut Profile, p: Profile) -> VkResult<()> {
        let errs = p.validate();
        if !errs.is_empty() {
            return Err(VkError::Config(errs.join(" ; ")));
        }
        let guard = EgressGuard::from_profile(&p)?;
        p.save(&self.paths.profile())?;
        for old in &slot.vaults {
            if p.vault(&old.id).is_none_or(|next| next.root() != old.root()) {
                if let Err(error) = self.queue.purge_search_vault(&old.id) {
                    self.hub.log("warn", format!("index de recherche de {} non nettoyé : {error}", old.id));
                }
            }
        }
        let sink: Arc<dyn EgressSink> = Arc::new(AuditSink { queue: self.queue.clone(), hub: self.hub.clone() });
        *self.http.write().unwrap_or_else(|x| x.into_inner()) = GuardedHttp::new(guard, sink);
        *self.redactor_cache.write().unwrap_or_else(|x| x.into_inner()) =
            Arc::new(Redactor::new(&p.redact.extra_patterns, p.redact.entropy));
        self.secret_presence.write().unwrap_or_else(|x| x.into_inner()).clear();
        *slot = p;
        Ok(())
    }

    /// Active / désactive un fournisseur (profil sauvegardé, effet immédiat :
    /// la sélection relit le profil à chaque appel).
    pub fn toggle_provider(&self, id: &str, enabled: bool) -> VkResult<()> {
        {
            // Lecture-modification-écriture sous le verrou d'écriture du profil : une sauvegarde
            // concurrente ne peut pas écraser (ni perdre) cette bascule.
            let mut slot = self.profile.write().unwrap_or_else(|x| x.into_inner());
            let mut p = slot.clone();
            let pc = p.providers.iter_mut().find(|x| x.id == id).ok_or_else(|| VkError::Config(format!("fournisseur inconnu : {id}")))?;
            pc.enabled = enabled;
            self.commit_profile(&mut slot, p)?;
        }
        if !enabled {
            // Annule les appels en vol de ce fournisseur (jeton remplacé : les prochains appels, après
            // une réactivation, repartent d'un jeton neuf).
            if let Some(t) = self.cancel_provider.lock().unwrap_or_else(|p| p.into_inner()).insert(id.to_string(), CancelToken::new()) {
                t.cancel();
            }
        }
        Ok(())
    }

    pub fn secrets(&self) -> &dyn SecretStore {
        self.secrets.as_ref()
    }

    /// Vérifie la présence d'une clé API avec mise en cache (évite des appels trousseau OS répétés).
    pub fn has_secret(&self, provider: &str) -> bool {
        if let Some(&cached) = self.secret_presence.read().unwrap_or_else(|x| x.into_inner()).get(provider) {
            return cached;
        }
        let present = self.secrets.has(provider);
        self.secret_presence.write().unwrap_or_else(|x| x.into_inner()).insert(provider.to_string(), present);
        present
    }

    pub fn set_secret(&self, provider: &str, key: &str) -> VkResult<()> {
        self.secrets.set(provider, key)?;
        self.secret_presence.write().unwrap_or_else(|x| x.into_inner()).insert(provider.to_string(), !key.trim().is_empty());
        Ok(())
    }

    pub fn delete_secret(&self, provider: &str) -> VkResult<()> {
        self.secrets.delete(provider)?;
        self.secret_presence.write().unwrap_or_else(|x| x.into_inner()).insert(provider.to_string(), false);
        Ok(())
    }

    /// Remplace un fournisseur (tests golden, LLM simulé).
    pub fn set_provider_override(&self, id: &str, p: Arc<dyn Provider>) {
        self.overrides.write().unwrap_or_else(|x| x.into_inner()).insert(id.into(), p);
    }

    pub fn subscribe(&self) -> mpsc::Receiver<Event> {
        self.hub.subscribe()
    }

    // ------------------------------------------------------------ coffres

    pub fn open_vault(&self, id: &str) -> VkResult<Vault> {
        let p = self.profile();
        let v = p.vault(id).ok_or_else(|| VkError::Config(format!("coffre inconnu : {id}")))?;
        let root = v.root();
        if !root.exists() {
            vk_vault_bootstrap(&root)?;
        }
        Vault::open(&v.id, &root, v.allowed_folders(), &v.inbox_dir, &v.archive_dir, &self.lock_dir)
    }

    /// Coffre par défaut : `default_vault` du profil, sinon le premier coffre.
    pub fn default_vault(&self) -> Option<String> {
        self.profile().default_vault_id().map(String::from)
    }

    /// Profil effectif pour le coffre d'un job : surcharges du coffre (`llm_policy`,
    /// `llm_routing`, `note_types`) appliquées par-dessus les réglages globaux.
    pub fn profile_for(&self, job: &Job) -> Profile {
        let p = self.profile();
        match job.vault.as_deref() {
            Some(v) => p.for_vault(v),
            None => p,
        }
    }

    /// Renomme un coffre partout : profil (sources, règles, capture) **et** base interne
    /// (jobs, journal d'annulation, index de recherche) pour que l'historique reste annulable.
    pub fn rename_vault(&self, old: &str, new: &str) -> VkResult<()> {
        let mut p = self.profile();
        p.rename_vault(old, new)?;
        self.queue.rename_vault(old, new)?;
        if let Err(e) = self.set_profile(p) {
            // Profil refusé : on remet la base dans l'état d'origine.
            let _ = self.queue.rename_vault(new, old);
            return Err(e);
        }
        Ok(())
    }

    // ------------------------------------------------------------ soumission

    /// Dépose un fichier (drop, watcher, CLI). Déduplication par contenu.
    pub fn submit_file(&self, path: &Path, origin: SourceKind, vault: Option<&str>) -> VkResult<(Job, bool)> {
        let norm = vk_config::normalize_root(path);
        for v in &self.profile().vaults {
            if !v.path.trim().is_empty() && norm.starts_with(vk_config::normalize_root(&v.root())) {
                return Err(VkError::Config(format!("{} appartient au coffre {} : ingestion refusée (anti-boucle)", path.display(), v.id)));
            }
        }
        let meta = std::fs::metadata(path).map_err(|e| VkError::Other(format!("{} : {e}", path.display())))?;
        if !meta.is_file() {
            return Err(VkError::Other(format!("{} n'est pas un fichier", path.display())));
        }
        if meta.len() as usize > vk_ingest::MAX_INPUT {
            return Err(VkError::Other(format!("{} : fichier trop gros", path.display())));
        }
        let bytes = std::fs::read(path).map_err(|e| VkError::Other(e.to_string()))?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("fichier").to_string();
        self.submit_bytes(&name, Some(path.display().to_string()), bytes, origin, vault)
    }

    pub fn submit_bytes(
        &self,
        name: &str,
        path: Option<String>,
        bytes: Vec<u8>,
        origin: SourceKind,
        vault: Option<&str>,
    ) -> VkResult<(Job, bool)> {
        self.submit_raw(JobKind::Ingest, name, path, bytes, origin, vault, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn submit_raw(
        &self,
        kind: JobKind,
        name: &str,
        path: Option<String>,
        bytes: Vec<u8>,
        origin: SourceKind,
        vault: Option<&str>,
        pipeline_override: Option<&str>,
    ) -> VkResult<(Job, bool)> {
        let profile = self.profile();
        let watcher = match &origin {
            SourceKind::Watcher { id } => profile.watcher(id).cloned(),
            _ => None,
        };
        let vault = vault.map(String::from).or_else(|| watcher.as_ref().map(|w| w.vault.clone())).or_else(|| self.default_vault());
        let vault = vault.ok_or_else(|| VkError::Config("aucun coffre configuré : lancez l'onboarding (vk init)".into()))?;
        if profile.vault(&vault).is_none() {
            return Err(VkError::Config(format!("coffre inconnu : {vault}")));
        }
        let pipeline = pipeline_override
            .map(String::from)
            .or_else(|| watcher.as_ref().map(|w| w.pipeline.clone()))
            .unwrap_or_else(|| profile.app.default_pipeline.clone());
        let sha = vk_ingest::sha256_hex(&bytes);
        let mirror_path = watcher.as_ref().filter(|w| w.mirror).and(path.as_deref()).map(String::from);
        let source = SourceRef { origin, path, name: name.to_string(), sha256: sha };
        // Avant `Convert` : octets bruts, bornés par ce que le pipeline enverrait réellement.
        let raw_tokens = estimate_tokens(&String::from_utf8_lossy(&bytes[..bytes.len().min(400_000)]));
        let est = self.estimate_job_tokens(&pipeline, raw_tokens);
        let (job, created) = self.queue.enqueue_with_artifacts(
            kind,
            source,
            &pipeline,
            Some(&vault),
            0,
            est,
            Stage::Detect,
            JobState::Queued,
            mirror_path.as_deref(),
            &[("raw", &bytes)],
        )?;
        if created {
            self.hub.emit(Event::JobUpdated { job: job.clone() });
        }
        Ok((job, created))
    }

    /// Texte pur (ex. récap envoyé par un hook d'agent).
    pub fn submit_text(&self, title: &str, text: &str, vault: Option<&str>, pipeline: Option<&str>) -> VkResult<(Job, bool)> {
        let name = format!("{}.md", vk_vault::render::slugify(title, 80));
        let body = if text.trim_start().starts_with("# ") { text.to_string() } else { format!("# {title}\n\n{text}") };
        let kind = if pipeline.is_some() { JobKind::Text } else { JobKind::Ingest };
        self.submit_raw(kind, &name, None, body.into_bytes(), SourceKind::Hook, vault, pipeline)
    }

    // ------------------------------------------------------------ exécution

    /// Au changement de jour UTC, réveille automatiquement les jobs en attente de budget.
    fn maybe_rollover_budget_day(&self) -> VkResult<()> {
        let day = today();
        if self.queue.get_meta("budget_day")?.as_deref() != Some(day.as_str()) {
            self.queue.set_meta("budget_day", &day)?;
            let _ = self.requeue_budget_jobs()?;
        }
        Ok(())
    }

    /// Traite le prochain job exécutable. Renvoie son id, ou `None` si rien à faire.
    pub fn run_once(&self) -> VkResult<Option<JobId>> {
        // Une autre CLI peut ouvrir la base pendant le traitement ; elle ne doit pas
        // confondre un job encore possédé avec un job laissé par un processus arrêté.
        let _owner = vk_vault::lock_shared(&self.lock_dir.join("jobs.lock"))?;
        self.maybe_rollover_budget_day()?;
        if self.queue.is_paused(&PauseScope::Global)? {
            // En pause globale, seules les étapes gratuites avancent (jusqu'à Redact).
            return self.run_free_stages_once();
        }
        let Some(job) = self.queue.claim_next_runnable(&[])? else { return Ok(None) };
        let id = job.id.clone();
        self.process(job);
        Ok(Some(id))
    }

    fn run_free_stages_once(&self) -> VkResult<Option<JobId>> {
        // Requête dédiée : pas de fenêtre des « N plus récents » (sinon famine des jobs neufs).
        let Some(job) = self.queue.claim_next_free_runnable()? else { return Ok(None) };
        let id = job.id.clone();
        self.process(job);
        Ok(Some(id))
    }

    /// Traite jusqu'à ce que la file soit vide (ou `max` jobs).
    pub fn run_until_idle(&self, max: usize) -> VkResult<usize> {
        let never = std::sync::atomic::AtomicBool::new(false);
        self.run_until_idle_unless(max, &never)
    }

    /// Comme [`Engine::run_until_idle`], mais s'interrompt immédiatement entre deux jobs si `stop` passe à `true`.
    pub fn run_until_idle_unless(&self, max: usize, stop: &std::sync::atomic::AtomicBool) -> VkResult<usize> {
        let mut n = 0;
        let mut seen = BTreeSet::new();
        while n < max && !stop.load(std::sync::atomic::Ordering::SeqCst) {
            match self.run_once()? {
                Some(id) => {
                    n += 1;
                    // Une tentative consommée est un progrès. Seul un job remis en file
                    // sans avancer ni consommer de tentative peut faire boucler la commande.
                    if let Some(job) = self.queue.get(&id)? {
                        if job.state == JobState::Queued && !seen.insert((id, job.stage, job.attempts)) {
                            break;
                        }
                    }
                }
                None => break,
            }
        }
        Ok(n)
    }

    pub(crate) fn emit_job(&self, j: &Job) {
        self.hub.emit(Event::JobUpdated { job: j.clone() });
    }

    // ------------------------------------------------------------ pause

    pub fn set_pause(&self, scope: PauseScope, paused: bool) -> VkResult<()> {
        self.queue.set_pause(&scope, paused)?;
        match (&scope, paused) {
            (PauseScope::Global, true) => self.cancel_global.read().unwrap_or_else(|p| p.into_inner()).cancel(),
            (PauseScope::Global, false) => *self.cancel_global.write().unwrap_or_else(|p| p.into_inner()) = CancelToken::new(),
            (PauseScope::Provider(id), true) => {
                if let Some(t) = self.cancel_provider.lock().unwrap_or_else(|p| p.into_inner()).get(id) {
                    t.cancel();
                }
            }
            (PauseScope::Provider(id), false) => {
                self.cancel_provider.lock().unwrap_or_else(|p| p.into_inner()).insert(id.clone(), CancelToken::new());
            }
            _ => {}
        }
        if !paused {
            self.requeue_paused_jobs()?;
        }
        self.hub.emit(Event::PauseChanged { scope, paused });
        Ok(())
    }

    /// Les jobs en pause repartent (reprise utilisateur ou thermique),
    /// sauf ceux dont la cause est toujours active (pause globale ou de leur source :
    /// ils ne feraient que repasser `Paused`, en gonflant la file).
    pub(crate) fn requeue_paused_jobs(&self) -> VkResult<()> {
        let global = self.queue.is_paused(&PauseScope::Global)?;
        for j in self.queue.list_all_in_state(JobState::Paused)? {
            // Les étapes gratuites (avant `Classify`) ne dépendent d'aucune pause LLM.
            if j.stage >= Stage::Classify && (global || self.source_paused(&j)?) {
                continue;
            }
            if let Some(u) = self.queue.set_state(&j.id, JobState::Queued, None)? {
                self.emit_job(&u);
            }
        }
        Ok(())
    }

    /// Réveille les jobs `WaitingBudget` (changement de jour UTC ou hausse de budget dans le profil).
    pub fn requeue_budget_jobs(&self) -> VkResult<usize> {
        let global = self.queue.is_paused(&PauseScope::Global)?;
        if global {
            return Ok(0);
        }
        let mut n = 0;
        for j in self.queue.list_all_in_state(JobState::WaitingBudget)? {
            if self.source_paused(&j)? {
                continue;
            }
            if let Some(u) = self.queue.set_state(&j.id, JobState::Queued, None)? {
                self.emit_job(&u);
                n += 1;
            }
        }
        Ok(n)
    }

    pub(crate) fn cancel_token_for(&self, provider: &str) -> CancelToken {
        // Jeton combiné : annulé si la pause globale OU celle du fournisseur est déclenchée.
        let g = self.cancel_global.read().unwrap_or_else(|p| p.into_inner()).clone();
        let p = self.cancel_provider.lock().unwrap_or_else(|x| x.into_inner()).entry(provider.into()).or_default().clone();
        CancelToken::child_of(&[&g, &p])
    }

    /// Jeton d'un appel LLM / outil d'un job : annulé par la pause globale, celle du
    /// fournisseur, OU l'annulation / la purge du job.
    pub(crate) fn cancel_token_for_job(&self, job: &str, provider: &str) -> CancelToken {
        let g = self.cancel_global.read().unwrap_or_else(|p| p.into_inner()).clone();
        let p = self.cancel_provider.lock().unwrap_or_else(|x| x.into_inner()).entry(provider.into()).or_default().clone();
        // Pas d'insertion ici : seul `process` enregistre (et retire) les jobs actifs.
        let j = self.active.lock().unwrap_or_else(|x| x.into_inner()).get(job).map(|a| a.token.clone()).unwrap_or_default();
        CancelToken::child_of(&[&g, &p, &j])
    }

    /// Jeton d'un outil local gratuit (OCR, transcription) : annulé **seulement** par
    /// l'annulation / la purge du job, jamais par la pause (la conversion continue en pause).
    pub(crate) fn cancel_token_for_tools(&self, job: &str) -> CancelToken {
        let j = self.active.lock().unwrap_or_else(|x| x.into_inner()).get(job).map(|a| a.token.clone()).unwrap_or_default();
        CancelToken::child_of(&[&j])
    }

    /// Annule les appels en cours d'un job ; `purged` pose le drapeau de purge.
    fn abort_active(&self, job: &str, purged: bool) {
        if let Some(a) = self.active.lock().unwrap_or_else(|x| x.into_inner()).get_mut(job) {
            a.token.cancel();
            a.purged |= purged;
        }
    }

    /// Verrou d'écriture du pipeline ; `Cancelled` si le job a été annulé / purgé entre-temps.
    pub(crate) fn write_gate(&self, job: &str) -> VkResult<vk_vault::FileLock> {
        let g = self.lock_writes()?;
        match self.queue.get(job)? {
            Some(j) if j.state != JobState::Cancelled => Ok(g),
            _ => Err(VkError::Cancelled),
        }
    }

    fn lock_writes(&self) -> VkResult<vk_vault::FileLock> {
        vk_vault::lock_exclusive(&self.lock_dir.join("writes.lock"))
    }

    /// Fournisseurs en pause : pauses utilisateur (persistées) + fournisseurs locaux
    /// en pause thermique (en mémoire, voir `thermal.rs`).
    pub fn paused_providers(&self) -> VkResult<BTreeSet<String>> {
        let mut set: BTreeSet<String> = self
            .queue
            .paused_scopes()?
            .into_iter()
            .filter_map(|s| match s {
                PauseScope::Provider(p) => Some(p),
                _ => None,
            })
            .collect();
        set.extend(self.thermal_paused_providers());
        Ok(set)
    }

    // ------------------------------------------------------------ fournisseurs

    pub(crate) fn provider(&self, id: &str) -> VkResult<Arc<dyn Provider>> {
        if let Some(p) = self.overrides.read().unwrap_or_else(|x| x.into_inner()).get(id) {
            return Ok(p.clone());
        }
        let profile = self.profile();
        let cfg = profile.provider(id).ok_or_else(|| VkError::Config(format!("fournisseur inconnu : {id}")))?;
        if cfg.kind == ProviderKind::Agent {
            let mut denied_paths: Vec<PathBuf> = profile.vaults.iter().map(|v| v.root()).collect();
            denied_paths.extend([self.paths.data_dir.clone(), self.paths.config_dir.clone()]);
            for s in ["~/.ssh", "~/.gnupg", "~/.aws"] {
                let p = vk_config::expand_home(s);
                if p.exists() {
                    denied_paths.push(p);
                }
            }
            let a = vk_agents::AgentProvider::from_cfg(&vk_agents::vk_config_shim::ProviderLike {
                id: cfg.id.clone(),
                command: cfg.command.clone().unwrap_or_default(),
                adapter: cfg.adapter.clone(),
                model_fast: cfg.model_fast.clone(),
                model_smart: cfg.model_smart.clone(),
                timeout_s: cfg.timeout_s,
                denied_paths,
            })?;
            return Ok(Arc::new(a));
        }
        let key = if cfg.kind == ProviderKind::Api { self.secrets.reveal_for_provider(id)? } else { None };
        let http = self.http.read().unwrap_or_else(|x| x.into_inner()).clone();
        Ok(Arc::new(vk_llm::providers::build(cfg, http, key, self.pricing.clone())?))
    }

    /// Test de connexion d'un fournisseur (bouton « tester » de l'écran LLM).
    pub fn test_provider(&self, id: &str) -> VkResult<Usage> {
        let p = self.provider(id)?;
        let req = LlmRequest {
            task: LlmTask::Classify,
            system: "Réponds par un objet JSON {\"ok\": true}.".into(),
            prompt: "test de connexion".into(),
            max_output_tokens: 50,
            sensitivity: Sensitivity::Public,
            job_id: None,
            model: None,
            local: self.local_hints_for(id),
        };
        let schema =
            serde_json::json!({"type":"object","additionalProperties":false,"required":["ok"],"properties":{"ok":{"type":"boolean"}}});
        let (_, u) = self.call_budgeted(p.as_ref(), &req, &schema, &self.cancel_token_for(id))?;
        Ok(u)
    }

    // ------------------------------------------------------------ état

    /// Détecte Ollama (boucle locale uniquement, `GET /api/tags`) et les agents CLI du `PATH`.
    /// L'URL d'Ollama vient du premier fournisseur `ollama` du profil, sinon le port par défaut.
    pub fn detect_llms(&self) -> LlmDetection {
        let p = self.profile();
        let base = p
            .providers
            .iter()
            .find(|x| x.flavor.as_deref() == Some("ollama"))
            .and_then(|x| x.base_url.clone())
            .unwrap_or_else(|| "http://127.0.0.1:11434".into());
        let ollama = vk_llm::detect::probe_ollama(&base, std::time::Duration::from_millis(800));
        let agents = vk_agents::detect_agents()
            .into_iter()
            .map(|(name, path)| DetectedAgent {
                adapter: vk_agents::adapters::by_name(&name).name().to_string(),
                path: path.display().to_string(),
                name,
            })
            .collect();
        LlmDetection { ollama, agents }
    }

    pub fn status(&self) -> VkResult<Status> {
        let p = self.profile();
        let (pending_jobs, pending_tokens) = self.queue.pending_estimate()?;
        let paused = self.queue.paused_scopes()?;
        let day = today();
        let month: String = day.chars().take(7).collect();
        let by_day = self.queue.usage_by_provider_since(&day)?;
        let by_month = self.queue.usage_by_provider_since(&month)?;
        let mut providers = vec![];
        for pc in &p.providers {
            let d = by_day.get(&pc.id).cloned().unwrap_or_default();
            let m = by_month.get(&pc.id).cloned().unwrap_or_default();
            providers.push(ProviderStatus {
                id: pc.id.clone(),
                kind: pc.kind,
                model: pc.model_smart.clone().or(pc.model_fast.clone()).unwrap_or_default(),
                paused: paused.contains(&PauseScope::Provider(pc.id.clone())),
                enabled: pc.enabled,
                priority: pc.priority,
                has_key: pc.kind != ProviderKind::Api || self.has_secret(&pc.id),
                tokens_today: d.tokens,
                cost_today: d.cost,
                tokens_month: m.tokens,
                cost_month: m.cost,
                calls_today: d.calls,
            });
        }
        let http = self.http.read().unwrap_or_else(|x| x.into_inner()).clone();
        let (failed_open, failed_unseen, notif_seen_at) = self.notif_counts()?;
        Ok(Status {
            counts: self.queue.counts()?,
            pending_jobs,
            pending_tokens,
            paused,
            providers,
            vaults: p.vaults.iter().map(|v| (v.id.clone(), v.path.clone(), v.root().is_dir())).collect(),
            allowed_hosts: http
                .guard()
                .hosts()
                .iter()
                .map(|h| (h.provider.clone(), format!("{}://{}:{}", h.scheme, h.host, h.port)))
                .collect(),
            profile_errors: p.validate(),
            failed_open,
            failed_unseen,
            notif_seen_at,
        })
    }

    // ------------------------------------------------------------ notifications (acquittement)

    fn notif_counts(&self) -> VkResult<(u64, u64, Option<String>)> {
        let seen = self.queue.notif_seen_at()?;
        let (open, unseen) = self.queue.failure_counts(seen.as_deref())?;
        Ok((open, unseen, seen))
    }

    /// Acquitte (`acked`) ou rétablit des notifications d'échec (≤ 5000 ids). Émet `JobUpdated`
    /// par job, ou un seul `Log` au-delà de 200 ids (l'UI recharge).
    pub fn ack_jobs(&self, ids: &[JobId], acked: bool) -> VkResult<usize> {
        if ids.len() > 5000 {
            return Err(VkError::Other("trop de notifications à la fois (max 5000)".into()));
        }
        let n = self.queue.ack(ids, acked)?;
        if ids.len() > 200 {
            let verbe = if acked { "effacées" } else { "rétablies" };
            self.hub.log("info", format!("{n} notifications {verbe}"));
        } else {
            for id in ids {
                if let Some(j) = self.queue.get(id)? {
                    self.emit_job(&j);
                }
            }
        }
        Ok(n)
    }

    /// Échecs ouverts (non acquittés), récents d'abord (max 2000).
    pub fn list_open_failures(&self, limit: usize) -> VkResult<Vec<Job>> {
        self.queue.list_open_failures(limit)
    }

    /// Avance l'horizon « lu » (défaut : maintenant).
    pub fn mark_notifications_seen(&self, at: Option<String>) -> VkResult<()> {
        self.queue.set_notif_seen_at(&at.unwrap_or_else(vk_types::now_iso))
    }

    // ------------------------------------------------------------ revue / annulation

    pub fn plan_of(&self, job: &str) -> VkResult<Option<WritePlan>> {
        self.queue.get_json(job, "plan")
    }

    pub fn preview(&self, job: &str) -> VkResult<Vec<OpPreview>> {
        let plan = self.plan_of(job)?.ok_or_else(|| VkError::Other("aucun plan pour ce job".into()))?;
        self.open_vault(&plan.vault)?.preview(&plan, &today())
    }

    /// Calcule l'aperçu depuis la même révision du plan que celle envoyée à la revue.
    pub fn review_snapshot(&self, job: &str) -> VkResult<ReviewSnapshot> {
        let bytes = self.review_plan_bytes(job, None)?;
        let plan: WritePlan = serde_json::from_slice(&bytes).map_err(|e| VkError::Other(e.to_string()))?;
        let preview = self.open_vault(&plan.vault)?.preview(&plan, &today())?;
        Ok((preview, plan, self.prompt_of(job)?, vk_ingest::sha256_hex(&bytes)))
    }

    /// Prompt exact envoyé (ou à envoyer) au LLM — option « voir ce qui part ».
    pub fn prompt_of(&self, job: &str) -> VkResult<Option<String>> {
        Ok(self.queue.get_artifact(job, "prompt")?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    /// Accepte un plan en revue (éventuellement modifié par l'utilisateur).
    pub fn approve(&self, job: &str, edited: Option<WritePlan>) -> VkResult<Job> {
        self.approve_review(job, edited, None)
    }

    pub fn approve_review(&self, job: &str, edited: Option<WritePlan>, revision: Option<&str>) -> VkResult<Job> {
        let original = self.review_plan_bytes(job, revision)?;
        self.approve_revision(job, &original, edited)
    }

    fn review_plan_bytes(&self, job: &str, revision: Option<&str>) -> VkResult<Vec<u8>> {
        let bytes = self.queue.get_artifact(job, "plan")?.ok_or_else(|| VkError::Other("plan manquant".into()))?;
        if revision.is_some_and(|r| vk_ingest::sha256_hex(&bytes) != r) {
            return Err(VkError::Conflict(format!("le plan du job {job} a changé, rouvrir son aperçu")));
        }
        Ok(bytes)
    }

    fn approve_revision(&self, job: &str, original: &[u8], mut edited: Option<WritePlan>) -> VkResult<Job> {
        let _owner = vk_vault::lock_shared(&self.lock_dir.join("jobs.lock"))?;
        if let Some(p) = edited.as_mut() {
            // Un plan édité garde le job, le coffre et les empreintes `base` des notes déjà visées.
            let orig: WritePlan = serde_json::from_slice(original).map_err(|e| VkError::Other(e.to_string()))?;
            p.job_id = orig.job_id;
            p.vault = orig.vault;
            let v = self.open_vault(&p.vault)?;
            vk_plan::rebase_preserving(p, &orig.base, &v)?;
        }
        let j = self.queue.claim_for_apply(job, original, edited.as_ref())?;
        self.emit_job(&j);
        let id = j.id.clone();
        self.process(j);
        self.queue.get(&id)?.ok_or_else(|| VkError::Other("job disparu".into()))
    }

    pub fn reject(&self, job: &str) -> VkResult<()> {
        self.emit_job(&self.queue.reject_review(job)?);
        Ok(())
    }

    /// « Envoyer en Inbox » depuis la revue.
    pub fn send_to_inbox(&self, job: &str) -> VkResult<Job> {
        self.send_review_to_inbox(job, None)
    }

    pub fn send_review_to_inbox(&self, job: &str, revision: Option<&str>) -> VkResult<Job> {
        let original = self.review_plan_bytes(job, revision)?;
        let mut p: WritePlan = serde_json::from_slice(&original).map_err(|e| VkError::Other(e.to_string()))?;
        let v = self.open_vault(&p.vault)?;
        vk_plan::redirect_to_inbox(&mut p, &v)?;
        self.approve_revision(job, &original, Some(p))
    }

    /// Un job `Skipped` peut-il être relancé ? Oui s'il a été ignoré faute d'outil local
    /// (OCR, transcription) : l'utilisateur vient peut-être de l'installer.
    fn is_retriable(j: &Job) -> bool {
        match j.state {
            JobState::Failed | JobState::Cancelled | JobState::WaitingBudget | JobState::Paused => true,
            JobState::Skipped => j.last_error.as_deref().is_some_and(vk_agents::tools::is_tool_missing),
            _ => false,
        }
    }

    /// Lit au plus la taille autorisée et vérifie que la source est toujours l'original.
    fn retry_source(j: &Job) -> Result<Vec<u8>, &'static str> {
        use std::io::Read;

        const MISSING: &str = "Source d'origine indisponible. Restaurez le fichier à son emplacement initial";
        let path = j.source.path.as_deref().ok_or("Le job n'a plus son contenu brut ni de chemin source")?;
        let limit = vk_ingest::MAX_INPUT as u64;
        let metadata = std::fs::metadata(path).ok().filter(|m| m.is_file()).ok_or(MISSING)?;
        if metadata.len() > limit {
            return Err("La source dépasse la taille autorisée. Restaurez le fichier d'origine");
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path).and_then(|file| file.take(limit + 1).read_to_end(&mut bytes)).map_err(|_| MISSING)?;
        if bytes.len() > vk_ingest::MAX_INPUT || vk_ingest::sha256_hex(&bytes) != j.source.sha256 {
            return Err("Le contenu de la source a changé. Restaurez le fichier d'origine");
        }
        Ok(bytes)
    }

    /// Remet un job en file à son étape actuelle. Un original indisponible conserve son état et reçoit le motif.
    fn requeue_job(&self, j: Job) -> VkResult<Option<&'static str>> {
        const RETRY_REASON: &str = " · Relance impossible. ";
        let previous = j.last_error.as_deref().unwrap_or_default();
        let reason = previous.split_once(RETRY_REASON).map_or(previous, |(reason, _)| reason);
        let restore = j.stage == Stage::Convert
            && (j.state == JobState::Skipped || (j.state == JobState::Failed && reason == "contenu brut manquant"));
        let raw = if restore && !self.queue.has_artifact(&j.id, "raw")? {
            match Self::retry_source(&j) {
                Ok(bytes) => Some(bytes),
                Err(error) => {
                    let message = format!("{reason}{RETRY_REASON}{error}");
                    if let Some(updated) = self.queue.update_retry(&j, None, Some(&message))? {
                        self.emit_job(&updated);
                    }
                    return Ok(Some(error));
                }
            }
        } else {
            None
        };
        let Some(updated) = self.queue.update_retry(&j, raw.as_deref(), None)? else {
            return Ok(Some("Le job a changé entre-temps. Vérifiez son état"));
        };
        self.emit_job(&updated);
        Ok(None)
    }

    pub fn retry(&self, job: &str) -> VkResult<()> {
        let j = self.queue.get(job)?.ok_or_else(|| VkError::Other("job inconnu".into()))?;
        if !Self::is_retriable(&j) {
            return Err(VkError::Other("seul un job échoué, annulé, bloqué ou ignoré faute d'outil peut être relancé".into()));
        }
        if (j.state == JobState::Cancelled && j.last_error.as_deref().is_some_and(|m| m.starts_with("purgé")))
            || self.queue.purge_count(job)? > 0
        {
            return Err(VkError::Other("job purgé : son contenu a été supprimé, redéposez le fichier".into()));
        }
        match self.requeue_job(j)? {
            Some(error) => Err(VkError::Other(format!("Relance impossible. {error}"))),
            None => Ok(()),
        }
    }

    /// Relance en masse : tous les jobs `Failed` et les `Skipped` faute d'outil (OCR /
    /// transcription), hors jobs purgés. Renvoie le nombre de jobs remis en file.
    pub fn retry_failed(&self) -> VkResult<usize> {
        let mut n = 0;
        for st in [JobState::Failed, JobState::Skipped] {
            for j in self.queue.list_all_in_state(st)? {
                if Self::is_retriable(&j) && self.queue.purge_count(&j.id)? == 0 && self.requeue_job(j)?.is_none() {
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    pub fn set_priority(&self, job: &str, priority: i32) -> VkResult<()> {
        self.emit_job(&self.queue.set_priority(job, priority.clamp(-100, 100))?);
        Ok(())
    }

    pub fn cancel(&self, job: &str) -> VkResult<()> {
        if let Some(j) = self.queue.set_state(job, JobState::Cancelled, Some("annulé par l'utilisateur"))? {
            self.emit_job(&j);
        }
        // Coupe l'appel LLM / outil en vol (l'état Cancelled n'est plus écrasé par le pipeline).
        self.abort_active(job, false);
        Ok(())
    }

    /// « Purger » : annule complètement un job. Coupe l'appel en vol, annule ses
    /// écritures dans le coffre (sauf notes modifiées depuis : conservées et
    /// signalées), supprime l'archive brute (empreinte vérifiée), ses artefacts
    /// et son journal d'annulation, puis trace la purge (sans contenu).
    pub fn purge(&self, job: &str) -> VkResult<PurgeReport> {
        let j = self.queue.get(job)?.ok_or_else(|| VkError::Other("job inconnu".into()))?;
        if let Some(u) = self.queue.set_state(job, JobState::Cancelled, Some("purgé"))? {
            self.emit_job(&u);
        }
        self.abort_active(job, true);
        // Après ce verrou, aucune écriture du pipeline pour ce job n'est plus possible
        // (archive / apply / jardinage vérifient l'état sous le même verrou).
        let _gate = self.lock_writes()?;
        self.rollback_pending_write(job)?;
        let mut report = PurgeReport::default();
        let (ok, conflicts) = self.revert_entries(self.queue.undo_for_job(job)?)?;
        report.reverted = ok as u32;
        report.kept = conflicts;
        if let Some(rel) = self.queue.get_json::<String>(job, "archive")? {
            let archive_vault = self.queue.get_json::<String>(job, "archive_vault")?.or_else(|| j.vault.clone());
            let sha = &j.source.sha256;
            if self.queue.other_live_job_with_sha(sha, archive_vault.as_deref(), job)? {
                report.archive_note = Some("archive partagée avec un autre job : conservée".into());
            } else {
                match archive_vault.as_deref().map(|v| self.open_vault(v)).transpose()?.map(|v| v.purge_raw_archive(&rel, sha)) {
                    Some(Ok(removed)) => report.archive_removed = removed,
                    Some(Err(e)) => report.archive_note = Some(e.to_string()),
                    None => {}
                }
            }
        }
        self.queue.delete_artifacts(job)?;
        self.queue.delete_undo_for_job(job)?;
        self.queue.record_purge(job, j.vault.as_deref(), ok, report.kept.len(), report.archive_removed)?;
        let msg = if report.kept.is_empty() {
            "purgé".to_string()
        } else {
            format!("purgé ({} note(s) modifiée(s) conservée(s))", report.kept.len())
        };
        if let Some(u) = self.queue.set_state(job, JobState::Cancelled, Some(&msg))? {
            self.emit_job(&u);
        }
        Ok(report)
    }

    fn revert_entries(&self, entries: Vec<(i64, String, String)>) -> VkResult<(usize, Vec<String>)> {
        let mut ok = 0;
        let mut conflicts = vec![];
        for (id, vault, entry) in entries {
            let u: vk_vault::UndoEntry = serde_json::from_str(&entry).map_err(|e| VkError::Other(e.to_string()))?;
            match self.open_vault(&vault).and_then(|v| v.revert(&u)) {
                Ok(()) => {
                    self.queue.mark_reverted(id)?;
                    self.sync_reverted_note(&vault, &u);
                    ok += 1;
                }
                Err(VkError::Conflict(p)) => conflicts.push(p),
                Err(e) => return Err(e),
            }
        }
        Ok((ok, conflicts))
    }

    /// « Annuler ce job » : restaure l'état d'avant chaque écriture (sauf fichiers modifiés depuis).
    pub fn undo_job(&self, job: &str) -> VkResult<(usize, Vec<String>)> {
        let _gate = self.lock_writes()?;
        self.rollback_pending_write(job)?;
        let r = self.revert_entries(self.queue.undo_for_job(job)?)?;
        if r.0 > 0 || r.1.is_empty() {
            if let Some(j) = self.queue.set_state(job, JobState::Cancelled, Some("annulé (undo)"))? {
                self.emit_job(&j);
            }
        }
        Ok(r)
    }

    /// « Annuler les N dernières heures ».
    pub fn undo_since_hours(&self, hours: i64) -> VkResult<(usize, Vec<String>)> {
        let _gate = self.lock_writes()?;
        let since = iso_hours_ago(hours);
        self.revert_entries(self.queue.undo_since(&since)?)
    }

    // ------------------------------------------------------------ jardinage

    pub fn lint(&self, vault: &str) -> VkResult<vk_garden::LintReport> {
        vk_garden::lint_with(&self.open_vault(vault)?, &self.profile().for_vault(vault))
    }

    /// Jardinage manuel : liens automatiques durcis (bidirectionnels + garde sensibilité) + couleurs du graphe.
    pub fn garden(&self, vault: &str) -> VkResult<usize> {
        let v = self.open_vault(vault)?;
        let mut n = 0;
        let profile = self.profile();
        let vcfg = profile.vault(vault).cloned();
        // `gardened = false` (ex. coffre de cours synchronisé) : pas de liens automatiques.
        if vcfg.as_ref().map(|c| c.gardened).unwrap_or(true) {
            if let Some(plan) = vk_garden::autolink_plan_with(&v, vcfg.as_ref(), None, 5, true)? {
                let r = v.apply(&plan, &today())?;
                self.queue.record_undo(&plan.job_id, vault, &r.undo)?;
                n += r.written.len();
            }
        }
        if let Some(cfg) = vcfg.as_ref() {
            let existing = v.read(".obsidian/graph.json").ok().flatten();
            let merged = vk_garden::graph_json_with(existing.as_deref(), cfg, &profile.graph, Some(v.root()));
            if let Some(u) = v.write_graph_config(&merged)? {
                self.queue.record_undo(&format!("garden-graph-{}", today()), vault, &[u])?;
                n += 1;
            }
        }
        Ok(n)
    }

    pub(crate) fn egress_sink(&self) -> Arc<dyn EgressSink> {
        Arc::new(AuditSink { queue: self.queue.clone(), hub: self.hub.clone() })
    }

    /// Capture Web opt-in (`app.allow_url_fetch = true`) : télécharge la page HTTPS via
    /// [`vk_llm::GuardedHttp::fetch_public_url`] (anti-SSRF, auditée), retire le bruit HTML
    /// (`nav`/`footer`/`aside`) et soumet le document dans le pipeline standard.
    pub fn clip_url(&self, url: &str, vault: Option<&str>) -> VkResult<(Job, bool)> {
        if !self.profile().app.allow_url_fetch {
            return Err(VkError::Config(
                "capture d'URL désactivée par défaut (activez `app.allow_url_fetch = true` dans les réglages)".into(),
            ));
        }
        let html = vk_llm::GuardedHttp::fetch_public_url(self.egress_sink(), url)?;
        let stripped = regex::Regex::new(r"(?is)<(nav|footer|aside|header)[^>]*>.*?</(nav|footer|aside|header)>")
            .map(|r| r.replace_all(&html, "").into_owned())
            .unwrap_or(html);
        let slug = url
            .trim()
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
            .take(64)
            .collect::<String>();
        let clean_slug = slug.trim_matches('-');
        let name = format!("{}.html", if clean_slug.is_empty() { "page-web" } else { clean_slug });
        let tagged = format!("<!-- source_url: {} -->\n{}", url.trim(), stripped);
        self.submit_bytes(&name, None, tagged.into_bytes(), SourceKind::Drop, vault)
    }

    /// « Où irait ce fichier ? » (écran Règles) : décision sans rien écrire.
    pub fn route_test(&self, file_name: &str, text_head: &str, vault: Option<&str>) -> VkResult<vk_route::RouteDecision> {
        let p = self.profile();
        let v = vault.map(String::from).or_else(|| self.default_vault()).ok_or_else(|| VkError::Config("aucun coffre".into()))?;
        let llm = p.llm.policy != vk_config::LlmPolicy::Off;
        let router = vk_route::Router::new(&p)?;
        Ok(router.decide(&p, &vk_route::RouteInput { file_name, text_head, vault: &v, forced_folder: None, llm_allowed: llm }))
    }

    pub fn pipeline(&self, name: &str) -> VkResult<PipelineCfg> {
        pipeline::load(&self.paths.user_presets(), &self.presets_dir, name)
    }

    pub fn pricing(&self) -> &Pricing {
        &self.pricing
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub(crate) fn redactor(&self) -> Arc<Redactor> {
        self.redactor_cache.read().unwrap_or_else(|x| x.into_inner()).clone()
    }

    /// Démarre les watchers et un worker en tâche de fond (mode daemon / app).
    pub fn spawn_daemon(self: &Arc<Self>) -> VkResult<vk_watch_handle::Handle> {
        vk_watch_handle::spawn(self.clone())
    }

    /// Relance le démon en ne scannant initialement que les watchers nouvellement ajoutés ou repris.
    pub fn respawn_daemon(self: &Arc<Self>, known: &BTreeSet<(String, PathBuf)>) -> VkResult<vk_watch_handle::Handle> {
        vk_watch_handle::spawn_incremental(self.clone(), known)
    }
}

/// Crée le dossier d'un coffre neuf (onboarding « nouveau coffre »).
fn vk_vault_bootstrap(root: &Path) -> VkResult<()> {
    std::fs::create_dir_all(root).map_err(|e| VkError::Config(format!("création du coffre {} : {e}", root.display())))
}

fn load_pricing(paths: &AppPaths, presets: &Path) -> Pricing {
    for p in [paths.user_presets().join("pricing.toml"), presets.join("pricing.toml")] {
        if let Ok(t) = std::fs::read_to_string(&p) {
            if let Ok(pr) = Pricing::parse(&t) {
                return pr;
            }
        }
    }
    Pricing::default()
}

pub mod vk_watch_handle;

#[cfg(test)]
mod tests;
