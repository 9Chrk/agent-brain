// Génération déterministe de l'état de démo (coffres, notes, tâches, historique, usage, audit, profil).
import type { EgressRecord, HistoryEntry, Job, JobState, ProfileJson, Usage, VaultCfg, WritePlan } from "../api";
import type { Stage } from "../generated/Stage";
import type { WriteOp } from "../generated/WriteOp";
import { COURSES, courseBody, courseDocs, failureFor, longError, persoSeeds, reviewNoteBody, seedBody, travailSeeds, type Course, type Seed } from "./text";
import { chance, fakeSha, hashStr, hex, int, mulberry32, pick, shuffle, weighted, type Rng } from "./rng";
import type { ScenarioChoice, ScenarioSpec } from "./scenarios";

export interface DemoNote {
  vault: string;
  path: string;
  title: string;
  tags: string[];
  body: string;
  /** Titres ciblés par les `[[liens]]` (certains n'existent pas : liens cassés). */
  links: string[];
  /** Champs obligatoires absents du frontmatter. */
  missing: string[];
  mtime: number;
}

export interface JobMeta {
  vault: string;
  docName: string;
  chapter: string;
  course: Course | null;
  /** Chemin source d'origine (absolu). */
  path: string | null;
}

export interface World {
  spec: ScenarioSpec;
  choice: ScenarioChoice;
  now: number;
  profile: ProfileJson;
  notes: DemoNote[];
  jobs: Job[];
  meta: Map<string, JobMeta>;
  history: HistoryEntry[];
  usage: Usage[];
  egress: EgressRecord[];
  plans: Map<string, WritePlan>;
  secrets: Set<string>;
}

const MIN = 60_000;
const iso = (t: number) => new Date(t).toISOString();

const LONG_PHRASE = "Introduction détaillée aux notions fondamentales du chapitre, avec démonstrations complètes, exemples corrigés, remarques de l'assistant et annotations manuscrites de la séance d'exercices";
export const longName = (name: string, n = 120): string => {
  const m = /(\.\w+)$/.exec(name);
  const ext = m ? m[1] : "";
  const stem = name.slice(0, name.length - ext.length);
  return `${stem} — ${LONG_PHRASE} ${LONG_PHRASE}`.slice(0, n - ext.length) + ext;
};
const longTitle = (t: string) => `${t} — ${LONG_PHRASE}`.slice(0, 150);
const DEEP = "Archives/Année académique 2026-2027/Bachelier en sciences informatiques/Première année de bachelier/Premier quadrimestre/Supports de cours et travaux dirigés";

/* ------------------------------ profil ------------------------------ */

function vaultCfg(id: string, path: string, p: Partial<VaultCfg> & Pick<VaultCfg, "folders">): VaultCfg {
  return { id, path, archive_dir: "99-Archives", inbox_dir: "00-Inbox", sensitivity: "private", policy: "review", auto_threshold: 0.8, git_snapshot: false, gardened: true, ...p };
}

export function buildProfile(spec: ScenarioSpec, choice: ScenarioChoice): ProfileJson {
  const L = spec.long;
  const base = L ? "~/Library/Mobile Documents/iCloud~md~obsidian/Documents/ULB — Sciences Informatiques — Bachelier première année/Coffres synchronisés/" : "~/Obsidian/";
  const vaults: VaultCfg[] = choice.noVaults
    ? []
    : [
        vaultCfg("etude", `${base}ULBVault`, {
          policy: "auto",
          desc: L ? `Cours de l'ULB, bachelier en sciences informatiques, première année : ${LONG_PHRASE}` : "Cours ULB — BA1 informatique",
          folders: { "BA1/MATH": { color: "#38bdf8", default_type: "cours" }, "BA1/INFO": { color: "#a78bfa", default_type: "cours" }, "BA1/PHYS": { color: "#34d399", default_type: "cours" }, "00-Inbox": {}, "99-Archives": {} },
        }),
        vaultCfg("perso", `${base}PersonalVault`, {
          llm_policy: "local_only",
          git_snapshot: true,
          desc: "Journal, administratif, lectures, projets perso",
          folders: { "00-Inbox": {}, "01-Journal": { color: "#fbbf24" }, "02-Administratif": { color: "#f87171", sensitivity: "secret", desc: "Factures, contrats, impôts" }, "03-Lectures": {}, "04-Projets perso": { color: "#1f56f9" }, "05-Cuisine": {} },
        }),
        vaultCfg("travail", `${base}TravailVault`, {
          auto_threshold: 0.9,
          git_snapshot: true,
          git_backup: true,
          git_push: false,
          desc: "Projets, réunions, runbooks, clients",
          note_types: { runbook: { required: ["title", "symptome", "cause", "fix"] }, reunion: { required: ["title", "date"] } },
          folders: { "01-Projets": { color: "#1f56f9", default_type: "projet" }, "02-Réunions": { default_type: "reunion" }, "03-Runbooks": { default_type: "runbook" }, "04-Clients": { sensitivity: "secret" } },
        }),
      ];
  const root = L ? "~/Documents/ULB - Sciences Informatiques/BA1/INFO/F103 Algorithmique Q2/Séances de travaux dirigés/Année 2026-2027/Supports" : "~/Documents/ULB - Sciences Informatiques";
  const watchers: ProfileJson["watchers"] = spec.empty
    ? []
    : [
        { id: "ulb", path: root, vault: "etude", pipeline: "cours-pdf", folder: "BA1", sensitivity: "private", include: ["*.pdf", "*.pptx", "*.md"], exclude: [".*", "~$*", "*.tmp"], paused: false },
        { id: "scans", path: "~/Documents/Scans", vault: "perso", pipeline: "ingest-default", policy: "review", sensitivity: "secret", folder: "02-Administratif", include: ["*.pdf", "*.png", "*.jpg"], exclude: [".*"], paused: false },
        { id: "downloads", path: "~/Downloads", vault: "perso", pipeline: "archive-only", include: ["*.pdf"], exclude: [".*", "*.crdownload"], paused: true },
        { id: "reunions", path: "~/Documents/Travail/Comptes rendus", vault: "travail", pipeline: "transcript", include: ["*.txt", "*.md", "*.vtt"], exclude: [".*"], paused: false },
        { id: "slides", path: "~/Documents/ULB - Sciences Informatiques/BA1/INFO/F103 Algorithmique Q2/Slides", vault: "etude", pipeline: "cours-sync", policy: "never_llm", include: ["*"], exclude: [".*"], paused: false },
      ];
  const providers: ProfileJson["providers"] = [
    { id: "ollama", kind: "local", flavor: "ollama", base_url: "http://127.0.0.1:11434", model_fast: "qwen3:4b", model_smart: "qwen2.5:7b", timeout_s: 120, priority: 10 },
    ...(spec.empty
      ? []
      : ([
          { id: "lmstudio", kind: "local", flavor: "openai_compat", base_url: "http://127.0.0.1:1234", model_fast: "llama-3.2-3b-instruct", timeout_s: 90, enabled: false, priority: 15 },
          { id: "anthropic", kind: "api", flavor: "anthropic", model_fast: "claude-haiku-4-5", model_smart: "claude-sonnet-4-5", budget: { monthly_cost: 5, mode: "hard" }, timeout_s: 120, priority: 20 },
          { id: "openai", kind: "api", flavor: "openai", model_fast: "gpt-5-mini", model_smart: "gpt-5", budget: { daily_tokens: 2_000_000, mode: "soft" }, timeout_s: 120, priority: 30 },
          { id: "openrouter", kind: "api", flavor: "openai_compat", base_url: "openrouter.ai/api/v1", model_fast: "meta-llama/llama-3.3-70b-instruct", timeout_s: 90, enabled: false, priority: 50 },
          { id: "claude-code", kind: "agent", command: "claude", adapter: "claude-code", timeout_s: 300, priority: 40 },
        ] as ProfileJson["providers"])),
  ];
  return {
    version: 2,
    default_vault: vaults[0]?.id ?? null,
    vaults,
    watchers,
    providers,
    capture: { enabled: !choice.noVaults, vault: vaults[2]?.id ?? null, prefs_vault: vaults[1]?.id ?? null },
    llm: {
      policy: "local_first",
      routing: { classify: "ollama", distill: spec.empty ? "ollama" : "anthropic", recap: "ollama" },
      local_fallback: true,
      monthly_budget: 5,
      routes: spec.empty
        ? []
        : [
            { name: "cours-maths", when: { kind: "cours", has_math: true }, provider: "anthropic", model: "claude-sonnet-4-5", review: { provider: "ollama", model: "qwen2.5:7b", mode: "review" } },
            { name: "admin-secret", when: { sensitivity: ["secret"], kind: ["admin"] }, provider: "ollama", action: "create" },
          ],
    },
    routing: {
      rules: spec.empty
        ? []
        : [
            { pattern: "facture|mutuelle|bail", on: "name", action: "route", vault: "perso", folder: "02-Administratif" },
            { pattern: "^(Cours|TP)\\d+", on: "name", action: "route", vault: "etude", folder: "BA1" },
            { pattern: "compte[- ]rendu|point hebdo", on: "name", action: "route", vault: "travail", folder: "02-Réunions", note_type: "reunion" },
            { pattern: "\\.(rs|py|ts)$", on: "name", action: "route", vault: "travail", folder: "01-Projets" },
            { pattern: "\\.DS_Store|Thumbs\\.db", on: "name", action: "skip" },
            { pattern: "mot de passe|password|IBAN", on: "content", action: "inbox", vault: "perso" },
          ],
    },
    redact: { extra_patterns: spec.empty ? [] : ["BE\\d{2}( ?\\d{4}){3}", "\\b\\d{2}\\.\\d{2}\\.\\d{2}-\\d{3}\\.\\d{2}\\b"], entropy: true },
    app: { ascii_background: true, updates: false, language: "fr", default_pipeline: "ingest-default", preview_prompts: true, thermal_mode: "balanced" },
  };
}

/* ------------------------------ notes ------------------------------ */

const KINDS = ["Cours", "TP", "Fiche", "Résumé", "Exercices", "Révision"];

interface RawNote {
  vault: string;
  path: string;
  title: string;
  tags: string[];
  course: Course | null;
  chapter: string;
  source: string;
  seed: Seed | null;
}

function rawEtude(i: number, L: boolean): RawNote {
  const course = COURSES[i % COURSES.length];
  const round = Math.floor(i / COURSES.length);
  const chIdx = round % 15;
  const cycle = Math.floor(round / 15);
  const kind = KINDS[cycle % KINDS.length];
  const rep = Math.floor(cycle / KINDS.length);
  const n = chIdx + 1;
  const numbered = kind === "Cours" || kind === "TP";
  const stem = `${kind}${numbered ? n : ""}${rep ? ` (v${rep + 1})` : ""}`;
  const chapter = course.chapters[chIdx];
  const title = `${stem} — ${chapter}`;
  const t = L ? longTitle(title) : title;
  return {
    vault: "etude",
    path: `${course.dir}/${L ? `${DEEP}/` : ""}${t}.md`,
    title: t,
    tags: [...course.tags, chapter.toLowerCase().replace(/[^a-zà-ÿ]+/g, "-").replace(/^-|-$/g, ""), kind.toLowerCase()],
    course,
    chapter,
    source: `${stem.replace(/ \(v\d+\)/, "")}.pdf`,
    seed: null,
  };
}

function rawSeed(vault: string, seeds: Seed[], i: number, L: boolean): RawNote {
  const s = seeds[i % seeds.length];
  const k = Math.floor(i / seeds.length);
  const title0 = k ? `${s.title} (${k + 1})` : s.title;
  const title = L ? longTitle(title0) : title0;
  return { vault, path: `${s.folder}/${L ? `${DEEP}/` : ""}${title}.md`, title, tags: s.tags, course: null, chapter: "", source: "", seed: s };
}

export function buildNotes(spec: ScenarioSpec, vaultIds: string[], r: Rng, now: number): DemoNote[] {
  if (!spec.notes || !vaultIds.length) return [];
  const nEtude = Math.round(spec.notes * 0.57);
  const nPerso = Math.round(spec.notes * 0.24);
  const nTravail = spec.notes - nEtude - nPerso;
  const raws: RawNote[] = [];
  for (let i = 0; i < nEtude; i++) raws.push(rawEtude(i, spec.long));
  const ps = persoSeeds(r);
  const ts = travailSeeds(r);
  for (let i = 0; i < nPerso; i++) raws.push(rawSeed("perso", ps, i, spec.long));
  for (let i = 0; i < nTravail; i++) raws.push(rawSeed("travail", ts, i, spec.long));
  // Quelques notes hors des dossiers configurés (rapport qualité).
  const strays: RawNote[] = [
    { vault: "etude", path: "Brouillons/Plan de révision.md", title: "Plan de révision", tags: [], course: null, chapter: "", source: "", seed: { folder: "Brouillons", title: "Plan de révision", tags: [], text: "Plan de révision de juin, à ranger dans BA1." } },
    { vault: "perso", path: "Divers/Liste de cadeaux.md", title: "Liste de cadeaux", tags: [], course: null, chapter: "", source: "", seed: { folder: "Divers", title: "Liste de cadeaux", tags: [], text: "Idées de cadeaux pour les fêtes." } },
    { vault: "travail", path: "Vrac/Notes téléphone.md", title: "Notes téléphone", tags: [], course: null, chapter: "", source: "", seed: { folder: "Vrac", title: "Notes téléphone", tags: [], text: "Notes prises au téléphone, à trier." } },
  ];
  raws.push(...strays.filter((s) => vaultIds.includes(s.vault)));

  // Graphe de liens : ~9 % d'orphelines, ~3 % de liens cassés.
  const orphan = raws.map(() => chance(r, 0.09));
  const byVault = new Map<string, number[]>();
  raws.forEach((n, i) => {
    if (!orphan[i]) (byVault.get(n.vault) ?? byVault.set(n.vault, []).get(n.vault)!).push(i);
  });
  return raws.map((n, i) => {
    const pool = byVault.get(n.vault) ?? [];
    const links: string[] = [];
    if (!orphan[i] && pool.length > 1) {
      const pos = pool.indexOf(i);
      const k = int(r, 1, 4);
      for (let j = 0; j < k; j++) {
        const t = pool[(pos + (j % 2 ? -1 : 1) * int(r, 1, 18) + pool.length * 4) % pool.length];
        if (t !== i && !links.includes(raws[t].title)) links.push(raws[t].title);
      }
      if (chance(r, 0.03)) links.push(`Brouillon supprimé ${hex(r, 4)}`);
    }
    const body = n.course ? courseBody(r, n.course, n.chapter, n.source, links) : seedBody(n.seed!, links);
    const missing = chance(r, 0.06) ? pick(r, [["tags"], ["type"], ["tags", "source"], ["title"]]) : [];
    return { vault: n.vault, path: n.path, title: n.title, tags: n.tags, body, links, missing, mtime: now - int(r, 1, 120) * 24 * 60 * MIN };
  });
}

/** Note rendue en markdown complet (frontmatter + corps), comme dans le coffre. */
export function renderNote(n: DemoNote): string {
  return `---\ntitle: ${n.title}\ntype: ${n.tags[n.tags.length - 1] ?? "note"}\ntags: [${n.tags.join(", ")}]\n---\n${n.body}\n`;
}

/* ------------------------------ tâches ------------------------------ */

export const PIPE_STAGES: Stage[] = ["detect", "convert", "archive", "redact", "classify", "route", "distill", "plan", "review", "apply", "garden"];

interface Doc {
  name: string;
  path: string;
  chapter: string;
  course: Course | null;
  vault: string;
}

const PERSO_DOCS = ["facture-edf-nov-2026.pdf", "Scan 2026-11-12.png", "Contrat bail Ixelles.pdf", "Mutuelle - remboursement dentiste.pdf", "attestation-assurance-habitation.pdf", "releve-stib-2026.pdf", "recette-carbonade.md", "ordonnance.jpg", "memo-vocal-idee-flashcards.m4a", "avis-imposition-2025.pdf"];
const TRAVAIL_DOCS = ["compte-rendu-point-hebdo.md", "spec-vault-keeper-v2.docx", "roadmap-q1.pptx", "devis-atelier-dupont.pdf", "transcript-reunion-12-11.vtt", "main.rs", "export-budget-llm.csv", "notes-retro-sprint.txt"];

function docPools(): Record<string, Doc[]> {
  const etude = COURSES.flatMap((c) => courseDocs(c).map((d) => ({ name: d.name, path: d.path, chapter: d.chapter, course: c, vault: "etude" })));
  // F114 Cours1 et Cours10 sont réservés aux échecs « canoniques ».
  const filtered = etude.filter((d) => !(d.course?.dir.includes("F114") && (d.name === "Cours1.pdf" || d.name === "Cours10.pdf")));
  return {
    etude: filtered,
    perso: PERSO_DOCS.map((n) => ({ name: n, path: `/Users/Jawad/Documents/Scans/${n}`, chapter: n.replace(/\.\w+$/, ""), course: null, vault: "perso" })),
    travail: TRAVAIL_DOCS.map((n) => ({ name: n, path: `/Users/Jawad/Documents/Travail/${n}`, chapter: n.replace(/\.\w+$/, ""), course: null, vault: "travail" })),
  };
}

const AGE_MIN: Record<JobState, [number, number]> = {
  running: [0, 6],
  needs_review: [2, 180],
  queued: [1, 2600],
  paused: [20, 300],
  waiting_budget: [30, 240],
  failed: [4, 500],
  applied: [8, 700],
  skipped: [10, 700],
  cancelled: [60, 4000],
};

const STAGE_FOR: Record<JobState, Stage[]> = {
  queued: ["detect", "detect", "detect", "detect", "convert", "classify", "distill"],
  running: ["detect", "convert", "archive", "redact", "classify", "route", "distill", "distill", "plan", "apply", "garden"],
  paused: ["convert", "classify", "distill"],
  waiting_budget: ["distill", "plan"],
  needs_review: ["review"],
  applied: ["garden", "garden", "apply"],
  failed: ["convert", "distill"],
  cancelled: ["detect", "convert", "distill"],
  skipped: ["detect", "route"],
};

const SKIP_REASONS = ["règle « \\.DS_Store|Thumbs\\.db »", "doublon : même empreinte que la tâche déjà appliquée", "type de fichier non pris en charge (.m4a)", "règle « \\.png$ » : image sans texte exploitable", "coffre cible en pause", "fichier vide (0 octet)"];
const CANCEL_REASONS = [null, "annulé par l'utilisateur", "purgé"];

/** Noms de la rafale d'échecs (scénario `avalanche`), du plus récent au plus ancien. */
export const BURST_NAMES = [...Array.from({ length: 15 }, (_, i) => `Cours${i + 1}.pdf`), "TP8.pdf", "Séance_4_tp_3.pdf"];

/** Transforme les premiers jobs en échec en rafale d'échecs consécutifs, les plus récents de la liste. */
function applyBurst(jobs: Job[], meta: Map<string, JobMeta>, now: number): void {
  const f114 = COURSES[0];
  const base = "/Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2";
  // Aucune tâche (en cours ou autre) ne doit être plus récente que la rafale (< 30 s).
  for (const j of jobs) if (j.state !== "failed" && Date.parse(j.updated_at) > now - 60_000) j.updated_at = iso(now - 60_000 - (hashStr(j.id) % 300_000));
  const failed = jobs.filter((j) => j.state === "failed");
  BURST_NAMES.forEach((name, i) => {
    const j = failed[i];
    if (!j) return;
    const path = `${base}/${name}`;
    // « PDF illisible » pour Cours10 / TP8 / Séance, sinon l'erreur tesseract/Leptonica (messages réels).
    const f = failureFor(() => (name === "Cours10.pdf" || name === "TP8.pdf" || name.startsWith("Séance") ? 0.2 : 0), name, path, "etude");
    j.kind = "ingest";
    j.source = { origin: { kind: "watcher", id: "ulb" }, path, name, sha256: fakeSha(`${path}#burst`) };
    j.vault = "etude";
    j.pipeline = "cours-pdf";
    j.stage = f.stage as Stage;
    j.attempts = 1 + (i % 3);
    j.last_error = f.error;
    // Plus récents que les tâches en cours (0 à 6 min) : de 1 s à ~15 s, du plus récent au plus ancien.
    j.updated_at = iso(now - (1 + i) * 900);
    j.created_at = iso(now - (1 + i) * 900 - 60_000);
    meta.set(j.id, { vault: "etude", docName: name, chapter: f114.chapters[i % f114.chapters.length], course: f114, path });
  });
}

export function buildJobs(spec: ScenarioSpec, r: Rng, now: number): { jobs: Job[]; meta: Map<string, JobMeta> } {
  const jobs: Job[] = [];
  const meta = new Map<string, JobMeta>();
  if (spec.empty) return { jobs, meta };
  const pools = docPools();
  const counters: Record<string, number> = { etude: 0, perso: 0, travail: 0 };
  const states: JobState[] = [];
  (Object.keys(spec.jobs) as JobState[]).forEach((s) => states.push(...Array<JobState>(spec.jobs[s]).fill(s)));
  const order = shuffle(r, states);
  const f114 = COURSES[0];
  const specials: Doc[] = [
    { name: "Cours1.pdf", path: "/Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours1.pdf", chapter: f114.chapters[0], course: f114, vault: "etude" },
    { name: "Cours10.pdf", path: "/Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours10.pdf", chapter: f114.chapters[9], course: f114, vault: "etude" },
  ];
  let specialIdx = 0;
  const pendingStates: JobState[] = ["queued", "running", "paused", "waiting_budget"];

  order.forEach((state, n) => {
    const special = state === "failed" && specialIdx < specials.length ? specials[specialIdx++] : null;
    const vaultId = special ? "etude" : weighted(r, ["etude", "perso", "travail"], [80, 12, 8]);
    const pool = pools[vaultId];
    let doc: Doc;
    let cycle = 0;
    if (special) doc = special;
    else {
      const c = counters[vaultId]++;
      doc = pool[c % pool.length];
      cycle = Math.floor(c / pool.length);
    }
    const kindRoll = r();
    const kind: Job["kind"] = special ? "ingest" : kindRoll < 0.04 ? "text" : kindRoll < 0.06 ? "garden" : "ingest";
    let name = cycle ? doc.name.replace(/(\.\w+)$/, ` (${cycle + 1})$1`) : doc.name;
    let path: string | null = doc.path.replace(doc.name, name);
    let origin: Job["source"]["origin"];
    if (kind === "garden") {
      name = `Jardinage du coffre ${vaultId}`;
      path = null;
      origin = { kind: "cli" };
    } else if (kind === "text") {
      name = `Notes rapides — séance ${n % 12}`;
      path = null;
      origin = { kind: "drop" };
    } else if (vaultId === "etude") origin = weighted<Job["source"]["origin"]>(r, [{ kind: "watcher", id: "ulb" }, { kind: "drop" }, { kind: "cli" }], [70, 25, 5]);
    else if (vaultId === "perso") origin = weighted<Job["source"]["origin"]>(r, [{ kind: "watcher", id: "scans" }, { kind: "drop" }], [60, 40]);
    else origin = weighted<Job["source"]["origin"]>(r, [{ kind: "watcher", id: "reunions" }, { kind: "hook" }, { kind: "drop" }], [50, 30, 20]);
    if (spec.long && path) {
      name = longName(name);
      path = `${path.slice(0, path.lastIndexOf("/"))}/${DEEP}/${DEEP}/${name}`;
    }
    const sha = fakeSha(`${path ?? name}#${n}`);
    const id = hex(r, 16);
    const [a0, a1] = AGE_MIN[state];
    const age = a0 + r() * (a1 - a0);
    const updated = now - age * MIN;
    const created = updated - (state === "queued" ? 0 : int(r, 1, 90) * MIN);
    let lastError: string | null = null;
    let stage = pick(r, STAGE_FOR[state]);
    let attempts = 0;
    if (state === "failed") {
      const f = special ? (doc.name === "Cours1.pdf" ? failureFor(() => 0, doc.name, doc.path, vaultId) : failureFor(() => 0.2, doc.name, doc.path, vaultId)) : failureFor(r, doc.name, doc.path, vaultId);
      lastError = f.error;
      stage = f.stage as Stage;
      attempts = int(r, 1, 5);
      if (spec.long) lastError = longError(f.error.slice(0, 160));
    } else if (state === "skipped") lastError = pick(r, SKIP_REASONS);
    else if (state === "cancelled") lastError = pick(r, CANCEL_REASONS);
    else if (state === "waiting_budget") lastError = "budget « anthropic » atteint : la tâche reprend dès que le plafond est relevé ou au prochain cycle";
    else if (state === "queued" && chance(r, 0.08)) attempts = int(r, 1, 2);
    else if (state === "applied") attempts = 1;
    else if (state === "running") attempts = chance(r, 0.15) ? 1 : 0;
    const known = state !== "queued" || stage !== "detect" || chance(r, 0.4);
    const job: Job = {
      id,
      kind,
      source: { origin, path, name, sha256: sha },
      state,
      stage,
      attempts,
      priority: chance(r, 0.12) ? int(r, 1, 5) : 0,
      est_tokens: Math.round(2000 * Math.exp(r() * 3.1)),
      vault: known ? vaultId : null,
      pipeline: vaultId === "etude" ? weighted(r, ["cours-pdf", "cours-sync", "ingest-default"], [70, 20, 10]) : vaultId === "travail" && origin.kind === "hook" ? "capture" : vaultId === "travail" && origin.kind === "watcher" ? "transcript" : "ingest-default",
      last_error: lastError,
      created_at: iso(created),
      updated_at: iso(updated),
      acked_at: null,
    };
    jobs.push(job);
    meta.set(id, { vault: vaultId, docName: name, chapter: doc.chapter, course: doc.course, path });
  });

  if (spec.burst) applyBurst(jobs, meta, now);

  // ≈ 15 M de tokens en attente au total (file + en cours + pause + budget).
  const target = 15_000_000 * (jobs.filter((j) => pendingStates.includes(j.state)).length / 1006);
  const cur = jobs.filter((j) => pendingStates.includes(j.state)).reduce((s, j) => s + j.est_tokens, 0);
  const k = cur > 0 ? target / cur : 1;
  jobs.forEach((j) => (j.est_tokens = Math.max(800, Math.round(j.est_tokens * (pendingStates.includes(j.state) ? k : 1)))));
  return { jobs, meta };
}

/* ------------------------------ plans d'écriture ------------------------------ */

const FRONT = (title: string, type: string, tags: string[], source: string): [string, string][] => [
  ["title", title],
  ["type", type],
  ["tags", `[${tags.join(", ")}]`],
  ["source", source],
  ["created", "2026-11-26"],
];

export function planFor(w: World, job: Job): WritePlan {
  const cached = w.plans.get(job.id);
  if (cached) return cached;
  const r = mulberry32(hashStr(job.id));
  const m = w.meta.get(job.id);
  const vault = job.vault ?? m?.vault ?? "etude";
  const stem = job.source.name.replace(/\.\w+$/, "").replace(/ \(\d+\)$/, "");
  const course = m?.course ?? null;
  const confidence = job.state === "needs_review" ? Math.round((0.45 + r() * 0.5) * 100) / 100 : Math.round((0.8 + r() * 0.19) * 100) / 100;
  const sameVault = w.notes.filter((n) => n.vault === vault && (!course || n.path.startsWith(course.dir)));
  const target = sameVault.length ? sameVault[Math.floor(r() * sameVault.length)] : null;
  const ops: WriteOp[] = [];
  const base: [string, string | null][] = [];
  let rationale: string;
  if (confidence < 0.6) {
    const path = `00-Inbox/${stem}.md`;
    ops.push({ op: "move_to_inbox", path, reason: `confiance ${confidence.toFixed(2).replace(".", ",")} inférieure au seuil du coffre ; classement manuel recommandé` });
    base.push([path, null]);
    rationale = "Document ambigu : plusieurs destinations plausibles, la note est placée dans l'inbox pour tri manuel.";
  } else if (course) {
    const chapter = m?.chapter ?? course.chapters[0];
    const title = `${stem} — ${chapter}`;
    const path = `${course.dir}/${title}.md`;
    ops.push({ op: "create_note", path, frontmatter: FRONT(title, "cours", course.tags, job.source.name), body: reviewNoteBody(r, course, chapter, job.source.name) });
    base.push([path, null]);
    if (target && chance(r, 0.8)) {
      ops.push({ op: "add_link", from: path, to: target.path, label: target.title });
      base.push([target.path, fakeSha(target.path)]);
    }
    if (target && chance(r, 0.5)) {
      ops.push({ op: "append_section", path: target.path, heading: `Compléments (${job.source.name})`, body: `Voir aussi [[${title}]] pour les définitions reformulées et un exemple corrigé.` });
      if (!base.some((b) => b[0] === target.path)) base.push([target.path, fakeSha(target.path)]);
    }
    ops.push({ op: "append_bullet", path: `${course.dir}/Index.md`, section: "Cours", bullet: `[[${title}]]` });
    base.push([`${course.dir}/Index.md`, fakeSha(`${course.dir}/Index.md`)]);
    rationale = `Cours de ${course.name.toLowerCase()} (${chapter.toLowerCase()}) ; rattaché au dossier ${course.dir} selon la règle « ^(Cours|TP)\\d+ ».`;
  } else {
    const folder = vault === "perso" ? "02-Administratif" : vault === "travail" ? "02-Réunions" : "00-Inbox";
    const title = stem.replace(/[-_]/g, " ");
    const path = `${folder}/${title}.md`;
    ops.push({ op: "create_note", path, frontmatter: FRONT(title, vault === "perso" ? "admin" : "reunion", [vault === "perso" ? "admin" : "reunion"], job.source.name), body: `# ${title}\n\n## Résumé\nDocument « ${job.source.name} » synthétisé automatiquement.\n\n## Points clés\n- Échéance et montants repris du document.\n- Pièce jointe archivée dans 99-Archives.\n` });
    base.push([path, null]);
    rationale = "Document administratif ou de travail classé selon les règles de routage du profil.";
  }
  const prov = (provider: string, model: string, i: number, o: number, cost: number): Usage => ({ provider, model, input_tokens: i, output_tokens: o, cached_tokens: Math.round(i * 0.2), cost_estimate: cost, measured: true, job_id: job.id, at: job.updated_at, latency_ms: int(r, 900, 9000) });
  const plan: WritePlan = {
    job_id: job.id,
    vault,
    ops,
    confidence,
    rationale,
    provider_usage: [prov("ollama", "qwen3:4b", int(r, 800, 6000), int(r, 80, 400), 0), prov("anthropic", "claude-sonnet-4-5", int(r, 3000, 24000), int(r, 400, 2400), Math.round(r() * 5 + 1) / 100)],
    base,
  };
  w.plans.set(job.id, plan);
  return plan;
}

export function opPath(op: WriteOp): string {
  return op.op === "add_link" ? op.from : op.path;
}

export function opKind(op: WriteOp): "created" | "modified" | "moved" {
  return op.op === "create_note" ? "created" : op.op === "move_to_inbox" ? "moved" : "modified";
}

export const renderFront = (fm: [string, string][], body: string): string => `---\n${fm.map(([k, v]) => `${k}: ${v}`).join("\n")}\n---\n${body}\n`;

/** Contenu d'une note existante avant écriture (note du corpus ou squelette). */
export function existingContent(w: World, vault: string, path: string): string {
  const n = w.notes.find((x) => x.vault === vault && x.path === path);
  return n ? renderNote(n) : `# ${path.split("/").pop()?.replace(/\.md$/, "")}\n\n## Cours\n- [[Cours2 — Limites de suites]]\n`;
}

export function applyOp(before: string | null, op: WriteOp): string {
  switch (op.op) {
    case "create_note":
      return renderFront(op.frontmatter, op.body);
    case "append_section":
      return `${(before ?? "").trimEnd()}\n\n## ${op.heading}\n${op.body}\n`;
    case "append_bullet": {
      const b = (before ?? "").trimEnd();
      return b.includes(`## ${op.section}`) ? b.replace(new RegExp(`(## ${op.section}\\n(?:- .*\\n?)*)`), `$1- ${op.bullet}\n`) + "\n" : `${b}\n\n## ${op.section}\n- ${op.bullet}\n`;
    }
    case "add_link":
      return `${(before ?? "").trimEnd()}\n\nVoir aussi [[${op.label}]]\n`;
    case "move_to_inbox":
      return `---\nstatut: à trier\nmotif: ${op.reason}\n---\n${before ?? "(contenu converti du document)"}\n`;
  }
}

/* ------------------------------ historique ------------------------------ */

export function historyEntryFor(w: World, job: Job, plan: WritePlan, r: Rng): HistoryEntry {
  const v = w.profile.vaults.find((x) => x.id === plan.vault);
  const vaultName = v ? (v.path.split("/").pop() ?? v.id) : plan.vault;
  const seen = new Set<string>();
  const files: HistoryEntry["files"] = [];
  for (const op of plan.ops) {
    const p = opPath(op);
    if (seen.has(p)) continue;
    seen.add(p);
    files.push({ vault: plan.vault, vault_name: vaultName, path: p, kind: opKind(op), reverted: chance(r, 0.05) });
  }
  return { job_id: job.id, source_name: job.source.name, state: "applied", updated_at: job.updated_at, vault_id: plan.vault, vault_name: vaultName, last_error: null, files };
}

export function buildHistory(w: World): HistoryEntry[] {
  const r = mulberry32(777);
  return w.jobs
    .filter((j) => j.state === "applied")
    .sort((a, b) => (a.updated_at < b.updated_at ? 1 : -1))
    .map((j) => historyEntryFor(w, j, planFor(w, j), r));
}

/* ------------------------------ usage et audit ------------------------------ */

const MODELS: Record<string, [string, number, number]> = {
  // [modèle, $ / token entrant, $ / token sortant]
  ollama: ["qwen3:4b", 0, 0],
  anthropic: ["claude-sonnet-4-5", 3e-6, 15e-6],
  openai: ["gpt-5-mini", 0.25e-6, 2e-6],
  "claude-code": ["claude-sonnet-4-5", 3e-6, 15e-6],
};

export function buildUsage(spec: ScenarioSpec, jobs: Job[], r: Rng, now: number): Usage[] {
  if (!spec.usage) return [];
  const ids = jobs.filter((j) => j.state === "applied" || j.state === "needs_review" || j.state === "running").map((j) => j.id);
  const out: Usage[] = [];
  const span = 45 * 24 * 60 * MIN;
  for (let i = 0; i < spec.usage; i++) {
    const provider = weighted(r, ["ollama", "anthropic", "openai", "claude-code"], [52, 30, 12, 6]);
    const [model, cin, cout] = MODELS[provider];
    const input = Math.round(800 * Math.exp(r() * 3.4));
    const output = Math.round(input * (0.06 + r() * 0.15));
    const small = provider === "anthropic" && chance(r, 0.4);
    out.push({
      provider,
      model: small ? "claude-haiku-4-5" : model,
      input_tokens: input,
      output_tokens: output,
      cached_tokens: chance(r, 0.4) ? Math.round(input * 0.3) : 0,
      cost_estimate: (small ? 0.33 : 1) * (input * cin + output * cout),
      measured: provider !== "claude-code",
      job_id: ids.length && chance(r, 0.85) ? pick(r, ids) : null,
      at: iso(now - (i / spec.usage) * span - int(r, 0, 30) * MIN),
      latency_ms: provider === "ollama" ? int(r, 1200, 14000) : int(r, 600, 7000),
    });
  }
  // Le mois en cours remplit ≈ 78 % du budget d'Anthropic (100 % en scénario d'erreurs).
  const month = iso(now).slice(0, 7);
  const cur = out.filter((u) => u.provider === "anthropic" && u.at.startsWith(month)).reduce((s, u) => s + u.cost_estimate, 0);
  if (cur > 0) {
    const k = (spec.errors ? 5 : 3.9) / cur;
    out.forEach((u) => u.provider === "anthropic" && (u.cost_estimate *= k));
  }
  return out;
}

const HOSTS: Record<string, string> = { anthropic: "api.anthropic.com", openai: "api.openai.com" };

export function buildEgress(spec: ScenarioSpec, r: Rng, now: number): EgressRecord[] {
  const out: EgressRecord[] = [];
  const deniedHosts: [string, string, string][] = [
    ["openrouter", "openrouter.ai", "hôte absent de la liste autorisée (allow-list)"],
    ["anthropic", "api.anthropic.com", "politique du coffre « perso » : local_only"],
    ["openai", "api.openai.com", "sensibilité « secret » : envoi cloud interdit"],
    ["mistral", "api.mistral.ai", "fournisseur inconnu du profil"],
  ];
  for (let i = 0; i < spec.egress; i++) {
    const denied = chance(r, spec.errors ? 0.55 : 0.07);
    const at = iso(now - (i * (28 * 24 * 60 * MIN)) / Math.max(spec.egress, 1) - int(r, 0, 20) * MIN);
    if (denied) {
      const [provider, host, reason] = pick(r, deniedHosts);
      out.push({ at, provider, host, bytes_out: 0, bytes_in: 0, tokens: 0, payload_sha256: fakeSha(`d${i}`), allowed: false, reason });
    } else {
      const provider = pick(r, ["anthropic", "anthropic", "openai"]);
      const bo = int(r, 2_000, 90_000);
      out.push({ at, provider, host: HOSTS[provider], bytes_out: bo, bytes_in: Math.round(bo * (0.1 + r() * 0.3)), tokens: Math.round(bo / 4), payload_sha256: fakeSha(`e${i}`), allowed: true, reason: "ok" });
    }
  }
  return out;
}

/* ------------------------------ monde complet ------------------------------ */

export function buildWorld(spec: ScenarioSpec, choice: ScenarioChoice): World {
  const now = Date.now();
  const r = mulberry32(20261126 + hashStr(spec.id));
  const profile = buildProfile(spec, choice);
  const notes = buildNotes(spec, profile.vaults.map((v) => v.id), r, now);
  const { jobs, meta } = buildJobs(spec, r, now);
  const w: World = { spec, choice, now, profile, notes, jobs, meta, history: [], usage: [], egress: [], plans: new Map(), secrets: new Set(spec.empty ? [] : spec.errors ? ["anthropic"] : ["anthropic", "claude-code"]) };
  w.history = buildHistory(w);
  w.usage = buildUsage(spec, jobs, r, now);
  w.egress = buildEgress(spec, r, now);
  return w;
}
