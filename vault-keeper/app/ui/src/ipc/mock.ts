// Backend simulé : développement de l'UI dans un navigateur et tests.
// Aucune donnée réelle, aucun réseau.

import type { Backend, ProfileJson, Question, RouteDecision } from "./api";
import { MOCK_PRESETS, applyMockPreset, presetDiff, presetInfo, presetOf } from "./mockPresets";
import type { Event } from "./generated/Event";
import type { HistoryEntry } from "./generated/HistoryEntry";
import type { Job } from "./generated/Job";
import type { Status } from "./generated/Status";
import type { Stage } from "./generated/Stage";
import type { ThermalMode } from "./generated/ThermalMode";
import type { ThermalStatus } from "./generated/ThermalStatus";

const now = () => new Date().toISOString();

function job(id: string, name: string, state: Job["state"], stage: Stage, err: string | null = null): Job {
  return {
    id,
    kind: "ingest",
    source: { origin: { kind: "drop" }, path: `/demo/${name}`, name, sha256: id.padEnd(64, "0") },
    state,
    stage,
    attempts: 0,
    priority: 0,
    est_tokens: 1800,
    vault: "main",
    pipeline: "ingest-default",
    last_error: err,
    created_at: now(),
    updated_at: now(),
  };
}

export function mockBackend(): Backend {
  const listeners: ((e: Event) => void)[] = [];
  const jobs: Job[] = [
    job("a1b2c3d4e5f60708", "algebre-chap3.pdf", "needs_review", "review"),
    job("b2c3d4e5f6070809", "facture-edf.pdf", "applied", "garden"),
    job("c3d4e5f60708090a", "notes-reunion.md", "running", "distill"),
    job("d4e5f60708090a0b", "scan.png", "skipped", "detect", "règle \\.png$"),
  ];
  let paused = false;
  let profile: ProfileJson = {
    version: 2,
    vaults: [
      {
        id: "main",
        path: "~/Obsidian/Main",
        archive_dir: "99-Archives",
        inbox_dir: "00-Inbox",
        sensitivity: "private",
        policy: "review",
        auto_threshold: 0.8,
        git_snapshot: false,
        folders: { "01-Cours": { color: "#38bdf8", default_type: "fiche" }, "21-Administratif": { color: "#f87171", sensitivity: "secret" } },
      },
    ],
    watchers: [{ id: "inbox", path: "~/Inbox-Obsidian", vault: "main", pipeline: "ingest-default", include: ["*"], exclude: [".*"], paused: false }],
    providers: [
      { id: "ollama", kind: "local", flavor: "ollama", base_url: "http://127.0.0.1:11434", model_fast: "qwen2.5:7b", timeout_s: 120 },
      { id: "anthropic", kind: "api", flavor: "anthropic", model_fast: "modèle-rapide", model_smart: "modèle-fort", budget: { monthly_cost: 5, mode: "hard" }, timeout_s: 120 },
    ],
    llm: { policy: "local_first", routing: { classify: "ollama", distill: "anthropic" }, local_fallback: true, monthly_budget: 5 },
    routing: { rules: [{ pattern: "facture", on: "name", action: "route", vault: "main", folder: "21-Administratif" }] },
    redact: { extra_patterns: [], entropy: true },
    app: { ascii_background: true, updates: false, language: "fr", default_pipeline: "ingest-default", preview_prompts: true, thermal_mode: "balanced" },
  };
  const emit = (e: Event) => listeners.forEach((l) => l(e));
  const disabled = new Set<string>();
  let thermalMode: ThermalMode = "balanced";
  const thermal = (): ThermalStatus => ({
    mode: thermalMode,
    regime: "full",
    throttle: { max_concurrent_jobs: 1, local_llm_paused: false, local: { num_thread: null, num_ctx: null }, cooldown_ms: 0 },
    sample: { thermal: "nominal", cpu_load: 12, power: "ac", battery_percent: null, logical_cores: 8 },
    cpu_load_smoothed: 12,
    reason: "conditions normales (simulé)",
    fan_speed_readable: false,
  });
  const status = (): Status => ({
    counts: { applied: 1, needs_review: 1, running: 1, skipped: 1 },
    pending_jobs: 1,
    pending_tokens: 1800,
    paused: paused ? [{ scope: "global" }] : [],
    providers: [
      { id: "ollama", kind: "local", model: "qwen2.5:7b", paused: false, enabled: !disabled.has("ollama"), priority: 100, has_key: true, tokens_today: 12400, cost_today: 0, tokens_month: 230000, cost_month: 0, calls_today: 9 },
      { id: "anthropic", kind: "api", model: "modèle-fort", paused: false, enabled: !disabled.has("anthropic"), priority: 100, has_key: true, tokens_today: 4100, cost_today: 0.03, tokens_month: 61000, cost_month: 0.41, calls_today: 2 },
    ],
    vaults: [["main", "~/Obsidian/Main", true]],
    allowed_hosts: [["anthropic", "https://api.anthropic.com:443"], ["ollama", "http://127.0.0.1:11434"]],
    profile_errors: [],
  });
  const questions: Question[] = [
    { id: "vault_path", question: "Où se trouve ton coffre Obsidian ?", kind: "path", options: [], next: {}, default: "~/Obsidian/Main" },
    {
      id: "llm_mode",
      question: "Quel moteur d'IA veux-tu utiliser ?",
      kind: "single",
      options: [
        { id: "local", label: "100 % local (Ollama…) — rien ne sort" },
        { id: "api", label: "Clé API" },
        { id: "none", label: "Pas d'IA" },
      ],
      next: {},
      default: "local",
    },
    { id: "custom_needs", question: "Un besoin que ces options ne couvrent pas ?", kind: "text", options: [], next: {} },
  ];
  const b: Backend = {
    status: async () => status(),
    listJobs: async (state) => jobs.filter((j) => !state || j.state === state),
    submitPaths: async (paths) => {
      const created = paths.map((p, i) => job(`${Date.now().toString(16)}${i}`.slice(0, 16).padEnd(16, "0"), p.split(/[\\/]/).pop() ?? p, "queued", "detect"));
      jobs.unshift(...created);
      created.forEach((j) => emit({ type: "job_updated", job: j }));
      return created;
    },
    submitText: async (title) => {
      const j = job(Date.now().toString(16).padEnd(16, "0"), `${title}.md`, "queued", "detect");
      jobs.unshift(j);
      return j;
    },
    preview: async () => [
      {
        op: "create_note",
        path: "01-Cours/Algèbre — chapitre 3.md",
        before: null,
        after: "---\ntitle: Algèbre — chapitre 3\ntype: fiche\ntags: [maths]\n---\n# Algèbre — chapitre 3\n\n## Définitions\n- Un sous-groupe…",
      },
    ],
    planOf: async (id) => ({ job_id: id, vault: "main", ops: [], confidence: 0.72, rationale: "Cours de mathématiques (chapitre 3).", provider_usage: [], base: [] }),
    promptOf: async () => "[système]\nTu es l'assistant de classement…\n\n[document]\nChapitre 3 — Groupes…",
    approve: async (id) => {
      const j = jobs.find((x) => x.id === id)!;
      j.state = "applied";
      emit({ type: "job_updated", job: j });
      return j;
    },
    reject: async (id) => {
      const j = jobs.find((x) => x.id === id);
      if (j) j.state = "cancelled";
    },
    sendToInbox: async (id) => b.approve(id),
    retry: async () => {},
    cancel: async () => {},
    purge: async (id) => {
      const j = jobs.find((x) => x.id === id);
      const reverted = j?.state === "applied" ? 1 : 0;
      if (j) {
        j.state = "cancelled";
        j.last_error = "purgé";
        emit({ type: "job_updated", job: j });
      }
      return { reverted, kept: [], archive_removed: true, archive_note: null };
    },
    setPriority: async () => {},
    history: async () => MOCK_HISTORY,
    historyDiff: async (_job, path) =>
      path.startsWith("01-Cours/Algèbre")
        ? { path, kind: "created", before: null, after: "# Algèbre — chapitre 3\n\n## Définitions\n- Un sous-groupe…", changed_since: false }
        : { path, kind: "modified", before: "# Groupes\n", after: "# Groupes\n\nVoir [[Algèbre — chapitre 3]].\n", changed_since: false },
    openInObsidian: async () => {},
    undoJob: async () => [1, []],
    undoHours: async () => [3, []],
    explainRoute: async (fileName, text) => ({
      classification: { kind: /\.(rs|py|ts)$/.test(fileName) ? "code" : "cours", lang: "fr", sensitivity: "public", length: text.length > 20000 ? "long" : text.length > 2000 ? "medium" : "short", has_code: false, has_math: false, source: "heuristic" },
      route: null,
      provider: "local",
      model: null,
      action: "create",
      reviewer: null,
      notes: ["simulé"],
      est_input_tokens: Math.ceil(text.length / 4),
      est_output_tokens: 2000,
      est_cost_usd: 0,
    }),
    scanVaultPath: async (path) => {
      const p = path.trim().replace(/[\\/]+$/, "");
      const name = p.split(/[\\/]/).pop() ?? p;
      const vault = (n: string) => ({ name: n, path: `${p}/${n}`, notes_estimate: null as number | null });
      const base = { path: p, vaults: [], truncated: false, message: null };
      if (!p) return { ...base, kind: "invalid", message: "Indique un dossier." };
      if (/nouveau|new/i.test(name)) return { ...base, kind: "missing" };
      if (["Cours", "Perso", "Travail", "Main"].includes(name)) return { ...base, kind: "vault", vaults: [{ name, path: p, notes_estimate: 128 }] };
      if (/obsidian/i.test(p)) return { ...base, kind: "parent", vaults: [vault("Cours"), vault("Perso"), vault("Travail")].map((v, i) => ({ ...v, notes_estimate: [128, 42, 76][i] })) };
      return { ...base, kind: "empty" };
    },
    detectLlms: async () => ({
      ollama: { base_url: "http://127.0.0.1:11434", reachable: true, models: ["qwen3:4b", "qwen2.5:7b"], error: null },
      agents: [{ name: "claude", adapter: "claude-code", path: "/usr/local/bin/claude" }],
    }),
    thermalStatus: async () => thermal(),
    setThermalMode: async (mode) => {
      thermalMode = mode;
      profile = { ...profile, app: { ...profile.app, thermal_mode: mode } };
      const status = thermal();
      emit({ type: "system_changed", status });
      return status;
    },
    toggleProvider: async (id, enabled) => {
      if (!profile.providers.some((x) => x.id === id)) throw new Error(`fournisseur inconnu : ${id}`);
      if (enabled) disabled.delete(id);
      else disabled.add(id);
    },
    setPause: async (scope, p) => {
      if ("scope" in scope && scope.scope === "global") paused = p;
      emit({ type: "pause_changed", scope, paused: p });
    },
    getProfile: async () => 'version = 1\n\n[[vaults]]\nid = "main"\npath = "~/Obsidian/Main"\n',
    saveProfile: async () => {},
    profileJson: async () => profile,
    saveProfileJson: async (p) => {
      profile = p;
    },
    setSecret: async () => {},
    deleteSecret: async () => {},
    testProvider: async (id) => ({ provider: id, model: "m", input_tokens: 12, output_tokens: 3, cached_tokens: 0, cost_estimate: 0, measured: true, job_id: null, at: now(), latency_ms: 240 }),
    recentUsage: async () => [],
    audit: async () => [
      { at: now(), provider: "anthropic", host: "api.anthropic.com", bytes_out: 8123, bytes_in: 2310, tokens: 0, payload_sha256: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08", allowed: true, reason: "ok" },
    ],
    lint: async () => ({ notes: 128, missing_fields: [["01-Cours/X", ["tags"]]], broken_links: [], orphans: ["00-Inbox/brouillon"], outside_allowed: [] }),
    garden: async () => 4,
    routeTest: async (name): Promise<RouteDecision> =>
      /facture/i.test(name) ? { decision: "route", vault: "main", folder: "21-Administratif", note_type: null, rule: "facture" } : { decision: "needs_llm", vault: "main" },
    questionnaire: async () => questions,
    finishOnboarding: async () => null,
    listPresets: async () => MOCK_PRESETS.map((x) => presetInfo(x, profile)),
    previewPreset: async (id) => presetDiff(presetOf(id), profile),
    applyPreset: async (id) => {
      const [next, diff] = applyMockPreset(presetOf(id), profile);
      profile = next;
      return diff;
    },
    onEvent: async (cb) => {
      listeners.push(cb);
      return () => listeners.splice(listeners.indexOf(cb), 1);
    },
  };
  return b;
}

const MOCK_HISTORY: HistoryEntry[] = [
  {
    job_id: "h1",
    source_name: "algebre-ch3.pdf",
    state: "applied",
    updated_at: "2026-11-25T18:02:00Z",
    vault_name: "Coffre",
    vault_id: "main",
    last_error: null,
    files: [
      { path: "01-Cours/Algèbre — chapitre 3.md", kind: "created", reverted: false },
      { path: "01-Cours/Groupes.md", kind: "modified", reverted: false },
    ],
  },
  {
    job_id: "h2",
    source_name: "facture-edf.pdf",
    state: "applied",
    updated_at: "2026-11-24T09:15:00Z",
    vault_name: "Coffre",
    vault_id: "main",
    last_error: null,
    files: [{ path: "04-Admin/Facture EDF.md", kind: "created", reverted: true }],
  },
];
