//! Profil utilisateur (`profile.toml`) et chemins de l'application.
//!
//! * Le profil est **la** source de vérité de l'utilisateur : coffres, dossiers
//!   autorisés, watchers, fournisseurs, routage, politique LLM.
//! * Il ne contient **jamais** de secret : les clés API sont dans le keyring
//!   (`vk-secrets`), référencées par l'`id` du fournisseur. `validate()` refuse
//!   un profil qui ressemble à une clé.
//! * Les données de l'app vivent hors des coffres (dossiers standard de l'OS)
//!   pour ne pas polluer la synchro Obsidian.

// Exception de frontière : ce crate écrit le profil (hors coffre).
#![allow(clippy::disallowed_methods)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
mod llm_route;
pub use llm_route::{ClassifierCfg, ClassifierMode, LlmRoute, OneOrMany, ReviewMode, RouteReview, RouteWhen};
use vk_types::{ProviderKind, ReviewPolicy, Sensitivity, VkError, VkResult};

pub mod capture;
pub mod kb_import;
pub mod vaults;
pub use capture::CaptureCfg;
pub use vaults::{VaultCandidate, VaultDetection, VaultHealth, VaultRefs};

pub const PROFILE_VERSION: u32 = 2;

// ------------------------------------------------------------------ chemins

/// Dossiers de l'application. `VK_HOME` force un dossier unique (tests, mode portable).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> VkResult<Self> {
        if let Ok(home) = std::env::var("VK_HOME") {
            return Ok(Self::under(Path::new(&home)));
        }
        let pd = directories::ProjectDirs::from("org", "vault-keeper", "Vault Keeper")
            .ok_or_else(|| VkError::Config("impossible de déterminer le dossier utilisateur".into()))?;
        Ok(Self { config_dir: pd.config_dir().to_path_buf(), data_dir: pd.data_dir().to_path_buf(), logs_dir: pd.data_dir().join("logs") })
    }
    pub fn under(root: &Path) -> Self {
        Self { config_dir: root.join("config"), data_dir: root.join("data"), logs_dir: root.join("logs") }
    }
    pub fn profile(&self) -> PathBuf {
        self.config_dir.join("profile.toml")
    }
    pub fn db(&self) -> PathBuf {
        self.data_dir.join("vk.sqlite")
    }
    /// Presets utilisateur (prioritaires sur ceux livrés avec l'app).
    pub fn user_presets(&self) -> PathBuf {
        self.config_dir.join("presets")
    }
    pub fn ensure(&self) -> VkResult<()> {
        for d in [&self.config_dir, &self.data_dir, &self.logs_dir] {
            std::fs::create_dir_all(d).map_err(|e| VkError::Config(format!("{}: {e}", d.display())))?;
        }
        Ok(())
    }
}

/// Développe `~` en début de chemin.
pub fn expand_home(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = home_dir() {
            return h.join(rest);
        }
    } else if p == "~" {
        if let Some(h) = home_dir() {
            return h;
        }
    }
    PathBuf::from(p)
}

fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

// ------------------------------------------------------------------ profil

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub version: u32,
    /// Coffre qui reçoit ce qui n'a pas de destination (dépôt « Automatique », texte, CLI).
    /// Absent ⇒ le premier de `vaults` (voir [`Profile::default_vault_id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_vault: Option<String>,
    #[serde(default)]
    pub vaults: Vec<VaultCfg>,
    #[serde(default)]
    pub watchers: Vec<WatcherCfg>,
    #[serde(default)]
    pub providers: Vec<ProviderCfg>,
    #[serde(default)]
    pub llm: LlmCfg,
    #[serde(default)]
    pub routing: RoutingCfg,
    #[serde(default)]
    pub redact: RedactCfg,
    #[serde(default)]
    pub app: AppCfg,
    #[serde(default)]
    pub capture: CaptureCfg,
    /// Réglages du graphe Obsidian communs à tous les coffres (`kb` : `graph`).
    #[serde(default, skip_serializing_if = "GraphCfg::is_empty")]
    pub graph: GraphCfg,
    /// Champs d'en-tête obligatoires par type de note (`kb` : `note_types`).
    /// Clé `default` = repli ; absent = valeurs intégrées ([`default_required_fields`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub note_types: BTreeMap<String, NoteTypeCfg>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            version: PROFILE_VERSION,
            default_vault: None,
            vaults: vec![],
            watchers: vec![],
            providers: vec![],
            llm: LlmCfg::default(),
            routing: RoutingCfg::default(),
            redact: RedactCfg::default(),
            app: AppCfg::default(),
            capture: CaptureCfg::default(),
            graph: GraphCfg::default(),
            note_types: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultCfg {
    pub id: String,
    pub path: String,
    #[serde(default = "d_archive")]
    pub archive_dir: String,
    #[serde(default = "d_inbox")]
    pub inbox_dir: String,
    #[serde(default)]
    pub sensitivity: Sensitivity,
    #[serde(default)]
    pub policy: ReviewPolicy,
    #[serde(default = "d_threshold", serialize_with = "serialize_f32_clean")]
    pub auto_threshold: f32,
    /// Snapshot `git` local avant chaque lot appliqué (jamais de push).
    #[serde(default)]
    pub git_snapshot: bool,
    /// Sauvegarde `git` locale périodique (`vk backup`) : `add -A` + commit. Ne crée jamais de dépôt.
    #[serde(default)]
    pub git_backup: bool,
    /// Après la sauvegarde, `pull --rebase` + `push` vers `origin` (opt-in : seul accès réseau
    /// hors `vk-llm`, vers le dépôt git de l'utilisateur). Exige `git_backup`.
    #[serde(default)]
    pub git_push: bool,
    /// Rôle du coffre en une phrase (`kb` : `role`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    /// Jardinage automatique (liens auto) actif ; `false` pour un coffre de
    /// cours synchronisé dont on ne veut pas modifier les notes (`kb` : `gardened`).
    #[serde(default = "d_true")]
    pub gardened: bool,
    /// Dossiers de premier niveau autorisés. Vide ⇒ tout va dans l'inbox.
    #[serde(default)]
    pub folders: BTreeMap<String, FolderCfg>,
    /// Groupes de couleurs du graphe propres à ce coffre. S'ils existent, ils
    /// remplacent les couleurs par dossier (comme `graph_groups` de `kb`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graph_groups: Vec<GraphGroup>,
    /// Surcharge de `llm.policy` pour ce coffre (ex. perso → `local_only`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_policy: Option<LlmPolicy>,
    /// Surcharge de `llm.routing` (tâche → fournisseur) pour ce coffre.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub llm_routing: BTreeMap<String, String>,
    /// Types de notes propres à ce coffre (prioritaires sur `note_types` global).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub note_types: BTreeMap<String, NoteTypeCfg>,
}

/// Un groupe de couleurs du graphe Obsidian : requête de recherche + couleur `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphGroup {
    pub query: String,
    pub color: String,
}

/// Réglages du graphe communs à tous les coffres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GraphCfg {
    /// Groupes ajoutés **avant** les autres (premier groupe qui correspond gagne).
    #[serde(default)]
    pub extra_groups: Vec<GraphGroup>,
    /// Couleurs attribuées (de façon stable, par hachage du nom) aux dossiers sans couleur.
    #[serde(default)]
    pub palette: Vec<String>,
}

impl GraphCfg {
    pub fn is_empty(&self) -> bool {
        self.extra_groups.is_empty() && self.palette.is_empty()
    }
}

/// Champs obligatoires d'un type de note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NoteTypeCfg {
    #[serde(default)]
    pub required: Vec<String>,
}

/// Valeurs intégrées (utilisées si le profil ne dit rien du type).
pub fn default_required_fields(note_type: &str) -> Vec<String> {
    let base = ["title", "type", "tags", "created"];
    let mut v: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    if note_type == "session" {
        v.push("source".into());
    }
    v
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FolderCfg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitivity: Option<Sensitivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
}

fn d_archive() -> String {
    "99-Archives".into()
}
fn d_inbox() -> String {
    "00-Inbox".into()
}
fn d_threshold() -> f32 {
    0.8
}

impl VaultCfg {
    pub fn root(&self) -> PathBuf {
        expand_home(&self.path)
    }
    /// Dossiers autorisés comme cible (inbox toujours incluse).
    pub fn allowed_folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self.folders.keys().cloned().collect();
        if !v.contains(&self.inbox_dir) {
            v.push(self.inbox_dir.clone());
        }
        v
    }
    /// Sensibilité effective d'un chemin relatif : max(coffre, dossier).
    pub fn sensitivity_of(&self, rel: &str) -> Sensitivity {
        let top = rel.split(['/', '\\']).next().unwrap_or("");
        let f = self.folders.get(top).and_then(|f| f.sensitivity).unwrap_or(Sensitivity::Public);
        f.max(self.sensitivity)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatcherCfg {
    pub id: String,
    pub path: String,
    pub vault: String,
    #[serde(default = "d_pipeline")]
    pub pipeline: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ReviewPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitivity: Option<Sensitivity>,
    /// Dossier cible forcé (sinon routage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Action D4 imposée à ce watcher (sinon règle / route / `create`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write_action: Option<String>,
    #[serde(default = "d_include")]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub paused: bool,
    /// Synchro de cours : le dossier cible est le dossier du fichier, relatif à
    /// la racine du watcher (`BA1/INFO/INFO-F101 Prog/cours.pdf` → dossier
    /// `BA1/INFO/INFO-F101 Prog`), au lieu du routage. Exclusif avec `folder`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirror: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn d_pipeline() -> String {
    "ingest-default".into()
}
fn d_include() -> Vec<String> {
    vec!["*".into()]
}

impl WatcherCfg {
    pub fn root(&self) -> PathBuf {
        expand_home(&self.path)
    }
    /// Le fichier (nom ou chemin relatif) passe-t-il les filtres glob ?
    pub fn compile_matcher(&self) -> CompiledWatcherMatcher {
        let build = |pats: &[String]| {
            let mut b = globset::GlobSetBuilder::new();
            for p in pats {
                if let Ok(g) = globset::GlobBuilder::new(p).literal_separator(false).case_insensitive(true).build() {
                    b.add(g);
                }
            }
            b.build().ok()
        };
        CompiledWatcherMatcher { include: build(&self.include), exclude: build(&self.exclude) }
    }

    pub fn matches(&self, rel: &str) -> bool {
        self.compile_matcher().matches(rel)
    }
}

/// Filtre glob précompilé pour un watcher (évite de recompiler les `GlobSet` sur chaque fichier).
#[derive(Debug, Clone)]
pub struct CompiledWatcherMatcher {
    include: Option<globset::GlobSet>,
    exclude: Option<globset::GlobSet>,
}

impl CompiledWatcherMatcher {
    pub fn matches(&self, rel: &str) -> bool {
        let name = Path::new(rel).file_name().and_then(|n| n.to_str()).unwrap_or(rel);
        let inc = self.include.as_ref().is_some_and(|s| s.is_match(rel) || s.is_match(name));
        let exc = self.exclude.as_ref().is_some_and(|s| s.is_match(rel) || s.is_match(name));
        inc && !exc
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderCfg {
    pub id: String,
    pub kind: ProviderKind,
    /// `anthropic` | `openai` (tout endpoint OpenAI-compatible) | `ollama`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flavor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_fast: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_smart: Option<String>,
    /// Agent CLI : binaire à lancer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Agent CLI : adaptateur (`claude-code`, `codex`, `gemini`, `generic`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<BudgetCfg>,
    #[serde(default = "d_timeout")]
    pub timeout_s: u64,
    /// `false` = ignoré par la sélection et le routage (profil v2).
    #[serde(default = "d_true")]
    pub enabled: bool,
    /// Plus petit = essayé d'abord, à type égal (défaut 100, profil v2).
    #[serde(default = "d_priority")]
    pub priority: i32,
}

fn d_priority() -> i32 {
    100
}

fn d_timeout() -> u64 {
    120
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetCfg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_cost: Option<f64>,
    #[serde(default)]
    pub mode: BudgetMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BudgetMode {
    /// Alerte seulement.
    Soft,
    /// Bloque : le job passe en `WaitingBudget`.
    #[default]
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LlmPolicy {
    LocalOnly,
    #[default]
    LocalFirst,
    CloudFirst,
    /// Pas d'IA du tout : règles déterministes seulement.
    Off,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmCfg {
    #[serde(default)]
    pub policy: LlmPolicy,
    /// tâche (`classify`, `distill`, `recap`) → id de fournisseur.
    #[serde(default)]
    pub routing: BTreeMap<String, String>,
    /// Si le fournisseur cloud est en pause, router vers un local s'il existe.
    #[serde(default = "d_true")]
    pub local_fallback: bool,
    /// Budget mensuel global (USD) pour l'ensemble des fournisseurs cloud (mode hard).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_budget: Option<f64>,
    /// Classeur de documents (D2).
    #[serde(default)]
    pub classifier: ClassifierCfg,
    /// Table de routage par contenu (D2), premier match gagne.
    #[serde(default)]
    pub routes: Vec<LlmRoute>,
}

fn d_true() -> bool {
    true
}

impl Default for LlmCfg {
    fn default() -> Self {
        Self {
            policy: LlmPolicy::default(),
            routing: BTreeMap::new(),
            local_fallback: true,
            monthly_budget: None,
            classifier: ClassifierCfg::default(),
            routes: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RoutingCfg {
    #[serde(default)]
    pub rules: Vec<RoutingRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    /// Regex (insensible à la casse) appliquée au nom de fichier…
    pub pattern: String,
    /// …ou, si `on = "content"`, au début du texte converti.
    #[serde(default = "d_on")]
    pub on: String,
    /// `route` | `skip` | `inbox` | `archive_only`
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_type: Option<String>,
    /// Action D4 imposée par cette règle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write_action: Option<String>,
}

fn d_on() -> String {
    "name".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedactCfg {
    /// Regex utilisateur ajoutées aux motifs intégrés.
    #[serde(default)]
    pub extra_patterns: Vec<String>,
    /// Détecteur d'entropie (jetons aléatoires longs).
    #[serde(default = "d_true")]
    pub entropy: bool,
}

impl Default for RedactCfg {
    fn default() -> Self {
        Self { extra_patterns: vec![], entropy: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppCfg {
    #[serde(default = "d_true")]
    pub ascii_background: bool,
    /// Réservé (actuellement sans effet / no-op) : les mises à jour sont manuelles via GitHub Releases.
    /// Conservé pour la compatibilité des profils existants (`false` par défaut).
    #[serde(default)]
    pub updates: bool,
    #[serde(default = "d_lang")]
    pub language: String,
    #[serde(default = "d_pipeline")]
    pub default_pipeline: String,
    /// Afficher le prompt exact avant envoi (mode revue).
    #[serde(default = "d_true")]
    pub preview_prompts: bool,
    /// Profil de régulation thermique (Lot E1, `docs/architecture/thermal.md`).
    #[serde(default)]
    pub thermal_mode: vk_types::system::ThermalMode,
    /// Raccourci global OS pour la pause (`None` par défaut : ne détourne pas ⌘⇧P de VS Code / Obsidian).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_pause_shortcut: Option<String>,
    /// Raccourci global OS pour ouvrir le dépôt / la capture rapide (`None` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_capture_shortcut: Option<String>,
    /// Chemin du modèle Whisper (`ggml-*.bin`) pour la transcription locale (repli sur `VK_WHISPER_MODEL`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper_model: Option<String>,
    /// Capture d'URL web distante (opt-in strict : `false` par défaut, zéro réseau).
    #[serde(default)]
    pub allow_url_fetch: bool,
    /// Modèle d'embeddings local Ollama (opt-in : `None` par défaut, ex. `nomic-embed-text`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embed_model: Option<String>,
}

fn d_lang() -> String {
    "fr".into()
}

impl Default for AppCfg {
    fn default() -> Self {
        Self {
            ascii_background: true,
            updates: false,
            language: d_lang(),
            default_pipeline: d_pipeline(),
            preview_prompts: true,
            thermal_mode: Default::default(),
            global_pause_shortcut: None,
            quick_capture_shortcut: None,
            whisper_model: None,
            allow_url_fetch: false,
            embed_model: None,
        }
    }
}

// ------------------------------------------------------------------ chargement / validation

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

fn file_hash(path: &Path) -> VkResult<String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(sha256_hex(&bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(VkError::Config(format!("{}: {e}", path.display()))),
    }
}

/// Verrou consultatif sur un fichier voisin (`<stem>.lock`, ex. `profile.lock`) via `create_new`.
struct ProfileLock {
    path: PathBuf,
}

impl ProfileLock {
    fn acquire(profile_path: &Path) -> VkResult<Self> {
        use std::io::Write;
        use std::time::{Duration, Instant, SystemTime};

        let lock_path = profile_path.with_extension("lock");
        let deadline = Instant::now() + Duration::from_secs(5);
        let stale_after = Duration::from_secs(30);
        let mut backoff = Duration::from_millis(5);

        loop {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock_path) {
                Ok(mut f) => {
                    let _ = write!(f, "{}", std::process::id());
                    return Ok(Self { path: lock_path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if let Ok(meta) = std::fs::metadata(&lock_path) {
                        if let Ok(modified) = meta.modified() {
                            if SystemTime::now().duration_since(modified).is_ok_and(|age| age > stale_after) {
                                let _ = std::fs::remove_file(&lock_path);
                                continue;
                            }
                        }
                    }
                    if Instant::now() >= deadline {
                        return Err(VkError::Conflict(format!("verrou de profil occupé ({})", lock_path.display())));
                    }
                    std::thread::sleep(backoff);
                    backoff = (backoff * 2).min(Duration::from_millis(25));
                }
                Err(e) => {
                    return Err(VkError::Config(format!("verrou {}: {e}", lock_path.display())));
                }
            }
        }
    }
}

impl Drop for ProfileLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn write_atomic(path: &Path, text: &str) -> VkResult<()> {
    use std::io::Write;
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("profile");
    let tmp_name = format!("{stem}.{}.{seq}.toml.tmp", std::process::id());
    let tmp = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(VkError::Config(e.to_string()));
    }
    Ok(())
}

impl Profile {
    pub fn parse(text: &str) -> VkResult<Self> {
        let raw: toml::Value = toml::from_str(text).map_err(|e| VkError::Config(format!("TOML invalide : {e}")))?;
        if raw.as_table().is_some_and(|t| t.is_empty()) {
            return Err(VkError::Config("profil vide : aucun champ défini".into()));
        }
        let migrated = migrate(raw)?;
        let p: Profile = migrated.try_into().map_err(|e| VkError::Config(format!("profil invalide : {e}")))?;
        let errs = p.validate();
        if !errs.is_empty() {
            return Err(VkError::Config(errs.join(" ; ")));
        }
        Ok(p)
    }

    pub fn load(path: &Path) -> VkResult<Self> {
        let t = std::fs::read_to_string(path).map_err(|e| VkError::Config(format!("{}: {e}", path.display())))?;
        Self::parse(&t)
    }

    /// Charge le profil et retourne le SHA-256 hexadécimal des octets TOML bruts
    /// (ou un profil par défaut avec empreinte vide `""` si le fichier n'existe pas).
    pub fn load_with_hash(path: &Path) -> VkResult<(Self, String)> {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Self::default(), String::new())),
            Err(e) => return Err(VkError::Config(format!("{}: {e}", path.display()))),
        };
        let hash = sha256_hex(&bytes);
        let text = String::from_utf8(bytes).map_err(|e| VkError::Config(format!("{}: UTF-8 invalide : {e}", path.display())))?;
        let profile = Self::parse(&text)?;
        Ok((profile, hash))
    }

    pub fn to_toml(&self) -> VkResult<String> {
        let body = toml::to_string_pretty(self).map_err(|e| VkError::Config(e.to_string()))?;
        Ok(format!(
            "# Profil Vault Keeper — lisible, partageable, SANS secret.\n\
             # Les clés API sont dans le trousseau de l'OS (référencées par l'id du fournisseur).\n\
             # Doc : docs/architecture/overview.md §11\n\n{body}"
        ))
    }

    /// Écriture atomique (temp unique + `sync_all` + rename) sous verrou voisin,
    /// avec vérification CAS optionnelle sur le SHA-256 courant du fichier disque.
    /// Retourne la nouvelle empreinte SHA-256 hexadécimale.
    pub fn save_checked(&self, path: &Path, expected_hash: Option<&str>) -> VkResult<String> {
        let errs = self.validate();
        if !errs.is_empty() {
            return Err(VkError::Config(errs.join(" ; ")));
        }
        let text = self.to_toml()?;
        let new_hash = sha256_hex(text.as_bytes());
        if let Some(d) = path.parent() {
            if !d.as_os_str().is_empty() {
                std::fs::create_dir_all(d).map_err(|e| VkError::Config(e.to_string()))?;
            }
        }
        let _lock = ProfileLock::acquire(path)?;
        if let Some(exp) = expected_hash {
            let current = file_hash(path)?;
            if current != exp {
                return Err(VkError::Conflict(format!(
                    "le profil {} a été modifié entre-temps (attendu {exp}, actuel {current})",
                    path.display()
                )));
            }
        }
        write_atomic(path, &text)?;
        Ok(new_hash)
    }

    /// Écriture atomique (temp unique + `sync_all` + rename) du profil, après validation.
    pub fn save(&self, path: &Path) -> VkResult<()> {
        self.save_checked(path, None)?;
        Ok(())
    }

    pub fn vault(&self, id: &str) -> Option<&VaultCfg> {
        self.vaults.iter().find(|v| v.id == id)
    }
    pub fn provider(&self, id: &str) -> Option<&ProviderCfg> {
        self.providers.iter().find(|p| p.id == id)
    }
    pub fn watcher(&self, id: &str) -> Option<&WatcherCfg> {
        self.watchers.iter().find(|w| w.id == id)
    }

    /// Champs d'en-tête obligatoires pour un type : profil (type, puis `default`), sinon valeurs intégrées.
    pub fn required_fields(&self, note_type: &str) -> Vec<String> {
        self.note_types
            .get(note_type)
            .or_else(|| self.note_types.get("default"))
            .map(|t| t.required.clone())
            .unwrap_or_else(|| default_required_fields(note_type))
    }

    /// Liste de toutes les erreurs (vide = valide).
    pub fn validate(&self) -> Vec<String> {
        let mut e = vec![];
        if self.version != PROFILE_VERSION {
            e.push(format!("version {} non supportée", self.version));
        }
        let mut ids = std::collections::BTreeSet::new();
        for v in &self.vaults {
            if !ids.insert(format!("v:{}", v.id)) {
                e.push(format!("coffre en double : {}", v.id));
            }
            if !valid_id(&v.id) {
                e.push(format!("id de coffre invalide : {}", v.id));
            }
            if !(0.0..=1.0).contains(&v.auto_threshold) {
                e.push(format!("{}: auto_threshold hors [0,1]", v.id));
            }
            if v.git_push && !v.git_backup {
                e.push(format!("{}: git_push exige git_backup = true", v.id));
            }
            for name in v.folders.keys().chain([&v.inbox_dir, &v.archive_dir]) {
                if !vk_types::distill::is_safe_relative(name) || name.contains('/') {
                    e.push(format!("{}: nom de dossier invalide « {name} »", v.id));
                }
            }
            for (name, f) in &v.folders {
                if let Some(c) = &f.color {
                    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
                    if !ok {
                        e.push(format!("{}/{name}: couleur invalide {c}", v.id));
                    }
                }
            }
        }
        let color_ok = |c: &str| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit());
        for g in self.graph.extra_groups.iter().chain(self.vaults.iter().flat_map(|v| v.graph_groups.iter())) {
            if g.query.trim().is_empty() || !color_ok(&g.color) {
                e.push(format!("graphe : groupe invalide (requête « {} », couleur {})", g.query, g.color));
            }
        }
        for c in &self.graph.palette {
            if !color_ok(c) {
                e.push(format!("graphe.palette : couleur invalide {c}"));
            }
        }
        for (ty, t) in &self.note_types {
            if ty.is_empty() || t.required.iter().any(|f| f.trim().is_empty()) {
                e.push(format!("note_types.{ty} : champ requis vide"));
            }
        }
        for w in &self.watchers {
            if w.mirror && w.folder.is_some() {
                e.push(format!("watcher {} : `mirror` et `folder` sont exclusifs", w.id));
            }
            if !ids.insert(format!("w:{}", w.id)) {
                e.push(format!("watcher en double : {}", w.id));
            }
            if self.vault(&w.vault).is_none() {
                e.push(format!("watcher {} → coffre inconnu {}", w.id, w.vault));
            }
            for g in w.include.iter().chain(&w.exclude) {
                if globset::Glob::new(g).is_err() {
                    e.push(format!("watcher {}: glob invalide {g}", w.id));
                }
            }
            if !w.path.trim().is_empty() {
                let wr = normalize_root(&w.root());
                for v in &self.vaults {
                    if v.path.trim().is_empty() {
                        continue;
                    }
                    let vr = normalize_root(&v.root());
                    if wr.starts_with(&vr) || vr.starts_with(&wr) {
                        e.push(format!(
                            "watcher {} ({}) chevauche le coffre {} ({}) : boucle d'ingestion interdite",
                            w.id, w.path, v.id, v.path
                        ));
                    }
                }
            }
        }
        for p in &self.providers {
            if !ids.insert(format!("p:{}", p.id)) {
                e.push(format!("fournisseur en double : {}", p.id));
            }
            if !valid_id(&p.id) {
                e.push(format!("id de fournisseur invalide : {}", p.id));
            }
            // Une valeur `--model` commençant par « - » serait lue comme une option par l'agent CLI.
            for (champ, m) in [("model_fast", &p.model_fast), ("model_smart", &p.model_smart)] {
                if m.as_deref().is_some_and(|m| m.trim_start().starts_with('-')) {
                    e.push(format!("{}: {champ} ne doit pas commencer par « - »", p.id));
                }
            }
            match p.kind {
                ProviderKind::Agent => {
                    if p.command.as_deref().unwrap_or("").is_empty() {
                        e.push(format!("{}: agent sans `command`", p.id));
                    }
                }
                ProviderKind::Local => match p.base_url.as_deref() {
                    Some(u) if is_loopback_url(u) => {}
                    Some(u) => e.push(format!("{}: un fournisseur local doit viser 127.0.0.1/::1/localhost (reçu {u})", p.id)),
                    None => e.push(format!("{}: base_url manquante", p.id)),
                },
                ProviderKind::Api => {
                    if let Some(u) = &p.base_url {
                        if !u.starts_with("https://") {
                            e.push(format!("{}: API distante en HTTPS obligatoire", p.id));
                        }
                    }
                }
            }
        }
        if let Some(d) = &self.default_vault {
            if self.vault(d).is_none() {
                e.push(format!("default_vault → coffre inconnu {d}"));
            }
        }
        for v in &self.vaults {
            for (task, pid) in &v.llm_routing {
                if !["classify", "distill", "recap"].contains(&task.as_str()) {
                    e.push(format!("{}: llm_routing, tâche inconnue {task}", v.id));
                }
                if self.provider(pid).is_none() {
                    e.push(format!("{}: llm_routing.{task} → fournisseur inconnu {pid}", v.id));
                }
            }
            for (ty, t) in &v.note_types {
                if ty.is_empty() || t.required.iter().any(|f| f.trim().is_empty()) {
                    e.push(format!("{}: note_types.{ty} : champ requis vide", v.id));
                }
            }
        }
        for (task, pid) in &self.llm.routing {
            if !["classify", "distill", "recap"].contains(&task.as_str()) {
                e.push(format!("llm.routing: tâche inconnue {task}"));
            }
            if self.provider(pid).is_none() {
                e.push(format!("llm.routing.{task} → fournisseur inconnu {pid}"));
            }
        }
        for r in &self.routing.rules {
            if regex::Regex::new(&r.pattern).is_err() {
                e.push(format!("règle : regex invalide {}", r.pattern));
            }
            if !matches!(r.on.as_str(), "name" | "content") {
                e.push(format!("règle {} : cible `on` inconnue {} (attendu `name` ou `content`)", r.pattern, r.on));
            }
            match r.action.as_str() {
                "route" => match (&r.vault, &r.folder) {
                    (Some(v), Some(f)) => match self.vault(v) {
                        Some(vc) if vc.allowed_folders().contains(f) => {}
                        Some(_) => e.push(format!("règle {} : dossier {f} non autorisé dans {v}", r.pattern)),
                        None => e.push(format!("règle {} : coffre inconnu {v}", r.pattern)),
                    },
                    _ => e.push(format!("règle {} : `route` exige vault + folder", r.pattern)),
                },
                "inbox" => {
                    if let Some(v) = &r.vault {
                        if self.vault(v).is_none() {
                            e.push(format!("règle {} (`inbox`) : coffre inconnu {v}", r.pattern));
                        }
                    }
                }
                "archive_only" => {
                    if let Some(v) = &r.vault {
                        if self.vault(v).is_none() {
                            e.push(format!("règle {} (`archive_only`) : coffre inconnu {v}", r.pattern));
                        }
                    }
                    if r.folder.as_deref().is_some_and(|f| !f.trim().is_empty()) {
                        e.push(format!("règle {} (`archive_only`) : `folder` non autorisé", r.pattern));
                    }
                }
                "skip" => {
                    if let Some(v) = &r.vault {
                        if self.vault(v).is_none() {
                            e.push(format!("règle {} (`skip`) : coffre inconnu {v}", r.pattern));
                        }
                    }
                    if r.folder.as_deref().is_some_and(|f| !f.trim().is_empty()) {
                        e.push(format!("règle {} (`skip`) : `folder` non autorisé", r.pattern));
                    }
                }
                _ => e.push(format!("règle {} : action inconnue {}", r.pattern, r.action)),
            }
        }
        self.validate_llm_routes(&mut e);
        for p in &self.redact.extra_patterns {
            if regex::Regex::new(p).is_err() {
                e.push(format!("redact : regex invalide {p}"));
            }
        }
        e.extend(self.capture.validate(|id| self.vault(id).is_some()));
        // Aucun secret dans le profil (P : secrets jamais sur disque en clair).
        if let Ok(text) = toml::to_string(self) {
            if looks_like_secret(&text) {
                e.push("le profil semble contenir une clé/jeton : utilisez le trousseau (vk secrets set)".into());
            }
        }
        e
    }
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn is_loopback_url(u: &str) -> bool {
    let rest = u.strip_prefix("http://").or_else(|| u.strip_prefix("https://")).unwrap_or("");
    let host =
        if let Some(r) = rest.strip_prefix('[') { r.split(']').next().unwrap_or("") } else { rest.split(['/', ':']).next().unwrap_or("") };
    matches!(host, "127.0.0.1" | "::1" | "localhost")
}

/// Canonicalise un chemin existant ou nettoie lexicalement `.` / `..` s'il n'existe pas encore.
pub fn normalize_root(path: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(path) {
        return c;
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn looks_like_secret(text: &str) -> bool {
    let pats = [
        r"sk-[A-Za-z0-9_-]{20,}",
        r"gh[pousr]_[A-Za-z0-9]{30,}",
        r"AKIA[0-9A-Z]{16}",
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----",
        r#"(?i)(api[_-]?key|secret|token|password)\s*=\s*"[^"]{12,}""#,
    ];
    pats.iter().any(|p| regex::Regex::new(p).map(|r| r.is_match(text)).unwrap_or(false))
}

/// Migrations de version (v0 → v1 …). Travaille sur la valeur TOML brute.
pub fn migrate(mut v: toml::Value) -> VkResult<toml::Value> {
    let mut ver = v.get("version").and_then(|x| x.as_integer()).unwrap_or(0);
    if ver == 0 {
        // v0 (pré-version) : `[[vault]]` au singulier → `[[vaults]]`.
        if let Some(t) = v.as_table_mut() {
            if let Some(old) = t.remove("vault") {
                t.insert("vaults".into(), old);
            }
            t.insert("version".into(), toml::Value::Integer(1));
        }
        ver = 1;
    }
    if ver > PROFILE_VERSION as i64 {
        return Err(VkError::Config(format!("profil version {ver} plus récent que l'app (v{PROFILE_VERSION}) : mettez l'app à jour")));
    }
    if ver == 1 {
        // v1 → v2 : `enabled` / `priority` des fournisseurs ont des défauts serde.
        if let Some(t) = v.as_table_mut() {
            t.insert("version".into(), toml::Value::Integer(2));
        }
    }
    Ok(v)
}

/// Sérialise un `f32` via sa représentation décimale la plus courte (`0.8` au lieu de `0.800000011920929` en TOML).
pub(crate) fn serialize_f32_clean<S: serde::Serializer>(val: &f32, s: S) -> Result<S::Ok, S::Error> {
    match format!("{val}").parse::<f64>() {
        Ok(clean) => s.serialize_f64(clean),
        Err(_) => s.serialize_f32(*val),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_routes;
