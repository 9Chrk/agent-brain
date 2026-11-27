import { describe, expect, it } from "vitest";
import { PAGES } from "../../nav";
import { HOWTO_STEPS } from "./steps";

describe("contenu « Comment ça marche »", () => {
  it("une dizaine d'étapes, ids uniques, textes remplis", () => {
    expect(HOWTO_STEPS.length).toBeGreaterThanOrEqual(9);
    expect(new Set(HOWTO_STEPS.map((s) => s.id)).size).toBe(HOWTO_STEPS.length);
    for (const s of HOWTO_STEPS) {
      expect(s.title.trim(), s.id).not.toBe("");
      expect(s.body.trim().length, s.id).toBeGreaterThan(30);
      expect(s.glyph, s.id).not.toBe("");
      expect(s.where.length, s.id).toBeGreaterThan(0);
    }
  });
  it("chaque lien « où le voir » pointe une page existante", () => {
    for (const s of HOWTO_STEPS) for (const w of s.where) expect(PAGES.some((p) => p.id === w.page), `${s.id} → ${w.page}`).toBe(true);
  });
});
