// Logique pure de l'écran « Modèles » : agrégats, histogrammes, valeurs par défaut de l'assistant.
// Aucun appel IPC ici : tout est testable sans backend (voir model.test.ts).
import type { LlmDetection, ProviderCfg, Usage } from "../../ipc/api";
import type { ProviderStatus } from "../../ipc/generated/ProviderStatus";

export type Kind = ProviderCfg["kind"];

export const KIND_LABEL: Record<Kind, string> = { api: "API", local: "Local", agent: "Agent CLI" };

export const API_FLAVORS = [
  { id: "anthropic", label: "Anthropic" },
  { id: "openai", label: "OpenAI" },
  { id: "mistral", label: "Mistral" },
  { id: "groq", label: "Groq" },
  { id: "openrouter", label: "OpenRouter" },
] as const;

export const LOCAL_FLAVORS = [
  { id: "ollama", label: "Ollama" },
  { id: "openai", label: "OpenAI-compatible (LM Studio, llama.cpp)" },
] as const;

export const ADAPTERS = [
  { id: "claude-code", label: "Claude Code", command: "claude" },
  { id: "codex", label: "Codex", command: "codex" },
  { id: "gemini", label: "Gemini CLI", command: "gemini" },
  { id: "qwen-code", label: "Qwen Code", command: "qwen" },
  { id: "generic", label: "Générique (stdin → JSON)", command: "" },
] as const;

export const OLLAMA_URL = "http://127.0.0.1:11434";
export const LMSTUDIO_URL = "http://127.0.0.1:1234/v1";
export const ID_PATTERN = /^[A-Za-z0-9_-]+$/;

/** Horodatage du cœur (`2025-01-01T10:00:00+0100` ou RFC 3339) → ms epoch (NaN si illisible). */
export function parseAt(at: string): number {
  return new Date(at.replace(/([+-]\d{2})(\d{2})$/, "$1:$2")).getTime();
}

/** Tokens par minute du fournisseur `id` sur les `n` dernières minutes (index n-1 = minute courante). */
export function tokenBuckets(usage: Usage[], id: string, now: number, n = 30): number[] {
  const buckets = new Array<number>(n).fill(0);
  for (const u of usage) {
    if (u.provider !== id) continue;
    const t = parseAt(u.at);
    if (Number.isNaN(t)) continue;
    const age = Math.floor((now - t) / 60000);
    if (age >= 0 && age < n) buckets[n - 1 - age] += u.input_tokens + u.output_tokens;
  }
  return buckets;
}

/** Normalise en hauteurs 0..1 (barre vide = 0 ; une barre non vide fait au moins 0,08 pour rester visible). */
export function toHeights(buckets: number[]): number[] {
  const max = Math.max(0, ...buckets);
  if (max <= 0) return buckets.map(() => 0);
  return buckets.map((v) => (v <= 0 ? 0 : Math.max(0.08, v / max)));
}

/** Ordre de sélection : priorité croissante, puis identifiant. */
export function sortByPriority<T extends { id: string; priority: number }>(ps: readonly T[]): T[] {
  return [...ps].sort((a, b) => a.priority - b.priority || a.id.localeCompare(b.id));
}

export interface Summary {
  active: number;
  total: number;
  tokens: number;
  cost: number;
  calls: number;
}

export function summarize(ps: readonly ProviderStatus[]): Summary {
  return ps.reduce<Summary>(
    (s, p) => ({
      active: s.active + (p.enabled && !p.paused ? 1 : 0),
      total: s.total + 1,
      tokens: s.tokens + p.tokens_today,
      cost: s.cost + p.cost_today,
      calls: s.calls + p.calls_today,
    }),
    { active: 0, total: 0, tokens: 0, cost: 0, calls: 0 },
  );
}

/** `base` si libre, sinon `base-2`, `base-3`… (caractères hors motif remplacés par `-`). */
export function uniqueId(base: string, taken: readonly string[]): string {
  const clean = base.replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "modele";
  if (!taken.includes(clean)) return clean;
  let i = 2;
  while (taken.includes(`${clean}-${i}`)) i++;
  return `${clean}-${i}`;
}

/** Brouillon de configuration pour un type donné, pré-rempli depuis la détection quand elle existe. */
export function draftFor(kind: Kind, det: LlmDetection | null, taken: readonly string[]): ProviderCfg {
  if (kind === "local") {
    const reachable = !!det?.ollama.reachable;
    return {
      id: uniqueId("ollama", taken),
      kind,
      flavor: "ollama",
      base_url: det?.ollama.base_url || OLLAMA_URL,
      model_fast: reachable ? det!.ollama.models[0] : undefined,
      timeout_s: 120,
    };
  }
  if (kind === "agent") {
    const a = det?.agents[0];
    return a ? agentCfg(a.name, a.adapter, a.path, taken) : agentCfg("claude", "claude-code", undefined, taken);
  }
  return withFlavor({ id: "", kind: "api", timeout_s: 120 }, "anthropic", taken);
}

/** Configuration d'un agent CLI : commande = chemin détecté (ou nom), adaptateur connu sinon générique. */
export function agentCfg(name: string, adapter: string, path: string | undefined, taken: readonly string[]): ProviderCfg {
  const known = ADAPTERS.some((x) => x.id === adapter);
  return {
    id: uniqueId(`${name}-cli`, taken),
    kind: "agent",
    command: path || name,
    adapter: known ? adapter : "generic",
    timeout_s: 300,
  };
}

/** Change la saveur d'un brouillon API et propose un identifiant cohérent. */
export function withFlavor(cfg: ProviderCfg, flavor: string, taken: readonly string[]): ProviderCfg {
  return { ...cfg, flavor, id: uniqueId(flavor, taken) };
}

/** Erreur lisible si la configuration ne peut pas être enregistrée, sinon null. */
export function validateCfg(cfg: ProviderCfg, taken: readonly string[]): string | null {
  if (!ID_PATTERN.test(cfg.id)) return "Identifiant : lettres, chiffres, « - » et « _ » uniquement.";
  if (taken.includes(cfg.id)) return `L'identifiant « ${cfg.id} » existe déjà.`;
  if (cfg.kind === "api" && cfg.base_url && !/^https:\/\//i.test(cfg.base_url)) return "URL de base : HTTPS obligatoire (laisser vide = URL officielle).";
  if (cfg.kind === "local" && !cfg.base_url) return "URL du serveur local requise.";
  if (cfg.kind === "agent" && !cfg.command) return "Commande de l'agent requise.";
  return null;
}

/** Retire les champs vides avant enregistrement (le profil n'aime pas les chaînes vides). */
export function cleanCfg(cfg: ProviderCfg): ProviderCfg {
  const out: ProviderCfg = { ...cfg };
  for (const k of ["flavor", "base_url", "model_fast", "model_smart", "command", "adapter"] as const) {
    const v = out[k];
    if (typeof v === "string" && v.trim() === "") delete out[k];
    else if (typeof v === "string") out[k] = v.trim();
  }
  return out;
}
