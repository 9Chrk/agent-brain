import { describe, expect, it } from "vitest";
import { DECODE_GLYPHS, decodeFrame, settleAt } from "./scramble";

describe("titre qui se décode", () => {
  it("intact à la fin, brouillé au début, espaces et ponctuation en place", () => {
    const text = "Coffres · Réglages";
    expect(decodeFrame(text, 1, 7)).toBe(text);
    const start = decodeFrame(text, 0, 7);
    expect(Array.from(start)).toHaveLength(Array.from(text).length);
    expect(start[7]).toBe(" ");
    expect(start[8]).toBe("·");
    expect(Array.from(start).filter((c) => DECODE_GLYPHS.includes(c)).length).toBeGreaterThan(10);
  });

  it("se fixe globalement de gauche à droite, toutes les lettres avant la fin", () => {
    const n = 20;
    const at = Array.from({ length: n }, (_, i) => settleAt(i, n, 3));
    expect(at.every((x) => x >= 0 && x < 1)).toBe(true);
    expect(at[n - 1]).toBeGreaterThan(at[0]);
  });

  it("déterministe pour un même instant", () => {
    expect(decodeFrame("Accueil", 0.3, 5)).toBe(decodeFrame("Accueil", 0.3, 5));
  });
});
