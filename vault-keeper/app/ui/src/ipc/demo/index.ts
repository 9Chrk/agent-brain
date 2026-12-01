// Backend de démo riche : implémente TOUTE l'interface `Backend` sur un état en mémoire.
// Activé par `VITE_VK_MOCK=1` hors Tauri (voir `api.ts`) ; scénarios documentés dans `scenarios.ts`.
// Les mutations (approuver, rejeter, réessayer, pause, purge, coffres…) modifient l'état et émettent
// les événements correspondants ; un petit moteur simulé fait avancer les tâches en cours.
import type { Backend, LintReport, ProfileJson, Question, RouteDecision, SearchHit, VaultCandidate, VaultDetection } from "../api";
import { refsOf } from "../../features/vaults/model";
import { MOCK_QUESTIONNAIRE } from "../mock-questionnaire";
import { MOCK_PRESETS, applyMockPreset, presetDiff, presetInfo, presetOf } from "../mockPresets";
import type { Event } from "../generated/Event";
import type { HistoryDiff } from "../generated/HistoryDiff";
import type { Job } from "../generated/Job";
import type { JobState } from "../generated/JobState";
import type { PauseScope } from "../generated/PauseScope";
import type { ProviderStatus } from "../generated/ProviderStatus";
import type { Regime } from "../generated/Regime";
import type { Stage } from "../generated/Stage";
import type { Status } from "../generated/Status";
import type { ThermalLevel } from "../generated/ThermalLevel";
import type { ThermalMode } from "../generated/ThermalMode";
import type { ThermalStatus } from "../generated/ThermalStatus";
import type { Throttle } from "../generated/Throttle";
import type { Usage } from "../generated/Usage";
import type { WritePlan } from "../generated/WritePlan";
import { COURSES, PROMPT_TEXT, failureFor } from "./text";
import { PIPE_STAGES, applyOp, buildWorld, existingContent, historyEntryFor, opKind, opPath, planFor, renderNote, type DemoNote, type World } from "./data";
import { fakeSha, hashStr, hex, mulberry32 } from "./rng";
import { SCENARIOS, scenarioFromSearch } from "./scenarios";
import { toToml } from "./toml";

export { SCENARIOS, scenarioFromSearch } from "./scenarios";
export type { ScenarioId } from "./scenarios";

const MIN = 60_000;
const nowIso = () => new Date().toISOString();
const delay = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const clone = <T>(x: T): T => structuredClone(x);

/** Étapes franchies par une tâche en cours (la revue est une sortie, pas une étape). */
const STEPS: Stage[] = PIPE_STAGES.filter((s) => s !== "review");

/* ------------------------------ recherche plein texte ------------------------------ */

const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
const words = (s: string) => s.split(/[^\p{L}\p{N}_-]+/u);
const terms = (q: string) => q.split(/\s+/).map((w) => fold(w.replace(/[^\p{L}\p{N}_-]/gu, ""))).filter((w) => w.length >= 2);

interface Folded {
  title: string[];
  tags: string[];
  body: string[];
}
const foldedCache = new WeakMap<DemoNote, Folded>();
function foldedOf(n: DemoNote): Folded {
  let f = foldedCache.get(n);
  if (!f) foldedCache.set(n, (f = { title: words(fold(n.title)), tags: n.tags.map(fold), body: words(fold(n.body)) }));
  return f;
}

/** Extrait d'environ 25 mots autour du premier terme ; termes balisés `>>> terme <<<`. */
function snippetOf(body: string, ts: string[]): string {
  const ws = body.replace(/^#+ .*$/gm, " ").split(/\s+/).filter(Boolean);
  const isHit = (w: string) => ts.some((t) => fold(w.replace(/^[^\p{L}\p{N}]+/u, "")).startsWith(t));
  const first = Math.max(0, ws.findIndex(isHit));
  const start = Math.max(0, first - 8);
  const slice = ws.slice(start, start + 25).map((w) => {
    if (!isHit(w)) return w;
    const m = /^([^\p{L}\p{N}]*)(.*?)([^\p{L}\p{N}]*)$/u.exec(w);
    return m ? `${m[1]}>>> ${m[2]} <<<${m[3]}` : w;
  });
  return (start > 0 ? "..." : "") + slice.join(" ") + (start + 25 < ws.length ? "..." : "");
}

function searchWorld(w: World, query: string, vault: string | undefined, limit: number): SearchHit[] {
  const ts = terms(query);
  if (!ts.length) return [];
  const hits: SearchHit[] = [];
  for (const n of w.notes) {
    if (vault && n.vault !== vault) continue;
    const f = foldedOf(n);
    let score = 0;
    const all = ts.every((t) => {
      const inTitle = f.title.some((x) => x.startsWith(t));
      const inTags = f.tags.some((x) => x.startsWith(t));
      const inBody = f.body.reduce((c, x) => c + (x.startsWith(t) ? 1 : 0), 0);
      score += (inTitle ? 6 : 0) + (inTags ? 3 : 0) + inBody;
      return inTitle || inTags || inBody > 0;
    });
    if (all) hits.push({ vault: n.vault, path: n.path, title: n.title, snippet: snippetOf(n.body, ts), score: Math.round(score * 1.7 * 100) / 100 });
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, limit);
}

function lintWorld(w: World, vault: string): LintReport {
  const v = w.profile.vaults.find((x) => x.id === vault);
  if (!v) throw `coffre introuvable : « ${vault} »`;
  const notes = w.notes.filter((n) => n.vault === vault);
  const titles = new Set(notes.map((n) => n.title));
  const inbound = new Set<string>();
  notes.forEach((n) => n.links.forEach((l) => inbound.add(l)));
  const folders = Object.keys(v.folders);
  return {
    notes: notes.length,
    missing_fields: notes.filter((n) => n.missing.length).map((n) => [n.path, n.missing] as [string, string[]]),
    broken_links: notes.flatMap((n) => n.links.filter((l) => !titles.has(l)).map((l) => [n.path, l] as [string, string])),
    orphans: notes.filter((n) => !n.links.length && !inbound.has(n.title)).map((n) => n.path),
    outside_allowed: notes.filter((n) => !folders.some((f) => n.path.startsWith(`${f}/`))).map((n) => n.path),
  };
}

/* ------------------------------ thermique ------------------------------ */

const THROTTLE: Record<Regime, Throttle> = {
  full: { max_concurrent_jobs: 2, local_llm_paused: false, local: { num_thread: null, num_ctx: null }, cooldown_ms: 0 },
  reduced: { max_concurrent_jobs: 1, local_llm_paused: false, local: { num_thread: 4, num_ctx: 4096 }, cooldown_ms: 1500 },
  minimal: { max_concurrent_jobs: 1, local_llm_paused: true, local: { num_thread: 2, num_ctx: 2048 }, cooldown_ms: 5000 },
  paused: { max_concurrent_jobs: 0, local_llm_paused: true, local: { num_thread: 1, num_ctx: 1024 }, cooldown_ms: 10000 },
};
const REGIME_BY_LEVEL: Record<ThermalLevel, Regime> = { nominal: "full", fair: "reduced", serious: "minimal", critical: "paused", unknown: "full" };

function thermalOf(w: World, mode: ThermalMode): ThermalStatus {
  const t = Date.now() / 1000;
  const id = w.spec.id;
  const level: ThermalLevel = w.spec.errors ? "critical" : id === "many" ? "fair" : "nominal";
  const cpu = Math.round(w.spec.errors ? 93 + 4 * Math.sin(t / 5) : id === "many" ? 70 + 12 * Math.sin(t / 8) : w.spec.empty ? 3 + 2 * Math.sin(t / 6) : 24 + 16 * Math.sin(t / 9));
  let regime: Regime;
  if (mode === "performance") regime = level === "critical" ? "reduced" : "full";
  else if (mode === "balanced") regime = level === "critical" ? "minimal" : level === "fair" ? "full" : "full";
  else if (mode === "quiet") regime = level === "critical" ? "paused" : "reduced";
  else regime = REGIME_BY_LEVEL[level];
  const reasons: Record<Regime, string> = {
    full: "conditions normales : pleine vitesse",
    reduced: "charge élevée ou profil silencieux : une tâche à la fois, pauses entre les tâches",
    minimal: "machine sous contrainte : LLM local en pause, une seule tâche à la fois",
    paused: "température critique (rapportée par macOS) : le travail est suspendu le temps du refroidissement",
  };
  return {
    mode,
    regime,
    throttle: THROTTLE[regime],
    sample: { thermal: level, cpu_load: Math.max(0, Math.min(100, cpu)), power: w.spec.errors ? "battery" : "ac", battery_percent: w.spec.errors ? 9 : null, logical_cores: 10 },
    cpu_load_smoothed: Math.max(0, Math.min(100, cpu - 2)),
    reason: reasons[regime],
    fan_speed_readable: false,
  };
}

/* ------------------------------ erreurs (scénario `errors`) ------------------------------ */

/** Méthodes qui échouent en scénario `errors` : renvoie le message de rejet, ou null pour laisser passer. */
const FAILING: Record<string, (a: unknown[], w: World) => string | Error | null> = {
  approve: (a) => (hashStr(String(a[0])) % 3 === 0 ? "refus d'appliquer : le fichier a changé depuis la planification (empreinte différente) ; replanifier le job" : "écriture impossible : le coffre « travail » est introuvable (~/Obsidian/TravailVault) — volume non monté ?"),
  sendToInbox: () => "écriture impossible : le coffre « travail » est introuvable (~/Obsidian/TravailVault)",
  retry: () => "file verrouillée : database is locked (SQLite, code 5) ; réessayer dans quelques secondes",
  purge: () => "purge interrompue : 3 fichiers modifiés depuis (conservés), archive partagée avec une autre tâche",
  historyDiff: () => "journal d'annulation illisible : unexpected end of JSON input à la position 4096",
  openInObsidian: () => "Obsidian est introuvable : le schéma obsidian:// n'est géré par aucune application",
  openNote: () => "Obsidian est introuvable : le schéma obsidian:// n'est géré par aucune application",
  undoJob: () => "annulation partielle : 2 fichiers ont été modifiés depuis l'écriture et sont conservés",
  undoHours: () => new Error("annulation impossible : journal d'écriture verrouillé par une autre instance"),
  testProvider: (a) => {
    const id = String(a[0]);
    return id === "anthropic"
      ? "HTTP 401 Unauthorized : invalid x-api-key (request_id: req_011CTb4mZf8e2Xh1vQp7LsKd) — vérifier la clé dans le trousseau"
      : id === "claude-code"
        ? "commande introuvable : « claude » n'est pas dans le PATH de l'application (essayé : /usr/local/bin, /opt/homebrew/bin)"
        : `connexion refusée (${id === "ollama" ? "http://127.0.0.1:11434" : "hôte injoignable"}) : Connection refused (os error 61) après 3 tentatives`;
  },
  lint: (a) => (a[0] === "travail" ? "coffre introuvable : « travail » (~/Obsidian/TravailVault)" : null),
  garden: (a) => (a[0] === "travail" ? "coffre introuvable : « travail » (~/Obsidian/TravailVault)" : "jardinage interrompu : écriture refusée (os error 13 : Permission denied) sur 01-Journal/"),
  searchNotes: () => new Error("index de recherche corrompu : database disk image is malformed (SQLite, code 11) ; lancer une réindexation"),
  reindexNotes: () => "réindexation impossible : le coffre « travail » est introuvable (~/Obsidian/TravailVault)",
  saveProfileJson: () => "profil invalide : providers[3] « openai » : clé API absente ; watchers[1] « scans » : chemin illisible (~/Documents/Scans)",
  saveProfile: () => "TOML invalide à la ligne 12, colonne 5 : clé dupliquée `id`",
  submitPaths: () => "dépôt refusé : la file est verrouillée (database is locked) ; réessayer",
  submitText: () => "dépôt refusé : la file est verrouillée (database is locked) ; réessayer",
  setPause: () => "impossible d'enregistrer la pause : disque en lecture seule (os error 30)",
  toggleProvider: () => "impossible d'enregistrer le profil : disque en lecture seule (os error 30)",
  setSecret: () => "trousseau macOS inaccessible : User interaction is not allowed. (-25308)",
  deleteSecret: () => "trousseau macOS inaccessible : User interaction is not allowed. (-25308)",
  addVaults: () => "dossier introuvable ou illisible : permission refusée (os error 13)",
  removeVault: () => "impossible d'enregistrer le profil : disque en lecture seule (os error 30)",
  detectVaults: (a) => `lecture impossible de « ${String(a[0])} » : Operation not permitted (os error 1)`,
};

/* ------------------------------ le backend ------------------------------ */

export function demoBackend(search: string = typeof location !== "undefined" ? location.search : ""): Backend {
  const choice = scenarioFromSearch(search);
  const spec = SCENARIOS[choice.id];
  const w = buildWorld(spec, choice);
  const rt = mulberry32(4242); // aléa du « moteur » simulé (déterministe)
  const lat = mulberry32(31);
  const listeners: ((e: Event) => void)[] = [];
  const pauses: PauseScope[] = spec.burst ? [{ scope: "global" }, { scope: "provider", id: "openai" }] : spec.errors ? [{ scope: "provider", id: "openrouter" }] : spec.empty ? [] : [{ scope: "provider", id: "openai" }];
  let thermalMode: ThermalMode = w.profile.app.thermal_mode;

  const emit = (e: Event) => {
    for (const l of listeners.slice()) {
      try {
        l(e);
      } catch {
        /* un écouteur défaillant ne bloque pas les autres */
      }
    }
  };
  const touch = (j: Job) => {
    j.updated_at = nowIso();
    emit({ type: "job_updated", job: { ...j } });
  };
  const byId = (id: string): Job => {
    const j = w.jobs.find((x) => x.id === id);
    if (!j) throw `tâche introuvable : ${id}`;
    return j;
  };
  const isGlobalPaused = () => pauses.some((p) => p.scope === "global");
  const vaultMissing = (id: string | null | undefined) => spec.errors && id === "travail";

  let notifSeenAt: string | null = null;
  /* ---- statut ---- */
  const status = (): Status => {
    const counts: Status["counts"] = {};
    let pendingJobs = 0;
    let pendingTokens = 0;
    let failedOpen = 0;
    let failedUnseen = 0;
    for (const j of w.jobs) {
      counts[j.state] = (counts[j.state] ?? 0) + 1;
      if (j.state === "queued" || j.state === "running" || j.state === "paused" || j.state === "waiting_budget") {
        pendingJobs++;
        pendingTokens += j.est_tokens;
      }
      if (j.state === "failed" && !j.acked_at) {
        failedOpen++;
        if (!notifSeenAt || j.updated_at > notifSeenAt) failedUnseen++;
      }
    }
    const day = new Date();
    day.setHours(0, 0, 0, 0);
    const month = nowIso().slice(0, 7);
    const providers: ProviderStatus[] = w.profile.providers.map((p) => {
      let tt = 0, ct = 0, tm = 0, cm = 0, calls = 0;
      for (const u of w.usage) {
        if (u.provider !== p.id) continue;
        const tokens = u.input_tokens + u.output_tokens;
        if (u.at.startsWith(month)) {
          tm += tokens;
          cm += u.cost_estimate;
        }
        if (Date.parse(u.at) >= day.getTime()) {
          tt += tokens;
          ct += u.cost_estimate;
          calls++;
        }
      }
      return {
        id: p.id,
        kind: p.kind,
        model: p.model_smart ?? p.model_fast ?? p.adapter ?? "—",
        paused: pauses.some((s) => s.scope === "provider" && s.id === p.id),
        enabled: p.enabled !== false,
        priority: p.priority ?? 100,
        has_key: p.kind === "api" ? w.secrets.has(p.id) : true,
        key_error: null,
        key_needs_confirm: false,
        tokens_today: tt,
        cost_today: ct,
        tokens_month: tm,
        cost_month: cm,
        calls_today: calls,
      };
    });
    return {
      counts,
      pending_jobs: pendingJobs,
      pending_tokens: pendingTokens,
      failed_open: failedOpen,
      failed_unseen: failedUnseen,
      notif_seen_at: notifSeenAt,
      worker_error: null,
      watcher_errors: {},
      audit_errors: 0,
      tool_missing: 0,
      paused: pauses.slice(),
      providers,
      vaults: w.profile.vaults.map((v) => [v.id, v.path, !vaultMissing(v.id)] as [string, string, boolean]),
      allowed_hosts: w.profile.providers.filter((p) => p.kind !== "agent").map((p) => [p.id, p.base_url ?? (p.flavor === "openai" ? "api.openai.com:443" : "api.anthropic.com:443")] as [string, string]),
      profile_errors: spec.errors
        ? [
            "providers[3] « openai » : clé API absente (aucune entrée dans le trousseau pour vault-keeper/openai)",
            "vaults[2] « travail » : dossier introuvable : ~/Obsidian/TravailVault (volume non monté ?)",
            "watchers[1] « scans » : chemin illisible : ~/Documents/Scans (Operation not permitted)",
          ]
        : spec.long
          ? [`routing.rules[0] : motif invalide « ${"(".repeat(3)}${"a|".repeat(120)} » : unclosed group`]
          : [],
    };
  };

  /* ---- moteur simulé ---- */
  const record = (provider: string, model: string, j: Job | null, input: number, output: number, cost: number) => {
    const usage: Usage = { provider, model, input_tokens: input, output_tokens: output, cached_tokens: 0, cost_estimate: cost, measured: provider !== "claude-code", job_id: j?.id ?? null, at: nowIso(), latency_ms: 800 + Math.floor(rt() * 6000) };
    w.usage.unshift(usage);
    if (w.usage.length > 4000) w.usage.length = 4000;
    emit({ type: "usage_recorded", usage });
    if (provider === "anthropic" || provider === "openai") {
      const host = provider === "openai" ? "api.openai.com" : "api.anthropic.com";
      const rec = { at: usage.at, provider, host, bytes_out: input * 4, bytes_in: output * 4, tokens: input + output, payload_sha256: fakeSha(`${usage.at}${input}`), allowed: true, reason: "ok" };
      w.egress.unshift(rec);
      emit({ type: "egress", record: rec });
    }
    if (j) emit({ type: "cost_estimated", job_id: j.id, provider, model, input_tokens: input, output_tokens: output, cost_usd: cost });
  };

  const addHistory = (j: Job) => {
    const plan = planFor(w, j);
    w.history.unshift(historyEntryFor(w, j, plan, rt));
  };

  /** Fait avancer d'une étape ; renvoie false quand la tâche est sortie du pipeline. */
  const advance = (j: Job, failRate: number, reviewRate: number): boolean => {
    const i = STEPS.indexOf(j.stage);
    const next = STEPS[Math.min(STEPS.length - 1, i + 1)];
    if (j.stage === "distill") record(rt() < 0.5 ? "ollama" : "anthropic", rt() < 0.5 ? "qwen3:4b" : "claude-sonnet-4-5", j, 2000 + Math.floor(rt() * 9000), 200 + Math.floor(rt() * 1500), rt() * 0.05);
    if (next === "apply" && rt() < failRate) {
      const m = w.meta.get(j.id);
      const f = failureFor(rt, j.source.name, m?.path ?? j.source.path ?? j.source.name, j.vault ?? "etude");
      j.state = "failed";
      j.stage = f.stage as Stage;
      j.attempts += 1;
      j.last_error = f.error;
      touch(j);
      emit({ type: "log", level: "error", message: `Échec : ${j.source.name}` });
      return false;
    }
    if (next === "apply" && rt() < reviewRate) {
      j.state = "needs_review";
      j.stage = "review";
      touch(j);
      return false;
    }
    if (i >= STEPS.length - 1) {
      j.state = "applied";
      j.stage = "garden";
      j.last_error = null;
      addHistory(j);
      touch(j);
      return false;
    }
    j.state = "running";
    j.stage = next;
    touch(j);
    return true;
  };

  const LOGS = [
    ["info", "Ollama : modèle qwen3:4b chargé en 2,1 s"],
    ["info", "Index de recherche mis à jour (12 notes)"],
    ["warn", "Dossier suivi « downloads » en pause : 3 fichiers ignorés"],
    ["info", "Jardinage du coffre « etude » : 4 liens ajoutés"],
    ["warn", "anthropic : 80 % du budget mensuel consommé"],
  ] as const;
  const ERR_LOGS = [
    ["error", "anthropic : HTTP 529 overloaded_error ; nouvelle tentative dans 8 s"],
    ["error", "ollama : connexion refusée (http://127.0.0.1:11434)"],
    ["warn", "Coffre « travail » introuvable : écritures suspendues"],
    ["error", "Réseau refusé : api.mistral.ai (fournisseur inconnu du profil)"],
  ] as const;
  let tickN = 0;
  let cursor = 0;
  /** Scénario `avalanche` : un échec « convert » récent toutes les ~2 s, même en pause (la conversion continue). */
  const burstTick = () => {
    tickN++;
    // Maintient les tâches en cours (silencieusement pour l'ordre de `listJobs` : les échecs restent les plus récents).
    const target = Math.max(1, Math.round(spec.jobs.running * 0.9));
    let need = target - w.jobs.filter((j) => j.state === "running").length;
    if (need > 0) {
      for (const j of w.jobs.filter((x) => x.state === "queued").sort((a, b) => b.priority - a.priority || (a.created_at < b.created_at ? -1 : 1))) {
        if (need-- <= 0) break;
        j.state = "running";
        j.updated_at = new Date(Date.now() - 20_000).toISOString();
        emit({ type: "job_updated", job: { ...j } });
      }
    }
    const j = w.jobs.filter((x) => x.state === "running")[cursor++ % Math.max(1, w.jobs.filter((x) => x.state === "running").length)];
    if (j) {
      const n = 1 + (tickN % 15);
      const name = tickN % 5 === 0 ? "TP8.pdf" : `Cours${n}.pdf`;
      const path = `/Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/${name}`;
      const f = failureFor(() => (name === "TP8.pdf" || n === 10 ? 0.2 : 0), name, path, "etude");
      j.source = { ...j.source, name, path };
      j.state = "failed";
      j.stage = f.stage as Stage;
      j.attempts += 1;
      j.last_error = f.error;
      touch(j);
      emit({ type: "log", level: "error", message: `Échec : ${name}` });
    }
    if (tickN % 4 === 0) emit({ type: "system_changed", status: thermalOf(w, thermalMode) });
  };
  const tick = () => {
    if (spec.burst) return burstTick();
    if (isGlobalPaused() || thermalOf(w, thermalMode).regime === "paused") return;
    tickN++;
    const running = w.jobs.filter((j) => j.state === "running");
    const n = Math.min(3, running.length);
    for (let k = 0; k < n; k++) advance(running[cursor++ % running.length], spec.errors ? 0.45 : 0.04, 0.2);
    // Maintient le nombre de tâches en cours en promouvant les plus anciennes de la file.
    const target = Math.max(1, Math.round(spec.jobs.running * 0.9));
    let need = target - w.jobs.filter((j) => j.state === "running").length;
    if (need > 0) {
      const queued = w.jobs.filter((j) => j.state === "queued").sort((a, b) => b.priority - a.priority || (a.created_at < b.created_at ? -1 : 1));
      for (const j of queued) {
        if (need-- <= 0) break;
        j.state = "running";
        touch(j);
      }
    }
    if (tickN % 3 === 0) {
      const [level, message] = (spec.errors ? ERR_LOGS : LOGS)[tickN % (spec.errors ? ERR_LOGS.length : LOGS.length)];
      emit({ type: "log", level, message });
    }
    if (tickN % 4 === 0) emit({ type: "system_changed", status: thermalOf(w, thermalMode) });
  };
  let timer: ReturnType<typeof setInterval> | null = null;

  /** Tâche déposée à la main : franchit les étapes jusqu'à la revue ou l'application. */
  const simulate = (j: Job) => {
    const toReview = hashStr(j.source.name) % 4 === 0;
    const step = () => {
      if (j.state === "cancelled") return;
      if (isGlobalPaused()) return void setTimeout(step, 1500);
      if (advance(j, spec.errors ? 0.6 : 0, toReview ? 1 : 0)) setTimeout(step, 700 + Math.floor(rt() * 500));
    };
    setTimeout(step, 600);
  };

  const newJob = (name: string, path: string | null, kind: Job["kind"], vault: string | undefined): Job => {
    const id = hex(rt, 16);
    const v = vault ?? w.profile.default_vault ?? w.profile.vaults[0]?.id ?? null;
    const t = nowIso();
    const j: Job = {
      id,
      kind,
      source: { origin: { kind: "drop" }, path, name, sha256: fakeSha(`${id}${name}`) },
      state: "queued",
      stage: "detect",
      attempts: 0,
      priority: 0,
      est_tokens: 4000 + Math.floor(rt() * 20000),
      vault: v,
      pipeline: w.profile.app.default_pipeline,
      last_error: null,
      created_at: t,
      updated_at: t,
      acked_at: null,
    };
    const stem = name.replace(/\.\w+$/, "");
    const course = v === "etude" && /^(Cours|TP|Séance)/i.test(stem) ? COURSES[0] : null;
    w.meta.set(id, { vault: v ?? "etude", docName: name, chapter: stem, course, path });
    w.jobs.unshift(j);
    emit({ type: "job_updated", job: { ...j } });
    simulate(j);
    return j;
  };

  const finishApply = (j: Job, plan?: WritePlan) => {
    if (plan) w.plans.set(j.id, plan);
    j.state = "applied";
    j.stage = "garden";
    j.last_error = null;
    addHistory(j);
    touch(j);
    return { ...j };
  };

  const rules = () => w.profile.routing.rules;
  const matchRule = (name: string, content: string) => {
    for (const r of rules()) {
      try {
        if (new RegExp(r.pattern, "i").test(r.on === "name" ? name : content)) return r;
      } catch {
        /* motif invalide : ignoré */
      }
    }
    return null;
  };

  const questions: Question[] = MOCK_QUESTIONNAIRE;
  const detectVaults = async (path: string): Promise<VaultDetection> => {
    const known = (p: string, name: string): VaultCandidate => {
      const already = w.profile.vaults.find((v) => v.path === p)?.id ?? null;
      return { path: p, name, suggested_id: already ?? name.toLowerCase().replace(/vault$/, ""), folders: ["00-Inbox", "01-Notes", "99-Archives"], already };
    };
    const p = path.trim().replace(/\/$/, "");
    if (p === "~/Obsidian") return { kind: "parent", vaults: ["ULBVault", "PersonalVault", "TravailVault", "Archives2024"].map((n) => known(`~/Obsidian/${n}`, n)) };
    if (p.startsWith("~/Obsidian/")) return { kind: "vault", vault: known(p, p.split("/").pop() ?? p) };
    return { kind: "none", reason: "aucun dossier `.obsidian/` ici ni un niveau plus bas" };
  };

  const b: Backend = {
    status: async () => status(),
    listJobs: async (state?: JobState, limit = 200) =>
      w.jobs
        .filter((j) => !state || j.state === state)
        .sort((x, y) => (x.updated_at < y.updated_at ? 1 : x.updated_at > y.updated_at ? -1 : 0))
        .slice(0, limit)
        .map((j) => ({ ...j })),
    listJobsByStates: async (states, limit = 200, offset = 0) => {
      const set = new Set(states);
      return w.jobs
        .filter((j) => set.has(j.state))
        .sort((x, y) => (x.updated_at < y.updated_at ? 1 : x.updated_at > y.updated_at ? -1 : 0))
        .slice(offset, offset + limit)
        .map((j) => ({ ...j }));
    },
    submitPaths: async (paths, vault) => {
      const added = paths.map((p) => newJob(p.split(/[\\/]/).pop() ?? p, p, "ingest", vault)).map((j) => ({ ...j }));
      return { added, duplicates: [], rejected: [], directories: [], truncated: 0 };
    },
    submitText: async (title, _text, vault) => ({ ...newJob(title, null, "text", vault) }),
    preview: async (id) => {
      const j = byId(id);
      if (j.state !== "needs_review" && j.state !== "applied") return [];
      const plan = planFor(w, j);
      return plan.ops.map((op) => {
        const p = opPath(op);
        const before = op.op === "create_note" ? null : existingContent(w, plan.vault, p);
        return { op: op.op, path: p, before, after: applyOp(before, op) };
      });
    },
    planOf: async (id) => {
      const j = byId(id);
      return j.state === "needs_review" || j.state === "applied" ? planFor(w, j) : null;
    },
    promptOf: async (id) => {
      const j = byId(id);
      if (["queued", "paused", "skipped", "cancelled"].includes(j.state)) return null;
      return PROMPT_TEXT(j.source.name, w.meta.get(j.id)?.chapter ?? j.source.name, spec.long);
    },
    reviewSnapshot: async (id) => {
      const plan = await b.planOf(id);
      if (!plan) throw new Error("Plan introuvable pour ce job.");
      const [preview, prompt] = await Promise.all([b.preview(id), b.promptOf(id)]);
      return [preview, plan, prompt, JSON.stringify(plan)];
    },
    approve: async (id, plan) => finishApply(byId(id), plan),
    reject: async (id) => {
      const j = byId(id);
      j.state = "cancelled";
      j.last_error = "rejeté à la revue";
      touch(j);
    },
    sendToInbox: async (id, _expectedRevision) => {
      const j = byId(id);
      const stem = j.source.name.replace(/\.\w+$/, "");
      const path = `00-Inbox/${stem}.md`;
      const plan = planFor(w, j);
      return finishApply(j, { ...plan, ops: [{ op: "move_to_inbox", path, reason: "envoyé à l'inbox depuis la revue" }], base: [[path, null]] });
    },
    retry: async (id) => {
      const j = byId(id);
      j.state = "queued";
      j.attempts = 0;
      j.last_error = null;
      j.acked_at = null;
      touch(j);
    },
    retryFailed: async () => {
      const failed = w.jobs.filter((j) => j.state === "failed");
      for (const j of failed) {
        j.state = "queued";
        j.attempts = 0;
        j.last_error = null;
        j.acked_at = null;
        touch(j);
      }
      return failed.length;
    },
    ackJobs: async (ids, acked) => {
      const set = new Set(ids);
      let n = 0;
      for (const j of w.jobs) {
        if (set.has(j.id) && j.state === "failed") {
          j.acked_at = acked ? nowIso() : null;
          emit({ type: "job_updated", job: { ...j } });
          n++;
        }
      }
      return n;
    },
    listOpenFailures: async (limit = 2000) =>
      w.jobs
        .filter((j) => j.state === "failed" && !j.acked_at)
        .sort((a, b) => (a.updated_at < b.updated_at ? 1 : a.updated_at > b.updated_at ? -1 : 0))
        .slice(0, Math.min(limit, 2000)),
    markNotificationsSeen: async (at) => {
      notifSeenAt = at ?? nowIso();
    },
    cancel: async (id) => {
      const j = byId(id);
      if (j.state === "queued" || j.state === "running" || j.state === "paused" || j.state === "waiting_budget") {
        j.state = "cancelled";
        j.last_error = "annulé par l'utilisateur";
        touch(j);
      }
    },
    purge: async (id) => {
      const j = byId(id);
      const i = w.history.findIndex((h) => h.job_id === id);
      const files = i >= 0 ? w.history[i].files : [];
      const reverted = files.filter((f) => !f.reverted).length;
      const kept = files.filter((f) => hashStr(id + f.path) % 12 === 0).map((f) => f.path);
      if (i >= 0) w.history.splice(i, 1);
      j.state = "cancelled";
      j.last_error = "purgé";
      touch(j);
      return { reverted: Math.max(0, reverted - kept.length), kept, archive_removed: kept.length === 0, archive_note: kept.length ? "fichiers modifiés depuis : archive conservée" : null, errors: [] };
    },
    history: async (limit = 50) => w.history.slice(0, limit).map((h) => ({ ...h, files: h.files.map((f) => ({ ...f })) })),
    historyDiff: async (id, path, vault): Promise<HistoryDiff> => {
      const h = w.history.find((x) => x.job_id === id);
      const f = h?.files.find((x) => x.path === path && (!vault || x.vault === vault));
      if (!h || !f) throw `fichier absent du journal : ${path}`;
      const plan = planFor(w, byId(id));
      const ops = plan.ops.filter((o) => opPath(o) === path);
      const before = f.kind === "created" ? null : existingContent(w, f.vault, path);
      let after: string | null = before;
      for (const o of ops) after = applyOp(after, o);
      if (f.reverted) after = f.kind === "created" ? null : before;
      return { vault: f.vault, path, kind: opKind(ops[0] ?? { op: "add_link", from: path, to: path, label: "" }), before, after, changed_since: hashStr(id + path) % 11 === 0 };
    },
    openInObsidian: async (_job, _path, _vault) => {},
    setPriority: async (id, priority) => {
      const j = byId(id);
      j.priority = priority;
      touch(j);
    },
    undoJob: async (id) => {
      const h = w.history.find((x) => x.job_id === id);
      const reverted_paths = h ? h.files.filter((f) => !f.reverted).map((f) => f.path) : [];
      h?.files.forEach((f) => (f.reverted = true));
      return { reverted: reverted_paths.length, reverted_paths, conflicts: [], errors: [] };
    },
    undoHours: async (hours) => {
      const since = Date.now() - hours * 60 * MIN;
      const reverted_paths: string[] = [];
      for (const h of w.history) {
        if (Date.parse(h.updated_at) < since) continue;
        for (const f of h.files) if (!f.reverted) { f.reverted = true; reverted_paths.push(f.path); }
      }
      return { reverted: reverted_paths.length, reverted_paths, conflicts: [], errors: [] };
    },
    setPause: async (scope, paused) => {
      const same = (p: PauseScope) => p.scope === scope.scope && (("id" in p ? p.id : "") === ("id" in scope ? scope.id : ""));
      const i = pauses.findIndex(same);
      if (paused && i < 0) pauses.push(scope);
      if (!paused && i >= 0) pauses.splice(i, 1);
      emit({ type: "pause_changed", scope, paused });
    },
    toggleProvider: async (id, enabled) => {
      const p = w.profile.providers.find((x) => x.id === id);
      if (!p) throw `fournisseur inconnu : ${id}`;
      p.enabled = enabled;
    },
    confirmSecretBinding: async () => {},
    removeProvider: async (id, deleteSecret) => {
      const exists = w.profile.providers.some((x) => x.id === id);
      if (!exists) throw `fournisseur inconnu : ${id}`;
      w.profile = { ...w.profile, providers: w.profile.providers.filter((x) => x.id !== id) };
      if (deleteSecret) w.secrets.delete(id);
    },
    recoveryStatus: async () => null,
    readRawProfile: async () => b.getProfile(),
    repairProfile: async (toml) => b.saveProfile(toml),
    explainRoute: async (fileName, text, vault) => {
      const rule = matchRule(fileName, text);
      const kind = /\.(rs|py|ts|js)$/.test(fileName) ? "code" : /facture|mutuelle|bail|contrat/i.test(fileName) ? "admin" : /\.(vtt|srt)$/.test(fileName) ? "transcript" : /^(Cours|TP|Séance)/i.test(fileName) ? "cours" : /recette/i.test(fileName) ? "recette" : /journal/i.test(fileName) ? "journal" : "notes";
      const sensitivity = kind === "admin" ? "secret" : "private";
      const provider = sensitivity === "secret" ? "ollama" : (w.profile.llm.routing.distill ?? "ollama");
      const inTok = Math.ceil(text.length / 4) + 1200;
      const cost = provider === "anthropic" ? inTok * 3e-6 + 2000 * 15e-6 : 0;
      return {
        classification: { kind, lang: "fr", sensitivity, length: text.length > 20000 ? "long" : text.length > 2000 ? "medium" : "short", has_code: kind === "code", has_math: /\$|∑|∫|limite|suite|théorème/i.test(text + fileName), source: "heuristic" },
        route: rule ? rule.pattern : null,
        provider,
        model: provider === "anthropic" ? "claude-sonnet-4-5" : provider === "ollama" ? "qwen3:4b" : null,
        action: kind === "journal" ? "journal" : "create",
        reviewer: kind === "cours" ? "ollama" : null,
        notes: [`coffre visé : ${vault ?? rule?.vault ?? w.profile.default_vault ?? "—"}`, ...(sensitivity === "secret" ? ["sensibilité secret : fournisseur local imposé"] : [])],
        est_input_tokens: inTok,
        est_output_tokens: 2000,
        est_cost_usd: cost,
      };
    },
    detectLlms: async () =>
      spec.errors
        ? { ollama: { base_url: "http://127.0.0.1:11434", reachable: false, models: [], error: "connexion refusée : Connection refused (os error 61) ; le démon n'écoute pas sur 127.0.0.1:11434" }, agents: [] }
        : {
            ollama: { base_url: "http://127.0.0.1:11434", reachable: true, models: spec.empty ? [] : spec.long ? ["hf.co/bartowski/Qwen2.5-7B-Instruct-GGUF:Q4_K_M-imatrix-très-long-nom-de-modèle", "qwen3:4b"] : ["qwen3:4b", "qwen2.5:7b", "llama3.2:3b", "nomic-embed-text"], error: null },
            agents: spec.empty ? [] : [{ name: "claude", adapter: "claude-code", path: "/usr/local/bin/claude" }, { name: "qwen", adapter: "qwen-code", path: "/opt/homebrew/bin/qwen" }],
          },
    thermalStatus: async () => thermalOf(w, thermalMode),
    setThermalMode: async (mode) => {
      thermalMode = mode;
      w.profile.app.thermal_mode = mode;
      const s = thermalOf(w, mode);
      emit({ type: "system_changed", status: s });
      return s;
    },
    getProfile: async () => toToml(w.profile),
    saveProfile: async (toml) => {
      if (!/^\s*version\s*=/m.test(toml)) throw "profil invalide : champ `version` manquant";
    },
    profileJson: async () => clone(w.profile),
    saveProfileJson: async (p) => {
      w.profile = clone(p);
      thermalMode = p.app.thermal_mode;
    },
    detectVaults,
    vaultsHealth: async () => w.profile.vaults.map((v) => ({ id: v.id, exists: !vaultMissing(v.id), obsidian: !vaultMissing(v.id), refs: refsOf(w.profile, v.id) })),
    addVaults: async (list) => {
      for (const n of list) if (w.profile.vaults.some((v) => v.id === n.id || v.path === n.path)) throw `« ${n.id} » est déjà enregistré`;
      const added = list.map((n) => ({ id: n.id, path: n.path, archive_dir: "99-Archives", inbox_dir: "00-Inbox", sensitivity: "private" as const, policy: "review" as const, auto_threshold: 0.8, git_snapshot: false, gardened: true, folders: Object.fromEntries(n.folders.map((f) => [f, {}])) }));
      w.profile = { ...w.profile, default_vault: w.profile.default_vault ?? added[0]?.id ?? null, vaults: [...w.profile.vaults, ...added] };
      return clone(w.profile);
    },
    renameVault: async (old, next) => {
      if (w.profile.vaults.some((v) => v.id === next)) throw `l'identifiant « ${next} » est déjà pris`;
      const sw = (x: string | null | undefined) => (x === old ? next : x);
      const p = w.profile;
      w.profile = {
        ...p,
        default_vault: sw(p.default_vault),
        vaults: p.vaults.map((v) => (v.id === old ? { ...v, id: next } : v)),
        watchers: p.watchers.map((x) => ({ ...x, vault: sw(x.vault) ?? x.vault })),
        routing: { rules: p.routing.rules.map((r) => ({ ...r, vault: sw(r.vault) ?? undefined })) },
        capture: p.capture && { ...p.capture, vault: sw(p.capture.vault), prefs_vault: sw(p.capture.prefs_vault) },
      };
      w.notes.forEach((n) => n.vault === old && (n.vault = next));
      w.jobs.forEach((j) => j.vault === old && (j.vault = next));
      w.history.forEach((h) => h.vault_id === old && (h.vault_id = next));
      return clone(w.profile);
    },
    removeVault: async (id) => {
      const r = refsOf(w.profile, id);
      const blocking = [...r.watchers.map((x) => `dossier suivi « ${x} »`), ...r.rules.map((x) => `règle « ${x} »`), ...(r.agent_memory ? ["mémoire des agents"] : []), ...(r.preferences ? ["préférences"] : [])];
      if (blocking.length) throw `« ${id} » est encore utilisé par : ${blocking.join(", ")}`;
      const p = w.profile;
      w.profile = { ...p, vaults: p.vaults.filter((v) => v.id !== id), default_vault: p.default_vault === id ? null : p.default_vault };
      w.notes = w.notes.filter((n) => n.vault !== id);
      return clone(w.profile);
    },
    setSecret: async (provider) => void w.secrets.add(provider),
    deleteSecret: async (provider) => void w.secrets.delete(provider),
    testProvider: async (id) => {
      const p = w.profile.providers.find((x) => x.id === id);
      if (!p) throw `fournisseur inconnu : ${id}`;
      if (p.enabled === false) throw `fournisseur « ${id} » désactivé dans le profil`;
      if (p.kind === "api" && !w.secrets.has(id)) throw `clé API absente pour « ${id} » : ajouter la clé dans Modèles`;
      const u: Usage = { provider: id, model: p.model_fast ?? p.adapter ?? "m", input_tokens: 12, output_tokens: 3, cached_tokens: 0, cost_estimate: 0, measured: p.kind !== "agent", job_id: null, at: nowIso(), latency_ms: p.kind === "local" ? 340 : p.kind === "agent" ? 2100 : 610 };
      emit({ type: "usage_recorded", usage: u });
      return u;
    },
    recentUsage: async (limit) => w.usage.slice(0, limit),
    audit: async (limit) => w.egress.slice(0, limit),
    lint: async (vault) => lintWorld(w, vault),
    garden: async (vault) => {
      if (!w.profile.vaults.some((v) => v.id === vault)) throw `coffre introuvable : « ${vault} »`;
      let n = 0;
      for (const note of w.notes) if (note.vault === vault && note.missing.length) (note.missing = []), n++;
      return n;
    },
    routeTest: async (name, content): Promise<RouteDecision> => {
      const r = matchRule(name, content);
      const dv = w.profile.default_vault ?? "";
      if (!r) return { decision: "needs_llm", vault: dv };
      if (r.action === "skip") return { decision: "skip", reason: `règle « ${r.pattern} »` };
      if (r.action === "inbox") return { decision: "inbox", vault: r.vault ?? dv, reason: `règle « ${r.pattern} »` };
      if (r.action === "archive_only") return { decision: "archive_only", vault: r.vault ?? dv };
      return { decision: "route", vault: r.vault ?? dv, folder: r.folder ?? "00-Inbox", note_type: r.note_type ?? null, rule: r.pattern };
    },
    searchNotes: async (query, vault, limit = 30) => {
      await delay(spec.id === "many" ? 220 : 120); // latence simulée
      return searchWorld(w, query, vault, limit);
    },
    openNote: async () => {},
    readNote: async (vault, path) => {
      const rel = path.replace(/\.md$/, "");
      const note = w.notes.find((n) => n.vault === vault && n.path.replace(/\.md$/, "") === rel);
      if (!note) throw new Error(`note introuvable : ${rel}`);
      return `---\ntitle: "${note.title}"\ntags: [${note.tags.join(", ")}]\n---\n# ${note.title}\n\n${note.body}\n`;
    },
    clipUrl: async (url, vault) => {
      const target = vault ?? w.profile.default_vault ?? w.profile.vaults[0]?.id ?? "perso";
      const j: Job = {
        id: `clip-${Date.now()}`,
        kind: "ingest",
        state: "queued",
        stage: "detect",
        vault: target,
        pipeline: "default",
        source: { name: `${url.replace(/^https?:\/\//, "").slice(0, 32)}.html`, sha256: "demo", path: null, origin: { kind: "drop" } },
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
        attempts: 0,
        priority: 0,
        est_tokens: 0,
        acked_at: null,
        last_error: null,
      };
      w.jobs.unshift(j);
      return j;
    },
    backupVaults: async (vault) => {
      const targets = vault ? [vault] : w.profile.vaults.map((v) => v.id);
      return targets.map((v) => ({
        vault: v,
        files: 2,
        committed: true,
        skipped_no_repo: false,
        pushed: null,
        error: null,
      }));
    },
    reindexNotes: async (vault) => w.notes.filter((n) => !vault || n.vault === vault).length,
    cortexGraph: async (maxNodes = 260) => {
      const cap = Math.max(24, Math.min(600, maxNodes));
      const byVault = new Map<string, number>();
      for (const n of w.notes) byVault.set(n.vault, (byVault.get(n.vault) ?? 0) + 1);
      const vaults = w.profile.vaults.map((v) => ({
        id: v.id,
        name: v.id,
        path: v.path,
        note_count: byVault.get(v.id) ?? 0,
      }));
      const slice = w.notes.slice(0, cap);
      const seenFolder = new Set<string>();
      const nodes = slice.map((n) => {
        const clean = n.path.replace(/\.md$/, "");
        const folder = clean.includes("/") ? clean.split("/")[0] : "Racine";
        const fkey = `${n.vault}::${folder}`;
        const isHub = !seenFolder.has(fkey);
        seenFolder.add(fkey);
        return {
          id: `${n.vault}::${clean}`,
          vault: n.vault,
          path: clean,
          folder,
          title: n.title,
          tags: n.tags.map((t) => (t.startsWith("#") ? t : `#${t}`)),
          excerpt: n.body.slice(0, 200),
          updated_at: new Date().toISOString(),
          words: n.body.split(/\s+/).filter(Boolean).length,
          in_links: isHub ? 3 : 1,
          out_links: 1,
          is_hub: isHub,
        };
      });
      const edges: { from: string; to: string; kind: string }[] = [];
      const hubByFolder = new Map<string, string>();
      for (const n of nodes) if (n.is_hub) hubByFolder.set(`${n.vault}::${n.folder}`, n.id);
      for (const n of nodes) {
        const hub = hubByFolder.get(`${n.vault}::${n.folder}`);
        if (hub && hub !== n.id) edges.push({ from: n.id, to: hub, kind: "folder" });
      }
      return { vaults, nodes, edges, total_notes: w.notes.length, truncated: w.notes.length > cap, ambiguous_links: 0, unresolved_links: 0 };
    },
    questionnaire: async () => questions,
    finishOnboarding: async (answers) => {
      if (!w.profile.vaults.length) {
        const raw = answers.vault_path;
        const path = (Array.isArray(raw) ? raw[0] : raw) || "~/Obsidian/Main";
        w.profile = { ...w.profile, default_vault: "main", vaults: [{ id: "main", path, archive_dir: "99-Archives", inbox_dir: "00-Inbox", sensitivity: "private", policy: "review", auto_threshold: 0.8, git_snapshot: false, gardened: true, folders: { "00-Inbox": {} } }] };
      }
      return null;
    },
    scanVaultPath: async (path) => {
      const p = path.trim().replace(/[\\/]+$/, "");
      const name = p.split(/[\\/]/).pop() ?? p;
      const vault = (n: string) => ({ name: n, path: `${p}/${n}`, notes_estimate: null as number | null });
      const base = { path: p, vaults: [], truncated: false, message: null };
      if (!p) return { ...base, kind: "invalid", message: "Indique un dossier." };
      if (/nouveau|new/i.test(name)) return { ...base, kind: "missing" };
      if (["Cours", "Perso", "Travail", "Main", "ULBVault", "PersonalVault", "TravailVault"].includes(name)) return { ...base, kind: "vault", vaults: [{ name, path: p, notes_estimate: 128 }] };
      if (/obsidian/i.test(p)) return { ...base, kind: "parent", vaults: [vault("ULBVault"), vault("PersonalVault"), vault("TravailVault")].map((v, i) => ({ ...v, notes_estimate: [128, 42, 76][i] })) };
      return { ...base, kind: "empty" };
    },
    listPresets: async () => MOCK_PRESETS.map((x) => presetInfo(x, w.profile)),
    previewPreset: async (id) => presetDiff(presetOf(id), w.profile),
    applyPreset: async (id) => {
      const [next, diff] = applyMockPreset(presetOf(id), w.profile);
      w.profile = next;
      return diff;
    },
    onEvent: async (cb) => {
      listeners.push(cb);
      if (!timer && spec.live) timer = setInterval(tick, 2200);
      return () => {
        const i = listeners.indexOf(cb);
        if (i >= 0) listeners.splice(i, 1);
        if (!listeners.length && timer) {
          clearInterval(timer);
          timer = null;
        }
      };
    },
  };

  // Latence simulée sur chaque appel (légère, déterministe) ; scénario `errors` : rejets ciblés.
  const wrapped = {} as Record<string, unknown>;
  for (const [name, fn] of Object.entries(b) as [string, (...a: unknown[]) => Promise<unknown>][]) {
    if (name === "onEvent") {
      wrapped[name] = fn;
      continue;
    }
    wrapped[name] = async (...a: unknown[]) => {
      await delay(10 + Math.floor(lat() * 50));
      const fail = spec.errors ? FAILING[name]?.(a, w) : null;
      if (fail) throw fail;
      return fn(...a);
    };
  }
  return wrapped as unknown as Backend;
}

// Exposé pour les tests.
export const __test = { searchWorld, lintWorld, renderNote };
export type { ProfileJson };
