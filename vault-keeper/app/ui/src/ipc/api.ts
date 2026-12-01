import { shareEventListener } from "./eventChannel";
// Couche IPC typée. Les types de domaine sont GÉNÉRÉS depuis Rust
// (`./generated`, via `just gen-bindings`) : ne pas les éditer à la main.
// Hors Tauri (navigateur, tests), un backend simulé est utilisé.

import type { DropRejection } from "./generated/DropRejection";
import type { DropReport } from "./generated/DropReport";
import type { Event } from "./generated/Event";
import type { FileChangeKind } from "./generated/FileChangeKind";
import type { HistoryDiff } from "./generated/HistoryDiff";
import type { HistoryEntry } from "./generated/HistoryEntry";
import type { HistoryFile } from "./generated/HistoryFile";
import type { Job } from "./generated/Job";
import type { JobState } from "./generated/JobState";
import type { OpPreview } from "./generated/OpPreview";
import type { EgressRecord } from "./generated/EgressRecord";
import type { ProviderStatus } from "./generated/ProviderStatus";
import type { PurgeReport } from "./generated/PurgeReport";
import type { Status } from "./generated/Status";
import type { UndoReport } from "./generated/UndoReport";
import type { Usage } from "./generated/Usage";
import type { VaultBackup } from "./generated/VaultBackup";
import type { WritePlan } from "./generated/WritePlan";
import type { PauseScope } from "./generated/PauseScope";
import type { LlmDetection } from "./generated/LlmDetection";
import type { VaultScan } from "./generated/VaultScan";
import type { VaultScanKind } from "./generated/VaultScanKind";
import type { PresetDiff } from "./generated/PresetDiff";
import type { PresetInfo } from "./generated/PresetInfo";
import type { PresetRuleBrief } from "./generated/PresetRuleBrief";
import type { FoundVault } from "./generated/FoundVault";
import type { RouteExplanation } from "./generated/RouteExplanation";
import type { ThermalMode } from "./generated/ThermalMode";
import type { ThermalStatus } from "./generated/ThermalStatus";
import type { CortexGraphData } from "./generated/CortexGraphData";
import type { CortexVaultInfo } from "./generated/CortexVaultInfo";
import type { CortexNoteNode } from "./generated/CortexNoteNode";
import type { CortexNoteEdge } from "./generated/CortexNoteEdge";
import type { IpcError } from "./generated/IpcError";

export type {
  DropRejection,
  DropReport,
  Event,
  FileChangeKind,
  HistoryDiff,
  HistoryEntry,
  HistoryFile,
  Job,
  JobState,
  OpPreview,
  EgressRecord,
  ProviderStatus,
  PurgeReport,
  Status,
  UndoReport,
  Usage,
  VaultBackup,
  WritePlan,
  PauseScope,
  LlmDetection,
  VaultScan,
  VaultScanKind,
  FoundVault,
  PresetDiff,
  PresetInfo,
  PresetRuleBrief,
  ThermalMode,
  ThermalStatus,
  RouteExplanation,
  CortexGraphData,
  CortexVaultInfo,
  CortexNoteNode,
  CortexNoteEdge,
  IpcError,
};

/** État de récupération au démarrage (profil invalide, file SQLite verrouillée ou corrompue). */
export type StartupRecovery = {
  kind: string;
  message: string;
  profile_path: string;
  can_edit_profile: boolean;
};

/** Rapport qualité (miroir de `vk_garden::LintReport`). */
export interface LintReport {
  notes: number;
  missing_fields: [string, string[]][];
  broken_links: [string, string][];
  orphans: string[];
  outside_allowed: string[];
}

/** Résultat de recherche plein texte (miroir de `vk_queue::SearchHit`).
 *  `snippet` : extrait brut, termes trouvés entre `>>> ` et ` <<<`. */
export interface SearchHit {
  vault: string;
  path: string;
  title: string;
  snippet: string;
  score: number;
}

/** Décision de routage (miroir de `vk_route::RouteDecision`). */
export type RouteDecision =
  | { decision: "route"; vault: string; folder: string; note_type: string | null; rule: string }
  | { decision: "skip"; reason: string }
  | { decision: "inbox"; vault: string; reason: string }
  | { decision: "archive_only"; vault: string }
  | { decision: "needs_llm"; vault: string };

/** Profil (miroir partiel de `vk_config::Profile`, sérialisé en JSON par le cœur). */
export interface FolderCfg {
  color?: string;
  default_type?: string;
  sensitivity?: "public" | "private" | "secret";
  desc?: string;
}
export interface VaultCfg {
  id: string;
  path: string;
  archive_dir: string;
  inbox_dir: string;
  sensitivity: "public" | "private" | "secret";
  policy: "auto" | "review" | "never_llm";
  auto_threshold: number;
  git_snapshot: boolean;
  git_backup?: boolean;
  git_push?: boolean;
  /** Rôle du coffre en une phrase. */
  desc?: string | null;
  /** Jardinage automatique (liens auto) ; false pour un coffre synchronisé à ne pas retoucher. */
  gardened?: boolean;
  folders: Record<string, FolderCfg>;
  /** Surcharge de `llm.policy` pour ce coffre (absent = réglage global). */
  llm_policy?: LlmPolicy;
  /** Surcharge de `llm.routing` (tâche → fournisseur) pour ce coffre. */
  llm_routing?: Record<string, string>;
  /** Types de notes propres au coffre (prioritaires sur les types globaux). */
  note_types?: Record<string, { required: string[] }>;
}
export type LlmPolicy = "local_only" | "local_first" | "cloud_first" | "off";
/** Capture des sessions d'agents (miroir partiel de `vk_config::CaptureCfg`). */
export interface CaptureJson {
  enabled: boolean;
  /** Coffre « mémoire des agents ». */
  vault?: string | null;
  /** Coffre « préférences personnelles ». */
  prefs_vault?: string | null;
  [k: string]: unknown;
}

/** Multi-coffres (`vk_config::vaults`). */
export interface VaultCandidate {
  path: string;
  name: string;
  suggested_id: string;
  folders: string[];
  /** Id du coffre déjà enregistré à ce chemin. */
  already: string | null;
}
export type VaultDetection =
  | { kind: "vault"; vault: VaultCandidate }
  | { kind: "parent"; vaults: VaultCandidate[] }
  | { kind: "none"; reason: string };
export interface VaultRefs {
  is_default: boolean;
  watchers: string[];
  rules: string[];
  agent_memory: boolean;
  preferences: boolean;
}
export interface VaultHealth {
  id: string;
  exists: boolean;
  obsidian: boolean;
  refs: VaultRefs;
}
export interface NewVault {
  id: string;
  path: string;
  folders: string[];
}
export interface WatcherCfg {
  id: string;
  path: string;
  vault: string;
  pipeline: string;
  policy?: "auto" | "review" | "never_llm";
  sensitivity?: "public" | "private" | "secret";
  folder?: string;
  include: string[];
  exclude: string[];
  paused: boolean;
}
export interface ProviderCfg {
  id: string;
  kind: "api" | "local" | "agent";
  flavor?: string;
  base_url?: string;
  model_fast?: string;
  model_smart?: string;
  command?: string;
  adapter?: string;
  budget?: { daily_tokens?: number; monthly_cost?: number; mode: "soft" | "hard" };
  timeout_s: number;
  /** false = ignoré par la sélection et le routage (profil v2 ; défaut true). */
  enabled?: boolean;
  /** Plus petit = essayé d'abord, à type égal (défaut 100). */
  priority?: number;
}
export interface RoutingRule {
  pattern: string;
  on: "name" | "content";
  action: "route" | "skip" | "inbox" | "archive_only";
  vault?: string;
  folder?: string;
  note_type?: string;
  /** Action d'écriture imposée par la règle (`split`, `journal`, `tag_link`, `tasks`…). */
  write_action?: string;
}
/** Route LLM par contenu (miroir de `vk_config::LlmRoute`, lot D2). Champ absent = indifférent. */
export interface LlmRouteJson {
  name: string;
  when: { kind?: string | string[]; lang?: string | string[]; sensitivity?: string | string[]; length?: string | string[]; has_code?: boolean; has_math?: boolean };
  provider: string;
  model?: string;
  action?: string;
  review?: { provider: string; model?: string; mode: "review" | "vote" };
}
export interface ProfileJson {
  version: number;
  /** Coffre qui reçoit ce qui n'a pas de destination (absent = le premier). */
  default_vault?: string | null;
  vaults: VaultCfg[];
  watchers: WatcherCfg[];
  providers: ProviderCfg[];
  capture?: CaptureJson;
  llm: { policy: LlmPolicy; routing: Record<string, string>; local_fallback: boolean; monthly_budget?: number; routes?: LlmRouteJson[] };
  routing: { rules: RoutingRule[] };
  redact: { extra_patterns: string[]; entropy: boolean };
  app: { ascii_background: boolean; updates: boolean; language: string; default_pipeline: string; preview_prompts: boolean; thermal_mode: ThermalMode };
}

export interface QuestionOption {
  id: string;
  label: string;
}
export interface Question {
  id: string;
  question: string;
  kind: "single" | "multi" | "text" | "path" | "number";
  help?: string | null;
  options: QuestionOption[];
  next: Record<string, string>;
  default?: string | null;
  only_if?: string | null;
}
export type Answer = string[] | string;

/** Preview, plan, prompt and revision read from a single plan snapshot. */
export type ReviewSnapshot = [OpPreview[], WritePlan, string | null, string];

export interface Backend {
  status(): Promise<Status>;
  listJobs(state?: JobState, limit?: number): Promise<Job[]>;
  listJobsByStates(states: JobState[], limit?: number, offset?: number): Promise<Job[]>;
  submitPaths(paths: string[], vault?: string): Promise<DropReport>;
  submitText(title: string, text: string, vault?: string): Promise<Job>;
  preview(job: string): Promise<OpPreview[]>;
  planOf(job: string): Promise<WritePlan | null>;
  promptOf(job: string): Promise<string | null>;
  reviewSnapshot(job: string): Promise<ReviewSnapshot>;
  approve(job: string, plan?: WritePlan, expectedRevision?: string): Promise<Job>;
  reject(job: string): Promise<void>;
  sendToInbox(job: string, expectedRevision?: string): Promise<Job>;
  retry(job: string): Promise<void>;
  /** Relance tous les jobs échoués (et ignorés faute d'outil local) ; renvoie leur nombre. */
  retryFailed(): Promise<number>;
  /** Acquitte (`acked=true`) ou rétablit des échecs ; renvoie le nombre de jobs touchés (seuls les `failed`). */
  ackJobs(ids: string[], acked: boolean): Promise<number>;
  /** Échecs non acquittés, récents d'abord (défaut/max 2000). */
  listOpenFailures(limit?: number): Promise<Job[]>;
  /** Avance l'horizon « lu » des notifications (défaut : maintenant). */
  markNotificationsSeen(at?: string): Promise<void>;
  cancel(job: string): Promise<void>;
  purge(job: string): Promise<PurgeReport>;
  history(limit?: number): Promise<HistoryEntry[]>;
  historyDiff(job: string, path: string, vault?: string): Promise<HistoryDiff>;
  /** Ouvre la note dans Obsidian (le shell Rust valide le chemin et le schéma). */
  openInObsidian(job: string, path: string, vault?: string): Promise<void>;
  setPriority(job: string, priority: number): Promise<void>;
  undoJob(job: string): Promise<UndoReport>;
  undoHours(hours: number): Promise<UndoReport>;
  setPause(scope: PauseScope, paused: boolean): Promise<void>;
  toggleProvider(id: string, enabled: boolean): Promise<void>;
  confirmSecretBinding(provider: string): Promise<void>;
  removeProvider(id: string, deleteSecret: boolean): Promise<void>;
  recoveryStatus(): Promise<StartupRecovery | null>;
  readRawProfile(): Promise<string>;
  repairProfile(toml: string): Promise<void>;
  explainRoute(fileName: string, text: string, vault?: string): Promise<RouteExplanation>;
  detectLlms(): Promise<LlmDetection>;
  /** Analyse en lecture seule du dossier choisi pour le coffre (onboarding). */
  scanVaultPath(path: string): Promise<VaultScan>;
  /** Régulation thermique : état courant (régime, bridage, dernière mesure). */
  thermalStatus(): Promise<ThermalStatus>;
  /** Change le profil thermique (persisté dans le profil) et renvoie le nouvel état. */
  setThermalMode(mode: ThermalMode): Promise<ThermalStatus>;
  getProfile(): Promise<string>;
  saveProfile(toml: string): Promise<void>;
  profileJson(): Promise<ProfileJson>;
  saveProfileJson(p: ProfileJson): Promise<void>;
  /** Un dossier est-il un coffre, ou en contient-il plusieurs ? (lecture seule) */
  detectVaults(path: string): Promise<VaultDetection>;
  /** État disque (dossier, `.obsidian/`) et sources rattachées de chaque coffre. */
  vaultsHealth(): Promise<VaultHealth[]>;
  /** Ajoute des coffres existants au profil (aucun fichier touché) ; renvoie le profil à jour. */
  addVaults(vaults: NewVault[]): Promise<ProfileJson>;
  /** Renomme un coffre partout (sources, règles, capture, historique). */
  renameVault(old: string, next: string): Promise<ProfileJson>;
  /** Retire un coffre du profil ; refusé tant qu'une source y mène. */
  removeVault(id: string): Promise<ProfileJson>;
  /** Écriture seule : aucune commande ne permet de relire une clé. */
  setSecret(provider: string, key: string): Promise<void>;
  deleteSecret(provider: string): Promise<void>;
  testProvider(id: string): Promise<Usage>;
  recentUsage(limit: number): Promise<Usage[]>;
  audit(limit: number): Promise<EgressRecord[]>;
  lint(vault: string): Promise<LintReport>;
  garden(vault: string): Promise<number>;
  routeTest(name: string, content: string): Promise<RouteDecision>;
  /** Recherche plein texte dans les coffres (index construit à la demande). */
  searchNotes(query: string, vault?: string, limit?: number): Promise<SearchHit[]>;
  /** Ouvre une note trouvée par la recherche (le moteur vérifie qu'elle existe dans le coffre). */
  openNote(vault: string, path: string): Promise<void>;
  /** Lit le contenu Markdown brut d'une note du coffre (lecture seule). */
  readNote(vault: string, path: string): Promise<string>;
  /** Capture Web opt-in (HTTPS uniquement, nécessite app.allow_url_fetch = true). */
  clipUrl(url: string, vault?: string): Promise<Job>;
  /** Sauvegarde Git locale des coffres. */
  backupVaults(vault?: string): Promise<VaultBackup[]>;
  /** Réindexe un coffre (ou tous) ; renvoie le nombre de notes mises à jour. */
  reindexNotes(vault?: string): Promise<number>;
  /** Graphe réel des coffres pour le Cortex (Option A). */
  cortexGraph(maxNodes?: number): Promise<CortexGraphData>;
  questionnaire(): Promise<Question[]>;
  finishOnboarding(answers: Record<string, Answer>): Promise<string | null>;
  /** Règles préfaites par usage (étudiant, dev, journal…) et leur état dans le profil courant. */
  listPresets(): Promise<PresetInfo[]>;
  /** Ce que l'ajout d'un preset changerait (aucune écriture). */
  previewPreset(id: string): Promise<PresetDiff>;
  /** Ajoute un preset au profil : idempotent, n'écrase rien. */
  applyPreset(id: string): Promise<PresetDiff>;
  onEvent(cb: (e: Event) => void): Promise<() => void>;
}

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

function tauriBackend(invoke: Invoke, listen: (cb: (e: Event) => void) => Promise<() => void>): Backend {
  return {
    status: () => invoke("status"),
    listJobs: (state, limit = 200) => invoke("list_jobs", { state: state ?? null, limit }),
    listJobsByStates: (states, limit = 200, offset = 0) => invoke("list_jobs_by_states", { states, limit, offset }),
    submitPaths: (paths, vault) => invoke("submit_paths", { paths, vault: vault ?? null }),
    submitText: (title, text, vault) => invoke("submit_text", { title, text, vault: vault ?? null }),
    preview: (job) => invoke("preview", { job }),
    planOf: (job) => invoke("plan_of", { job }),
    promptOf: (job) => invoke("prompt_of", { job }),
    reviewSnapshot: (job) => invoke("review_snapshot", { job }),
    approve: (job, plan, expectedRevision) => invoke("approve", { job, plan: plan ?? null, expectedRevision: expectedRevision ?? null }),
    reject: (job) => invoke("reject", { job }),
    sendToInbox: (job, expectedRevision) => invoke("send_to_inbox", { job, expectedRevision: expectedRevision ?? null }),
    retry: (job) => invoke("retry", { job }),
    retryFailed: () => invoke("retry_failed"),
    ackJobs: (ids, acked) => invoke("ack_jobs", { ids, acked }),
    listOpenFailures: (limit = 2000) => invoke("list_open_failures", { limit }),
    markNotificationsSeen: (at) => invoke("mark_notifications_seen", { at: at ?? null }),
    cancel: (job) => invoke("cancel", { job }),
    purge: (job) => invoke("purge", { job }),
    history: (limit) => invoke("history", { limit: limit ?? 50 }),
    historyDiff: (job, path, vault) => invoke("history_diff", { job, path, vault: vault ?? null }),
    openInObsidian: (job, path, vault) => invoke("open_in_obsidian", { job, path, vault: vault ?? null }),
    setPriority: (job, priority) => invoke("set_priority", { job, priority }),
    undoJob: (job) => invoke("undo_job", { job }),
    undoHours: (hours) => invoke("undo_hours", { hours }),
    setPause: (scope, paused) => invoke("set_pause", { scope, paused }),
    toggleProvider: (id, enabled) => invoke("toggle_provider", { id, enabled }),
    confirmSecretBinding: (provider) => invoke("confirm_secret_binding", { provider }),
    removeProvider: (id, deleteSecret) => invoke("remove_provider", { id, deleteSecret }),
    recoveryStatus: () => invoke("recovery_status"),
    readRawProfile: () => invoke("read_raw_profile"),
    repairProfile: (toml) => invoke("repair_profile", { toml }),
    explainRoute: (fileName, text, vault) => invoke("explain_route", { fileName, text, vault: vault ?? null }),
    detectLlms: () => invoke("detect_llms"),
    scanVaultPath: (path) => invoke("scan_vault_path", { path }),
    thermalStatus: () => invoke("thermal_status"),
    setThermalMode: (mode) => invoke("set_thermal_mode", { mode }),
    getProfile: () => invoke("get_profile"),
    saveProfile: (toml) => invoke("save_profile", { toml }),
    profileJson: () => invoke("profile_json"),
    saveProfileJson: (profile) => invoke("save_profile_json", { profile }),
    detectVaults: (path) => invoke("detect_vaults", { path }),
    vaultsHealth: () => invoke("vaults_health"),
    addVaults: (vaults) => invoke("add_vaults", { vaults }),
    renameVault: (old, next) => invoke("rename_vault", { old, new: next }),
    removeVault: (id) => invoke("remove_vault", { id }),
    setSecret: (provider, key) => invoke("set_secret", { provider, key }),
    deleteSecret: (provider) => invoke("delete_secret", { provider }),
    testProvider: (id) => invoke("test_provider", { id }),
    recentUsage: (limit) => invoke("recent_usage", { limit }),
    audit: (limit) => invoke("audit", { limit }),
    lint: (vault) => invoke("lint", { vault }),
    garden: (vault) => invoke("garden", { vault }),
    routeTest: (name, content) => invoke("route_test", { name, content }),
    searchNotes: (query, vault, limit) => invoke("search_notes", { query, vault: vault ?? null, limit: limit ?? 30 }),
    openNote: (vault, path) => invoke("open_note", { vault, path }),
    readNote: (vault, path) => invoke("read_note", { vault, path }),
    clipUrl: (url, vault) => invoke("clip_url", { url, vault: vault ?? null }),
    backupVaults: (vault) => invoke("backup_vaults", { vault: vault ?? null }),
    reindexNotes: (vault) => invoke("reindex_notes", { vault: vault ?? null }),
    cortexGraph: (maxNodes) => invoke("cortex_graph", { maxNodes: maxNodes ?? 260 }),
    questionnaire: () => invoke("questionnaire"),
    finishOnboarding: (answers) => invoke("finish_onboarding", { answers }),
    listPresets: () => invoke("list_presets"),
    previewPreset: (id) => invoke("preview_preset", { id }),
    applyPreset: (id) => invoke("apply_preset", { id }),
    onEvent: listen,
  };
}

let backend: Promise<Backend> | null = null;

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function createBackend(): Promise<Backend> {
  if (isTauri()) {
    const core = await import("@tauri-apps/api/core");
    const ev = await import("@tauri-apps/api/event");
    const onEvent = shareEventListener<Event>((receive) =>
      ev.listen<Event>("vk-event", (message) => receive(message.payload)),
    );
    return tauriBackend(core.invoke as Invoke, onEvent);
  }
  if (import.meta.env.DEV && import.meta.env.VITE_VK_MOCK === "1") {
    return (await import("./demo")).demoBackend();
  }
  if (import.meta.env.DEV) return (await import("./mock")).mockBackend();
  throw new Error("Ouvre Vault Keeper depuis l’application de bureau.");
}

export function api(): Promise<Backend> {
  if (backend) return backend;
  const pending = createBackend().catch((error) => {
    if (backend === pending) backend = null;
    throw error;
  });
  backend = pending;
  return pending;
}

/** Pour les tests. */
export function setBackend(b: Backend | null) {
  backend = b ? Promise.resolve(b) : null;
}

/** Affichage compact des nombres de tokens (12 345 → « 12,3 k »). */
export function fmtTokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0).replace(".", ",")} k`;
  return `${(n / 1_000_000).toFixed(1).replace(".", ",")} M`;
}

export function fmtCost(usd: number): string {
  return usd === 0 ? "0 $" : usd < 0.01 ? "< 0,01 $" : `${usd.toFixed(2).replace(".", ",")} $`;
}

export const STATE_LABEL: Record<JobState, string> = {
  queued: "en file",
  running: "en cours",
  paused: "en pause",
  waiting_budget: "budget",
  needs_review: "à revoir",
  applied: "appliqué",
  failed: "échec",
  cancelled: "annulé",
  skipped: "ignoré",
};
