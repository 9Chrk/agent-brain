// Backend simulé : développement de l'UI dans un navigateur et tests.
// Aucune donnée réelle, aucun réseau.

import type { Backend, ProfileJson, Question, RouteDecision, VaultCandidate, VaultCfg, VaultDetection } from "./api";
import { refsOf } from "../features/vaults/model";
import { MOCK_QUESTIONNAIRE } from "./mock-questionnaire";
import type { Event } from "./generated/Event";
import type { HistoryEntry } from "./generated/HistoryEntry";
import type { Job } from "./generated/Job";
import type { Status } from "./generated/Status";
import type { Stage } from "./generated/Stage";
import type { ThermalMode } from "./generated/ThermalMode";
import type { ThermalStatus } from "./generated/ThermalStatus";
import { MOCK_NOTE_COUNT, mockSearch } from "./mockSearch";
import { MOCK_PRESETS, applyMockPreset, presetDiff, presetInfo, presetOf } from "./mockPresets";
import { failureCount, makeFailedJobs, makeLiveOcrFailure } from "./fixtures/failures";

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
    vault: "etude",
    pipeline: "ingest-default",
    last_error: err,
    created_at: now(),
    updated_at: now(),
    acked_at: null,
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
    default_vault: "etude",
    vaults: [
      mockVault("etude", "~/Obsidian/ULBVault", "private", "auto", { BA1: { color: "#38bdf8", default_type: "fiche" }, BA2: { color: "#a78bfa", default_type: "fiche" }, BA3: {} }, {
        desc: "Cours ULB synchronisés",
        gardened: false,
      }),
      mockVault("perso", "~/Obsidian/PersonalVault", "private", "review", { "00-Inbox": {}, "01-Cours": { color: "#38bdf8" }, "03-Ressources": {}, "04-Administratif": { color: "#f87171", sensitivity: "secret" } }, {
        llm_policy: "local_only",
      }),
      mockVault("dev", "~/Obsidian/AgentMemory", "private", "auto", { "01-Projets": { color: "#1f56f9", default_type: "projet" }, "02-Architecture": {}, "03-Debug-Runbooks": { default_type: "runbook" } }, {
        note_types: { runbook: { required: ["title", "symptome", "cause", "fix"] } },
      }),
    ],
    capture: { enabled: true, vault: "dev", prefs_vault: "perso" },
    watchers: [{ id: "ulb", path: "~/Documents/ULB - Sciences Informatiques", vault: "etude", pipeline: "ingest-default", include: ["*"], exclude: [".*"], paused: false }],
    providers: [
      { id: "ollama", kind: "local", flavor: "ollama", base_url: "http://127.0.0.1:11434", model_fast: "qwen2.5:7b", timeout_s: 120 },
      { id: "anthropic", kind: "api", flavor: "anthropic", model_fast: "modèle-rapide", model_smart: "modèle-fort", budget: { monthly_cost: 5, mode: "hard" }, timeout_s: 120 },
    ],
    llm: { policy: "local_first", routing: { classify: "ollama", distill: "anthropic" }, local_fallback: true, monthly_budget: 5 },
    routing: { rules: [{ pattern: "facture", on: "name", action: "route", vault: "perso", folder: "04-Administratif" }] },
    redact: { extra_patterns: [], entropy: true },
    app: { ascii_background: true, updates: false, language: "fr", default_pipeline: "ingest-default", preview_prompts: true, thermal_mode: "balanced" },
  };
  // Même règle que le cœur : un job qui quitte `failed` perd son acquittement.
  const emit = (e: Event) => {
    if (e.type === "job_updated" && e.job.state !== "failed") {
      e.job.acked_at = null;
      const stored = jobs.find((x) => x.id === e.job.id);
      if (stored) stored.acked_at = null;
    }
    listeners.forEach((l) => l(e));
  };
  let notifSeenAt: string | null = null;
  // Fixture `?pannes=<n>` : avalanche d'échecs puis rafale OCR (fixtures/failures.ts).
  const pannes = typeof location !== "undefined" ? failureCount(location.search) : 0;
  if (pannes > 0) {
    jobs.push(...makeFailedJobs(pannes));
    let live = 0;
    const rafale = setInterval(() => {
      live++;
      const j = makeLiveOcrFailure(live);
      jobs.unshift(j);
      emit({ type: "job_updated", job: j });
      if (live >= 40) clearInterval(rafale);
    }, 3000);
  }
  /** Démo : un job déposé franchit une étape toutes les ~0,9 s jusqu'à être appliqué. */
  const STEPS: Stage[] = ["detect", "convert", "archive", "redact", "classify", "route", "distill", "plan", "apply", "garden"];
  const simulate = (j: Job) => {
    let i = 0;
    const tick = () => {
      if (j.state === "cancelled" || j.state === "failed") return;
      i++;
      if (i >= STEPS.length) {
        j.state = "applied";
      } else {
        j.state = "running";
        j.stage = STEPS[i];
      }
      j.updated_at = now();
      emit({ type: "job_updated", job: { ...j } });
      if (j.state !== "applied") setTimeout(tick, 700 + Math.random() * 500);
    };
    setTimeout(tick, 600);
  };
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
    counts: { applied: 1, needs_review: 1, running: 1, skipped: 1, failed: jobs.filter((j) => j.state === "failed").length },
    pending_jobs: 1,
    pending_tokens: 1800,
    paused: paused ? [{ scope: "global" }] : [],
    providers: profile.providers.map((p) => {
      const isOllama = p.id === "ollama";
      return {
        id: p.id,
        kind: p.kind,
        model: p.model_smart ?? p.model_fast ?? p.adapter ?? "—",
        paused: false,
        enabled: !disabled.has(p.id),
        priority: p.priority ?? 100,
        has_key: true,
        key_error: null,
        key_needs_confirm: false,
        tokens_today: isOllama ? 12400 : 4100,
        cost_today: isOllama ? 0 : 0.03,
        tokens_month: isOllama ? 230000 : 61000,
        cost_month: isOllama ? 0 : 0.41,
        calls_today: isOllama ? 9 : 2,
      };
    }),
    vaults: profile.vaults.map((v) => [v.id, v.path, true] as [string, string, boolean]),
    allowed_hosts: [["anthropic", "https://api.anthropic.com:443"], ["ollama", "http://127.0.0.1:11434"]],
    profile_errors: [],
    worker_error: null,
    watcher_errors: {},
    audit_errors: 0,
    tool_missing: 0,
    ...notifCounts(),
  });
  const notifCounts = () => {
    const open = jobs.filter((j) => j.state === "failed" && !j.acked_at);
    return {
      failed_open: open.length,
      failed_unseen: open.filter((j) => !notifSeenAt || j.updated_at > notifSeenAt).length,
      notif_seen_at: notifSeenAt,
    };
  };
  const questions: Question[] = MOCK_QUESTIONNAIRE;
  const b: Backend = {
    status: async () => status(),
    listJobs: async (state, limit) => jobs.filter((j) => !state || j.state === state).slice(0, limit),
    listJobsByStates: async (states, limit = 200, offset = 0) => {
      const set = new Set(states);
      return jobs.filter((j) => set.has(j.state)).slice(offset, offset + limit);
    },
    submitPaths: async (paths, vault) => {
      const created = paths.map((p, i) => job(`${Date.now().toString(16)}${i}`.slice(0, 16).padEnd(16, "0"), p.split(/[\\/]/).pop() ?? p, "queued", "detect"));
      created.forEach((j) => (j.vault = vault ?? "etude"));
      jobs.unshift(...created);
      created.forEach((j) => {
        emit({ type: "job_updated", job: j });
        simulate(j);
      });
      return { added: created, duplicates: [], rejected: [], directories: [], truncated: 0 };
    },
    submitText: async (title) => {
      const j = job(Date.now().toString(16).padEnd(16, "0"), `${title}.md`, "queued", "detect");
      jobs.unshift(j);
      emit({ type: "job_updated", job: j });
      simulate(j);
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
    planOf: async (id) => ({ job_id: id, vault: "etude", ops: [], confidence: 0.72, rationale: "Cours de mathématiques (chapitre 3).", provider_usage: [], base: [] }),
    promptOf: async () => "[système]\nTu es l'assistant de classement…\n\n[document]\nChapitre 3 — Groupes…",
    reviewSnapshot: async (id) => {
      const plan = await b.planOf(id);
      if (!plan) throw new Error("Plan introuvable pour ce job.");
      const [preview, prompt] = await Promise.all([b.preview(id), b.promptOf(id)]);
      return [preview, plan, prompt, JSON.stringify(plan)];
    },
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
    sendToInbox: async (id, _expectedRevision) => b.approve(id),
    retry: async () => {},
    ackJobs: async (ids, acked) => {
      const set = new Set(ids);
      const touched: Job[] = [];
      for (const j of jobs) {
        if (set.has(j.id) && j.state === "failed") {
          j.acked_at = acked ? now() : null;
          touched.push(j);
        }
      }
      if (ids.length > 200) emit({ type: "log", level: "info", message: `${touched.length} notifications ${acked ? "effacées" : "rétablies"}` });
      else touched.forEach((j) => emit({ type: "job_updated", job: { ...j } }));
      return touched.length;
    },
    listOpenFailures: async (limit = 2000) =>
      jobs
        .filter((j) => j.state === "failed" && !j.acked_at)
        .sort((a, b) => (a.updated_at < b.updated_at ? 1 : a.updated_at > b.updated_at ? -1 : 0))
        .slice(0, Math.min(limit, 2000)),
    markNotificationsSeen: async (at) => {
      notifSeenAt = at ?? now();
    },
    retryFailed: async () => {
      const failed = jobs.filter((j) => j.state === "failed");
      failed.forEach((j) => {
        j.state = "queued";
        j.attempts = 0;
        j.last_error = null;
        j.acked_at = null;
      });
      return failed.length;
    },
    cancel: async () => {},
    purge: async (id) => {
      const j = jobs.find((x) => x.id === id);
      const reverted = j?.state === "applied" ? 1 : 0;
      if (j) {
        j.state = "cancelled";
        j.last_error = "purgé";
        emit({ type: "job_updated", job: j });
      }
      return { reverted, kept: [], archive_removed: true, archive_note: null, errors: [] };
    },
    setPriority: async () => {},
    history: async () => MOCK_HISTORY,
    historyDiff: async (_job, path, vault) =>
      path.startsWith("01-Cours/Algèbre")
        ? { vault: vault ?? "etude", path, kind: "created", before: null, after: "# Algèbre — chapitre 3\n\n## Définitions\n- Un sous-groupe…", changed_since: false }
        : { vault: vault ?? "etude", path, kind: "modified", before: "# Groupes\n", after: "# Groupes\n\nVoir [[Algèbre — chapitre 3]].\n", changed_since: false },
    openInObsidian: async (_job, _path, _vault) => {},
    undoJob: async () => ({ reverted: 1, reverted_paths: [], conflicts: [], errors: [] }),
    undoHours: async () => ({ reverted: 3, reverted_paths: [], conflicts: [], errors: [] }),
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
    confirmSecretBinding: async () => {},
    removeProvider: async (id, _deleteSecret) => {
      if (!profile.providers.some((x) => x.id === id)) throw new Error(`fournisseur inconnu : ${id}`);
      profile = { ...profile, providers: profile.providers.filter((x) => x.id !== id) };
      disabled.delete(id);
    },
    recoveryStatus: async () => null,
    readRawProfile: async () => b.getProfile(),
    repairProfile: async (toml) => b.saveProfile(toml),
    setPause: async (scope, p) => {
      if ("scope" in scope && scope.scope === "global") paused = p;
      emit({ type: "pause_changed", scope, paused: p });
    },
    getProfile: async () => 'version = 1\n\n[[vaults]]\nid = "etude"\npath = "~/Obsidian/ULBVault"\ndefault = true\n\n[[vaults]]\nid = "perso"\npath = "~/Obsidian/PersonalVault"\n\n[[vaults]]\nid = "dev"\npath = "~/Obsidian/AgentsVault"\n',
    saveProfile: async () => {},
    profileJson: async () => profile,
    saveProfileJson: async (p) => {
      profile = p;
    },
    detectVaults: async (path): Promise<VaultDetection> => {
      const known = (path: string, name: string): VaultCandidate => {
        const already = profile.vaults.find((v) => v.path === path)?.id ?? null;
        return { path, name, suggested_id: already ?? name.toLowerCase().replace(/vault$/, ""), folders: ["00-Inbox", "01-Notes"], already };
      };
      const p = path.trim().replace(/\/$/, "");
      if (p === "~/Obsidian") return { kind: "parent", vaults: ["AgentMemory", "PersonalVault", "ULBVault"].map((n) => known(`~/Obsidian/${n}`, n)) };
      if (p.startsWith("~/Obsidian/")) return { kind: "vault", vault: known(p, p.split("/").pop() ?? p) };
      return { kind: "none", reason: "aucun dossier `.obsidian/` ici ni un niveau plus bas" };
    },
    vaultsHealth: async () => profile.vaults.map((v) => ({ id: v.id, exists: true, obsidian: true, refs: refsOf(profile, v.id) })),
    addVaults: async (list) => {
      for (const n of list) {
        if (profile.vaults.some((v) => v.id === n.id || v.path === n.path)) throw new Error(`« ${n.id} » est déjà enregistré`);
      }
      const added = list.map((n) => mockVault(n.id, n.path, "private", "review", Object.fromEntries(n.folders.map((f) => [f, {}]))));
      profile = { ...profile, vaults: [...profile.vaults, ...added] };
      return profile;
    },
    renameVault: async (old, next) => {
      if (profile.vaults.some((v) => v.id === next)) throw new Error(`l'identifiant « ${next} » est déjà pris`);
      const sw = (x: string | null | undefined) => (x === old ? next : x);
      profile = {
        ...profile,
        default_vault: sw(profile.default_vault),
        vaults: profile.vaults.map((v) => (v.id === old ? { ...v, id: next } : v)),
        watchers: profile.watchers.map((w) => ({ ...w, vault: sw(w.vault) ?? w.vault })),
        routing: { rules: profile.routing.rules.map((r) => ({ ...r, vault: sw(r.vault) ?? undefined })) },
        capture: profile.capture && { ...profile.capture, vault: sw(profile.capture.vault), prefs_vault: sw(profile.capture.prefs_vault) },
      };
      return profile;
    },
    removeVault: async (id) => {
      const r = refsOf(profile, id);
      const blocking = [...r.watchers.map((w) => `dossier suivi « ${w} »`), ...r.rules.map((x) => `règle « ${x} »`), ...(r.agent_memory ? ["mémoire des agents"] : []), ...(r.preferences ? ["préférences"] : [])];
      if (blocking.length) throw new Error(`« ${id} » est encore utilisé par : ${blocking.join(", ")}`);
      profile = { ...profile, vaults: profile.vaults.filter((v) => v.id !== id), default_vault: profile.default_vault === id ? null : profile.default_vault };
      return profile;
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
      /facture/i.test(name) ? { decision: "route", vault: "perso", folder: "04-Administratif", note_type: null, rule: "facture" } : { decision: "needs_llm", vault: "etude" },
    searchNotes: async (query, vault, limit = 30) => {
      await new Promise((r) => setTimeout(r, 120)); // latence simulée
      return mockSearch(query, vault, limit);
    },
    openNote: async () => {},
    readNote: async (vault, path) => {
      const clean = path.replace(/\.md$/, "");
      const title = clean.split("/").pop() ?? clean;
      return `---\ntitle: "${title}"\ntype: note\ntags: [${vault}, apercu]\n---\n# ${title}\n\nNote de démonstration dans **${vault}** (\`${clean}.md\`).\n\n> [!info] Aperçu en lecture seule\n> Utilise le bouton **Ouvrir dans Obsidian** pour éditer directement dans ton coffre.\n`;
    },
    clipUrl: async (url, vault) => ({
      id: `clip-${Date.now()}`,
      kind: "ingest",
      state: "queued",
      stage: "detect",
      vault: vault ?? "perso",
      pipeline: "default",
      source: { name: `${url.replace(/^https?:\/\//, "").slice(0, 32)}.html`, sha256: "demo", path: null, origin: { kind: "drop" } },
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      attempts: 0,
      priority: 0,
      est_tokens: 0,
      acked_at: null,
      last_error: null,
    }),
    backupVaults: async (vault) => [
      { vault: vault ?? "perso", files: 2, committed: true, skipped_no_repo: false, pushed: null, error: null },
    ],
    reindexNotes: async () => MOCK_NOTE_COUNT,
    cortexGraph: async () => ({ vaults: [], nodes: [], edges: [], total_notes: 0, truncated: false, ambiguous_links: 0, unresolved_links: 0 }),
    questionnaire: async () => questions,
    finishOnboarding: async () => null,
    scanVaultPath: async (path) => {
      const p = path.trim().replace(/[\\/]+$/, "");
      const name = p.split(/[\\/]/).pop() ?? p;
      const vault = (n: string) => ({ name: n, path: `${p}/${n}`, notes_estimate: null as number | null });
      const base = { path: p, vaults: [], truncated: false, message: null };
      if (!p) return { ...base, kind: "invalid", message: "Indique un dossier." };
      if (/nouveau|new/i.test(name)) return { ...base, kind: "missing" };
      if (["Cours", "Perso", "Travail", "Main", "ULBVault", "PersonalVault", "AgentsVault"].includes(name)) return { ...base, kind: "vault", vaults: [{ name, path: p, notes_estimate: 128 }] };
      if (/obsidian/i.test(p)) return { ...base, kind: "parent", vaults: [vault("Cours"), vault("Perso"), vault("Travail")].map((v, i) => ({ ...v, notes_estimate: [128, 42, 76][i] })) };
      return { ...base, kind: "empty" };
    },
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

function mockVault(
  id: string,
  path: string,
  sensitivity: VaultCfg["sensitivity"],
  policy: VaultCfg["policy"],
  folders: VaultCfg["folders"],
  extra: Partial<VaultCfg> = {},
): VaultCfg {
  return { id, path, archive_dir: "99-Archives", inbox_dir: "00-Inbox", sensitivity, policy, auto_threshold: 0.8, git_snapshot: false, gardened: true, folders, ...extra };
}

const MOCK_HISTORY: HistoryEntry[] = [
  {
    job_id: "h1",
    source_name: "algebre-ch3.pdf",
    state: "applied",
    updated_at: "2026-11-25T18:02:00Z",
    vault_name: "ULBVault",
    vault_id: "etude",
    last_error: null,
    files: [
      { vault: "etude", vault_name: "ULBVault", path: "01-Cours/Algèbre — chapitre 3.md", kind: "created", reverted: false },
      { vault: "etude", vault_name: "ULBVault", path: "01-Cours/Groupes.md", kind: "modified", reverted: false },
    ],
  },
  {
    job_id: "h2",
    source_name: "facture-edf.pdf",
    state: "applied",
    updated_at: "2026-11-24T09:15:00Z",
    vault_name: "PersonalVault",
    vault_id: "perso",
    last_error: null,
    files: [{ vault: "perso", vault_name: "PersonalVault", path: "04-Admin/Facture EDF.md", kind: "created", reverted: true }],
  },
];
