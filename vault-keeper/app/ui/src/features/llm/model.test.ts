import { describe, expect, it } from "vitest";
import type { LlmDetection, Usage } from "../../ipc/api";
import type { ProviderStatus } from "../../ipc/generated/ProviderStatus";
import { agentCfg, cleanCfg, draftFor, parseAt, sortByPriority, summarize, toHeights, tokenBuckets, uniqueId, validateCfg, withFlavor } from "./model";

const u = (provider: string, at: string, i: number, o: number): Usage => ({
  provider,
  model: "m",
  input_tokens: i,
  output_tokens: o,
  cached_tokens: 0,
  cost_estimate: 0,
  measured: true,
  job_id: null,
  at,
  latency_ms: 1,
});

const NOW = Date.parse("2025-03-01T12:00:30Z");

describe("parseAt", () => {
  it("accepte les décalages sans deux-points", () => {
    expect(parseAt("2025-03-01T13:00:00+0100")).toBe(Date.parse("2025-03-01T12:00:00Z"));
  });
  it("NaN si illisible", () => {
    expect(Number.isNaN(parseAt("hier"))).toBe(true);
  });
});

describe("tokenBuckets", () => {
  it("range par minute, la dernière case = minute courante", () => {
    const b = tokenBuckets(
      [u("a", "2025-03-01T12:00:10Z", 10, 5), u("a", "2025-03-01T11:58:40Z", 1, 1), u("b", "2025-03-01T12:00:00Z", 99, 0), u("a", "2025-03-01T11:00:00Z", 7, 7), u("a", "x", 3, 3)],
      "a",
      NOW,
    );
    expect(b).toHaveLength(30);
    expect(b[29]).toBe(15);
    expect(b[28]).toBe(2);
    expect(b.reduce((s, x) => s + x, 0)).toBe(17);
  });
  it("ignore le futur", () => {
    expect(tokenBuckets([u("a", "2025-03-01T12:05:00Z", 1, 1)], "a", NOW).every((x) => x === 0)).toBe(true);
  });
});

describe("toHeights", () => {
  it("normalise sur le max, barres non vides visibles", () => {
    expect(toHeights([0, 1, 100])).toEqual([0, 0.08, 1]);
    expect(toHeights([0, 0])).toEqual([0, 0]);
  });
});

const ps = (id: string, priority: number, extra: Partial<ProviderStatus> = {}): ProviderStatus => ({
  id,
  kind: "api",
  model: "",
  paused: false,
  enabled: true,
  priority,
  has_key: true,
  key_error: null,
  key_needs_confirm: false,
  tokens_today: 100,
  cost_today: 0.5,
  tokens_month: 0,
  cost_month: 0,
  calls_today: 2,
  ...extra,
});

describe("sortByPriority / summarize", () => {
  it("trie par priorité puis id", () => {
    expect(sortByPriority([ps("z", 100), ps("b", 10), ps("a", 100)]).map((p) => p.id)).toEqual(["b", "a", "z"]);
  });
  it("compte les actifs (activés et non en pause)", () => {
    const s = summarize([ps("a", 1), ps("b", 2, { enabled: false }), ps("c", 3, { paused: true })]);
    expect(s).toEqual({ active: 1, total: 3, tokens: 300, cost: 1.5, calls: 6 });
  });
});

describe("uniqueId", () => {
  it("suffixe si pris et nettoie", () => {
    expect(uniqueId("ollama", [])).toBe("ollama");
    expect(uniqueId("ollama", ["ollama", "ollama-2"])).toBe("ollama-3");
    expect(uniqueId("qwen3:4b", [])).toBe("qwen3-4b");
    expect(uniqueId("::", [])).toBe("modele");
  });
});

const DET: LlmDetection = {
  ollama: { base_url: "http://127.0.0.1:11434", reachable: true, models: ["qwen3:4b", "llama3"], error: null },
  agents: [{ name: "qwen", adapter: "qwen-code", path: "/opt/bin/qwen" }],
};

describe("draftFor", () => {
  it("local : préremplit le premier modèle installé", () => {
    const d = draftFor("local", DET, ["ollama"]);
    expect(d).toMatchObject({ id: "ollama-2", kind: "local", flavor: "ollama", base_url: "http://127.0.0.1:11434", model_fast: "qwen3:4b" });
  });
  it("local : Ollama injoignable → pas de modèle", () => {
    const d = draftFor("local", { ...DET, ollama: { ...DET.ollama, reachable: false, models: [] } }, []);
    expect(d.model_fast).toBeUndefined();
  });
  it("agent : prend le premier CLI détecté", () => {
    expect(draftFor("agent", DET, [])).toMatchObject({ id: "qwen-cli", command: "/opt/bin/qwen", adapter: "qwen-code" });
  });
  it("agent : sans détection → claude", () => {
    expect(draftFor("agent", null, [])).toMatchObject({ command: "claude", adapter: "claude-code" });
  });
  it("agent : adaptateur inconnu → générique", () => {
    expect(agentCfg("foo", "bar", undefined, []).adapter).toBe("generic");
  });
  it("api : anthropic par défaut, sans base_url", () => {
    const d = draftFor("api", DET, ["anthropic"]);
    expect(d).toMatchObject({ id: "anthropic-2", flavor: "anthropic", kind: "api" });
    expect(d.base_url).toBeUndefined();
    expect(withFlavor(d, "groq", []).id).toBe("groq");
  });
});

describe("validateCfg / cleanCfg", () => {
  const api = { id: "x", kind: "api" as const, timeout_s: 1 };
  it("refuse id invalide ou pris", () => {
    expect(validateCfg({ ...api, id: "a b" }, [])).toMatch(/Identifiant/);
    expect(validateCfg(api, ["x"])).toMatch(/existe/);
  });
  it("HTTPS obligatoire pour l'API", () => {
    // adresses de boucle locale : seul le schéma compte ici (aucun hôte distant dans l'UI)
    expect(validateCfg({ ...api, base_url: "http://127.0.0.1:8080" }, [])).toMatch(/HTTPS/);
    expect(validateCfg({ ...api, base_url: "https://127.0.0.1:8443" }, [])).toBeNull();
    expect(validateCfg(api, [])).toBeNull();
  });
  it("agent sans commande refusé", () => {
    expect(validateCfg({ id: "a", kind: "agent", timeout_s: 1 }, [])).toMatch(/Commande/);
  });
  it("retire les chaînes vides", () => {
    expect(cleanCfg({ ...api, base_url: " ", model_fast: " m " })).toEqual({ ...api, model_fast: "m" });
  });
});
