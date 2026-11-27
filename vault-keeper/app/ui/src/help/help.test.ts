import { describe, expect, it } from "vitest";
import { PAGES } from "../nav";
import { EMPTY } from "./empty";
import { GLOSSARY } from "./glossary";

const sources = import.meta.glob("../**/*.tsx", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

function used(re: RegExp): { file: string; key: string }[] {
  const out: { file: string; key: string }[] = [];
  for (const [file, src] of Object.entries(sources)) for (const m of src.matchAll(re)) out.push({ file, key: m[1] });
  return out;
}

describe("glossaire", () => {
  it("définitions non vides, courtes", () => {
    for (const [k, e] of Object.entries(GLOSSARY)) {
      expect(e.label.trim(), k).not.toBe("");
      expect(e.text.trim().length, k).toBeGreaterThan(20);
      expect(e.text.length, k).toBeLessThan(330);
    }
  });
  it("les termes de base sont là", () => {
    for (const k of ["coffre", "pipeline", "revue", "sensibilite", "budget", "routage", "thermique"]) expect(GLOSSARY[k], k).toBeDefined();
  });
  it("chaque terme utilisé dans le code existe", () => {
    const uses = [...used(/<Help\s+term="([^"]+)"/g), ...used(/<Panel\b[^>]*?\bhelp="([^"]+)"/gs)];
    expect(uses.length).toBeGreaterThanOrEqual(8);
    for (const u of uses) expect(GLOSSARY[u.key], `${u.key} (${u.file})`).toBeDefined();
  });
  it("aucun terme du glossaire inutilisé (hors visite)", () => {
    const keys = new Set([...used(/<Help\s+term="([^"]+)"/g), ...used(/<Panel\b[^>]*?\bhelp="([^"]+)"/gs)].map((u) => u.key));
    const unused = Object.keys(GLOSSARY).filter((k) => !keys.has(k));
    expect(unused).toEqual([]);
  });
});

describe("états vides", () => {
  it("textes complets, pages existantes", () => {
    for (const [k, e] of Object.entries(EMPTY)) {
      expect(e.title.trim(), k).not.toBe("");
      expect(e.why.trim(), k).not.toBe("");
      if (e.action) expect(PAGES.some((p) => p.id === e.action!.to), k).toBe(true);
    }
  });
  it("chaque kind utilisé existe", () => {
    for (const u of used(/<Empty\s+kind="([^"]+)"/g)) expect(EMPTY[u.key], u.key).toBeDefined();
  });
});
