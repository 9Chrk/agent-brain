import { describe, expect, it } from "vitest";
import type { PresetDiff, PresetInfo } from "../../ipc/api";
import { canAdd, countLabel, isEmptyDiff, keptLabel, previewHeadline, resultHeadline, ruleLine } from "./presetsModel";

const diff = (p: Partial<PresetDiff> = {}): PresetDiff => ({ id: "dev", name: "Mémoire de dev", added_folders: [], kept_folders: [], added_rules: [], skipped_rules: 0, ...p });
const info = (p: Partial<PresetInfo> = {}): PresetInfo => ({ id: "dev", name: "Mémoire de dev", summary: "s", audience: "a", folders: 5, rules: 1, applied: false, ...p });

describe("règles préfaites", () => {
  it("accorde les compteurs", () => {
    expect(countLabel({ folders: 1, rules: 1 })).toBe("1 dossier · 1 règle");
    expect(countLabel({ folders: 5, rules: 3 })).toBe("5 dossiers · 3 règles");
  });
  it("décrit une règle et son action", () => {
    expect(ruleLine({ pattern: "(cours)", folder: "01-Cours", write_action: "split" })).toBe("(cours) → 01-Cours · découpe en fiches");
    expect(ruleLine({ pattern: "x", folder: null, write_action: null })).toBe("x");
    expect(ruleLine({ pattern: "x", folder: "A", write_action: "inconnue" })).toBe("x → A · inconnue");
  });
  it("résume l'aperçu et le résultat", () => {
    const d = diff({ added_folders: ["A", "B"], added_rules: [{ pattern: "p", folder: "A", write_action: null }] });
    expect(previewHeadline(d)).toBe("Va ajouter 2 dossiers et 1 règle. Tes réglages actuels ne changent pas.");
    expect(resultHeadline(d)).toBe("2 dossiers ajoutés · 1 règle ajoutée");
    expect(isEmptyDiff(diff())).toBe(true);
    expect(previewHeadline(diff())).toMatch(/rien à ajouter/);
    expect(resultHeadline(diff())).toMatch(/rien n'a changé/);
  });
  it("dit ce qui est gardé", () => {
    expect(keptLabel(diff({ kept_folders: ["A"], skipped_rules: 2 }))).toBe("1 dossier déjà là · 2 règles déjà là");
    expect(keptLabel(diff())).toBe("");
  });
  it("refuse l'ajout si déjà appliqué ou si des changements ne sont pas enregistrés", () => {
    expect(canAdd(info(), false)).toBe(true);
    expect(canAdd(info(), true)).toBe(false);
    expect(canAdd(info({ applied: true }), false)).toBe(false);
  });
});
