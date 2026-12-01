//! Types de domaine purs de Vault Keeper.
//!
//! Invariant : **aucune IO** dans ce crate (pas de `std::fs`, pas de réseau,
//! pas d'horloge système sauf via les constructeurs explicites `*_now`).
//! Tout ce qui circule entre les crates (et vers l'UI via IPC) est défini ici.

use serde::{Deserialize, Serialize};
use std::fmt;

pub mod actions;
pub mod capture;
pub mod classify;
pub mod detect;
pub mod distill;
pub mod preset;
pub mod provider;
pub use detect::{DetectedAgent, LlmDetection, OllamaProbe};
pub mod system;
pub mod vault_scan;
pub use capture::{CaptureOutput, CapturedFact, FactKind, FactStatus, SessionRecap};
pub use distill::{DistillLink, DistillOutput};
pub use preset::{PresetDiff, PresetInfo, PresetRuleBrief};
pub use vault_scan::{FoundVault, VaultScan, VaultScanKind};

/// Identifiant de job (hex, 16 caractères).
pub type JobId = String;
/// Identifiant de fournisseur LLM tel que déclaré dans le profil.
pub type ProviderId = String;
/// Identifiant de coffre tel que déclaré dans le profil.
pub type VaultId = String;

// ------------------------------------------------------------------ jobs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum JobKind {
    /// Un fichier à ingérer (drop, watcher, CLI, hook).
    Ingest,
    /// Un texte brut (ex. récap de session envoyé par un hook).
    Text,
    /// Passe de jardinage sur un coffre.
    Garden,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum SourceKind {
    Drop,
    Watcher { id: String },
    Cli,
    Hook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SourceRef {
    pub origin: SourceKind,
    /// Chemin d'origine (absent pour un texte pur).
    pub path: Option<String>,
    /// Nom affichable (nom de fichier ou titre).
    pub name: String,
    /// SHA-256 hex du contenu brut — clé de déduplication.
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum JobState {
    Queued,
    Running,
    Paused,
    WaitingBudget,
    NeedsReview,
    Applied,
    Failed,
    Cancelled,
    /// Ignoré par une règle (`action = "skip"`) ou doublon.
    Skipped,
}

impl JobState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Applied | Self::Failed | Self::Cancelled | Self::Skipped)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::WaitingBudget => "waiting_budget",
            Self::NeedsReview => "needs_review",
            Self::Applied => "applied",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "queued" => Self::Queued,
            "running" => Self::Running,
            "paused" => Self::Paused,
            "waiting_budget" => Self::WaitingBudget,
            "needs_review" => Self::NeedsReview,
            "applied" => Self::Applied,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "skipped" => Self::Skipped,
            _ => return None,
        })
    }
}

/// Étapes du pipeline, dans l'ordre. Chaque étape est idempotente et son
/// résultat est persisté (reprise après crash / pause / budget).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Stage {
    Detect,
    Convert,
    Archive,
    Redact,
    /// Classification (optionnelle) : nature, langue, sensibilité du document.
    Classify,
    Route,
    Distill,
    Plan,
    Review,
    Apply,
    Garden,
}

impl Stage {
    pub const ALL: [Stage; 11] = [
        Stage::Detect,
        Stage::Convert,
        Stage::Archive,
        Stage::Redact,
        Stage::Classify,
        Stage::Route,
        Stage::Distill,
        Stage::Plan,
        Stage::Review,
        Stage::Apply,
        Stage::Garden,
    ];
    pub fn next(self) -> Option<Stage> {
        let i = Self::ALL.iter().position(|s| *s == self)?;
        Self::ALL.get(i + 1).copied()
    }
    /// Étapes qui consomment des tokens (bloquées par la pause / le budget).
    pub fn uses_llm(self) -> bool {
        matches!(self, Stage::Classify | Stage::Route | Stage::Distill)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Detect => "detect",
            Stage::Convert => "convert",
            Stage::Archive => "archive",
            Stage::Redact => "redact",
            Stage::Classify => "classify",
            Stage::Route => "route",
            Stage::Distill => "distill",
            Stage::Plan => "plan",
            Stage::Review => "review",
            Stage::Apply => "apply",
            Stage::Garden => "garden",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|st| st.as_str() == s)
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Job {
    pub id: JobId,
    pub kind: JobKind,
    pub source: SourceRef,
    pub state: JobState,
    pub stage: Stage,
    pub attempts: u32,
    pub priority: i32,
    pub est_tokens: u64,
    /// Coffre cible (si connu à ce stade).
    pub vault: Option<VaultId>,
    /// Pipeline appliqué (nom de `presets/pipelines/*.toml`).
    pub pipeline: String,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// Acquittement de la notification d'échec ; NULL dès que le job quitte `failed`.
    #[serde(default)]
    pub acked_at: Option<String>,
}

// ------------------------------------------------------------------ politiques

/// Sensibilité d'un dossier / coffre / watcher. Ordonnée : `Secret` est la plus stricte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Sensitivity {
    Public,
    #[default]
    Private,
    /// Ne quitte jamais la machine : fournisseurs `local` uniquement.
    Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ReviewPolicy {
    /// Appliqué automatiquement si confiance ≥ seuil, sinon revue.
    Auto,
    /// Toujours en revue humaine (défaut à l'installation).
    #[default]
    Review,
    /// Aucun LLM : règles déterministes seulement.
    NeverLlm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ProviderKind {
    /// API HTTPS (Anthropic, OpenAI, Mistral, OpenRouter, OpenAI-compatible…).
    Api,
    /// Serveur local sur 127.0.0.1 / ::1 (Ollama, LM Studio, llama.cpp).
    Local,
    /// Agent CLI en sous-process (claude, codex, gemini…).
    Agent,
}

impl ProviderKind {
    /// Un fournisseur peut-il recevoir un contenu de cette sensibilité ?
    pub fn allows(self, s: Sensitivity) -> bool {
        match s {
            Sensitivity::Secret => self == ProviderKind::Local,
            _ => true,
        }
    }
}

// ------------------------------------------------------------------ WritePlan

/// Opération d'écriture. **Jamais** de suppression ni de réécriture d'une note
/// existante (hors note créée par le même plan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WriteOp {
    CreateNote {
        path: String,
        frontmatter: Vec<(String, String)>,
        body: String,
    },
    AppendSection {
        path: String,
        heading: String,
        body: String,
    },
    /// Puce datée, anti-doublon.
    AppendBullet {
        path: String,
        section: String,
        bullet: String,
    },
    AddLink {
        from: String,
        to: String,
        label: String,
    },
    MoveToInbox {
        path: String,
        reason: String,
    },
}

impl WriteOp {
    /// Chemin (relatif au coffre) touché par l'opération.
    pub fn target(&self) -> &str {
        match self {
            WriteOp::CreateNote { path, .. }
            | WriteOp::AppendSection { path, .. }
            | WriteOp::AppendBullet { path, .. }
            | WriteOp::MoveToInbox { path, .. } => path,
            WriteOp::AddLink { from, .. } => from,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            WriteOp::CreateNote { .. } => "create_note",
            WriteOp::AppendSection { .. } => "append_section",
            WriteOp::AppendBullet { .. } => "append_bullet",
            WriteOp::AddLink { .. } => "add_link",
            WriteOp::MoveToInbox { .. } => "move_to_inbox",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WritePlan {
    pub job_id: JobId,
    pub vault: VaultId,
    pub ops: Vec<WriteOp>,
    /// 0.0 – 1.0
    pub confidence: f32,
    pub rationale: String,
    pub provider_usage: Vec<Usage>,
    /// Empreinte (SHA-256) de chaque fichier ciblé au moment de la
    /// planification (`None` = n'existait pas). `vk-vault` refuse d'appliquer
    /// si le fichier a changé entre-temps (Obsidian, synchro…) → replanifier.
    #[serde(default)]
    pub base: Vec<(String, Option<String>)>,
}

/// Aperçu d'une opération : état avant / après, pour l'écran Revue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OpPreview {
    pub op: String,
    pub path: String,
    pub before: Option<String>,
    pub after: String,
}

/// Nature d'une écriture appliquée (déduite du journal d'annulation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum FileChangeKind {
    Created,
    Modified,
    Moved,
}

/// Un fichier touché par un job appliqué.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HistoryFile {
    /// Identifiant du coffre concerné (distingue les chemins identiques entre coffres).
    #[serde(default)]
    pub vault: VaultId,
    /// Nom du dossier du coffre (tel qu'Obsidian l'affiche).
    #[serde(default)]
    pub vault_name: Option<String>,
    /// Chemin relatif au coffre, séparateur `/`.
    pub path: String,
    pub kind: FileChangeKind,
    /// Écriture annulée depuis (undo).
    pub reverted: bool,
}

/// Une ligne de l'écran Historique : ce qu'un job a réellement écrit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HistoryEntry {
    pub job_id: JobId,
    pub source_name: String,
    pub state: JobState,
    /// Date de dernière mise à jour du job (ISO 8601).
    pub updated_at: String,
    pub vault_id: Option<VaultId>,
    /// Nom du dossier du coffre (celui qu'Obsidian affiche).
    pub vault_name: Option<String>,
    pub last_error: Option<String>,
    pub files: Vec<HistoryFile>,
}

/// Différence d'un fichier écrit par un job : avant (journal) / maintenant (coffre).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HistoryDiff {
    #[serde(default)]
    pub vault: VaultId,
    pub path: String,
    pub kind: FileChangeKind,
    /// Contenu avant l'écriture (`None` = le fichier n'existait pas).
    pub before: Option<String>,
    /// Contenu actuel dans le coffre (`None` = fichier absent / supprimé).
    pub after: Option<String>,
    /// Le fichier a changé depuis l'écriture de l'app (édition dans Obsidian, undo…).
    pub changed_since: bool,
}

/// Fichier refusé lors d'un dépôt manuel, avec le motif exploitable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DropRejection {
    pub path: String,
    pub reason: String,
}

/// Résultat détaillé d'un lot de dépôt manuel (nouveaux jobs, doublons, dossiers, refus, troncature).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DropReport {
    pub added: Vec<Job>,
    pub duplicates: Vec<Job>,
    pub rejected: Vec<DropRejection>,
    pub directories: Vec<String>,
    pub truncated: usize,
}

/// Résultat détaillé d'une opération d'annulation (undo).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UndoReport {
    pub reverted: usize,
    pub reverted_paths: Vec<String>,
    pub conflicts: Vec<String>,
    pub errors: Vec<String>,
}

// ------------------------------------------------------------------ LLM

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Usage {
    pub provider: ProviderId,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub cost_estimate: f64,
    /// `false` = estimé (agent CLI sans compteur), `true` = mesuré par le fournisseur.
    pub measured: bool,
    pub job_id: Option<JobId>,
    pub at: String,
    pub latency_ms: u64,
}

impl Usage {
    pub fn total_tokens(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum LlmTask {
    Classify,
    Distill,
    Recap,
}

impl LlmTask {
    pub fn as_str(self) -> &'static str {
        match self {
            LlmTask::Classify => "classify",
            LlmTask::Distill => "distill",
            LlmTask::Recap => "recap",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmRequest {
    pub task: LlmTask,
    pub system: String,
    /// Contenu déjà **masqué** (étape Redact).
    pub prompt: String,
    pub max_output_tokens: u32,
    pub sensitivity: Sensitivity,
    pub job_id: Option<JobId>,
    /// Modèle imposé par une route (D2) ; sinon `model_fast` / `model_smart` du fournisseur.
    #[serde(default)]
    pub model: Option<String>,
    /// Bridage thermique pour un fournisseur local (Ollama) ; ignoré ailleurs.
    #[serde(default)]
    pub local: system::LocalHints,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenEstimate {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Estimation grossière (≈ 4 caractères / token), utilisée avant l'appel et
/// pour les agents CLI qui ne rapportent pas leur consommation.
pub fn estimate_tokens(text: &str) -> u64 {
    let chars = text.chars().count() as u64;
    chars.div_ceil(4).max(1)
}

// ------------------------------------------------------------------ pause / événements

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "scope", content = "id")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PauseScope {
    Global,
    Provider(ProviderId),
    Source(String),
}

impl PauseScope {
    pub fn key(&self) -> String {
        match self {
            PauseScope::Global => "global".into(),
            PauseScope::Provider(p) => format!("provider:{p}"),
            PauseScope::Source(s) => format!("source:{s}"),
        }
    }
    pub fn from_key(k: &str) -> Option<Self> {
        if k == "global" {
            return Some(PauseScope::Global);
        }
        if let Some(p) = k.strip_prefix("provider:") {
            return Some(PauseScope::Provider(p.to_string()));
        }
        k.strip_prefix("source:").map(|s| PauseScope::Source(s.to_string()))
    }
}

/// Entrée du journal d'audit réseau : **jamais** le contenu, seulement un hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EgressRecord {
    pub at: String,
    pub provider: ProviderId,
    pub host: String,
    pub bytes_out: u64,
    pub bytes_in: u64,
    pub tokens: u64,
    pub payload_sha256: String,
    pub allowed: bool,
    pub reason: String,
}

/// Événements poussés vers l'UI (et la CLI en mode `--follow`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Event {
    JobUpdated {
        job: Job,
    },
    UsageRecorded {
        usage: Usage,
    },
    /// Coût estimé d'un appel, émis **avant** l'envoi (jamais après `UsageRecorded` du même appel).
    CostEstimated {
        job_id: JobId,
        provider: ProviderId,
        model: String,
        input_tokens: u64,
        output_tokens: u64,
        cost_usd: f64,
    },
    PauseChanged {
        scope: PauseScope,
        paused: bool,
    },
    Egress {
        record: EgressRecord,
    },
    Log {
        level: String,
        message: String,
    },
    SystemChanged {
        status: system::ThermalStatus,
    },
}

// ------------------------------------------------------------------ erreurs

#[derive(Debug, thiserror::Error)]
pub enum VkError {
    #[error("chemin refusé par le jail : {0}")]
    Jail(String),
    #[error("dossier non autorisé : {0}")]
    FolderNotAllowed(String),
    #[error("note verrouillée (vk_lock) : {0}")]
    Locked(String),
    #[error("conflit : {0} a été modifié depuis la planification")]
    Conflict(String),
    #[error("réseau refusé : {0}")]
    Egress(String),
    #[error("fournisseur {provider} injoignable : {detail}")]
    ProviderUnreachable { provider: ProviderId, detail: String },
    #[error("sensibilité : {0}")]
    Sensitivity(String),
    #[error("en pause : {0}")]
    Paused(String),
    #[error("budget épuisé : {0}")]
    Budget(String),
    #[error("sortie LLM invalide : {0}")]
    InvalidOutput(String),
    #[error("configuration : {0}")]
    Config(String),
    #[error("annulé")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

/// Erreur IPC typée exposée au frontend (code stable + caractère réessayable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct IpcError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl VkError {
    pub fn code(&self) -> &'static str {
        match self {
            VkError::Jail(_) => "jail",
            VkError::FolderNotAllowed(_) => "folder_not_allowed",
            VkError::Locked(_) => "locked",
            VkError::Conflict(_) => "conflict",
            VkError::Egress(_) => "egress",
            VkError::ProviderUnreachable { .. } => "provider_unreachable",
            VkError::Sensitivity(_) => "sensitivity",
            VkError::Budget(_) => "budget",
            VkError::Paused(_) => "paused",
            VkError::Cancelled => "cancelled",
            VkError::InvalidOutput(_) => "invalid_output",
            VkError::Config(_) => "config",
            VkError::Other(_) => "other",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            VkError::Paused(_) | VkError::Budget(_) | VkError::Conflict(_) | VkError::ProviderUnreachable { .. } | VkError::Other(_)
        )
    }

    pub fn to_ipc(&self) -> IpcError {
        IpcError { code: self.code().into(), message: self.to_string(), retryable: self.retryable() }
    }
}

pub type VkResult<T> = Result<T, VkError>;

const ISO: &str = "%Y-%m-%dT%H:%M:%S%z";

/// Horodatage ISO-8601 local. Les fonctions d'horloge du workspace sont toutes ici.
pub fn now_iso() -> String {
    jiff::ZonedDateTime::now().strftime(ISO).to_string()
}

pub fn today() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string()
}

/// Horodatage ISO-8601 d'il y a `hours` heures (« annuler les N dernières heures »).
pub fn iso_hours_ago(hours: i64) -> String {
    let now = jiff::ZonedDateTime::now();
    now.checked_sub(jiff::SignedDuration::from_hours(hours)).unwrap_or(now).strftime(ISO).to_string()
}

/// (année, mois) courants sur 4 et 2 chiffres, pour le rangement des archives.
pub fn year_month() -> (String, String) {
    let n = jiff::ZonedDateTime::now();
    (n.strftime("%Y").to_string(), n.strftime("%m").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_order_and_next() {
        assert_eq!(Stage::Detect.next(), Some(Stage::Convert));
        assert_eq!(Stage::Garden.next(), None);
        assert!(Stage::Redact < Stage::Distill);
        for s in Stage::ALL {
            assert_eq!(Stage::parse(s.as_str()), Some(s));
        }
    }

    #[test]
    fn secret_only_local() {
        assert!(ProviderKind::Local.allows(Sensitivity::Secret));
        assert!(!ProviderKind::Api.allows(Sensitivity::Secret));
        assert!(!ProviderKind::Agent.allows(Sensitivity::Secret));
        assert!(ProviderKind::Api.allows(Sensitivity::Private));
    }

    #[test]
    fn pause_scope_roundtrip() {
        for s in [PauseScope::Global, PauseScope::Provider("ollama".into()), PauseScope::Source("w1".into())] {
            assert_eq!(PauseScope::from_key(&s.key()), Some(s));
        }
    }

    #[test]
    fn job_state_roundtrip() {
        for s in [
            JobState::Queued,
            JobState::Running,
            JobState::Paused,
            JobState::WaitingBudget,
            JobState::NeedsReview,
            JobState::Applied,
            JobState::Failed,
            JobState::Cancelled,
            JobState::Skipped,
        ] {
            assert_eq!(JobState::parse(s.as_str()), Some(s));
        }
    }

    #[test]
    fn clock_formats() {
        let n = now_iso();
        assert_eq!(n.len(), 24, "{n}");
        assert!(n.starts_with(&today()));
        assert!(iso_hours_ago(2) < n);
        let (y, m) = year_month();
        assert_eq!((y.len(), m.len()), (4, 2));
    }

    #[test]
    fn estimate_is_positive() {
        assert_eq!(estimate_tokens(""), 1);
        assert_eq!(estimate_tokens("abcdefgh"), 2);
    }

    #[test]
    fn write_op_serde_is_tagged() {
        let op = WriteOp::AppendBullet { path: "a.md".into(), section: "S".into(), bullet: "b".into() };
        let v = serde_json::to_value(&op).unwrap();
        assert_eq!(v["op"], "append_bullet");
    }
}
