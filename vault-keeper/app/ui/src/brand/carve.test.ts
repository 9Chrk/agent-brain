import { describe, expect, it } from "vitest";
import { CARVE_PAD, carveFrame, carvePhases, rockThickness, silhouetteDistance } from "./carve";
import { diamondFrame } from "./diamond";

const ink = (lines: string[]) => lines.join("").replace(/\s/g, "").length;
const pad = (lines: string[], cols: number) => {
  const blank = " ".repeat(cols + 2 * CARVE_PAD.x);
  const side = " ".repeat(CARVE_PAD.x);
  return [...Array(CARVE_PAD.y).fill(blank), ...lines.map((l) => side + l + side), ...Array(CARVE_PAD.y).fill(blank)];
};

describe("taille du diamant", () => {
  const C = 46, R = 17;

  it("phases ordonnées et bornées", () => {
    expect(carvePhases(0)).toEqual({ rock: 0, cut: 0, gem: 0 });
    expect(carvePhases(1)).toEqual({ rock: 1, cut: 1, gem: 1 });
    const mid = carvePhases(0.25);
    expect(mid.rock).toBe(1);
    expect(mid.cut).toBeGreaterThan(0);
    expect(mid.gem).toBe(0);
  });

  it("distance à la silhouette : nulle dedans, croît vers l'extérieur", () => {
    expect(silhouetteDistance(0, 0.3, C, R)).toBe(0);
    expect(silhouetteDistance(0, -0.1, C, R)).toBeGreaterThan(0);
    expect(silhouetteDistance(0.9, 0.9, C, R)).toBeGreaterThan(silhouetteDistance(0.3, 0.9, C, R));
  });

  it("calques de taille fixe à chaque instant", () => {
    for (const p of [0, 0.1, 0.3, 0.6, 0.9, 1]) {
      const f = carveFrame(C, R, p, p * 2);
      for (const layer of [f.rock, f.gem]) {
        expect(layer).toHaveLength(R + 2 * CARVE_PAD.y);
        for (const l of layer) expect(l).toHaveLength(C + 2 * CARVE_PAD.x);
      }
    }
  });

  it("vide au départ, gangue puis coupe, diamant exact à la fin", () => {
    const f0 = carveFrame(C, R, 0, 0);
    expect(ink(f0.rock) + ink(f0.gem)).toBe(0);
    const rough = carveFrame(C, R, 0.2, 0);
    expect(ink(rough.rock)).toBeGreaterThan(300); // la pierre brute recouvre le diamant
    const end = carveFrame(C, R, 1, 0.7);
    expect(ink(end.rock)).toBe(0);
    expect(end.gem).toEqual(pad(diamondFrame(C, R, 1, 0.7), C));
  });

  it("la gangue diminue pendant la coupe, avec des étincelles sur le front", () => {
    const a = carveFrame(C, R, 0.3, 0), b = carveFrame(C, R, 0.6, 0);
    expect(ink(b.rock)).toBeLessThan(ink(a.rock));
    expect(a.gem.join("")).toMatch(/[*+'·]/);
  });

  it("calques disjoints (jamais deux glyphes sur une case)", () => {
    const f = carveFrame(C, R, 0.45, 1.3);
    f.rock.forEach((l, r) => [...l].forEach((ch, c) => ch !== " " && expect(f.gem[r][c]).toBe(" ")));
  });

  it("déterministe", () => {
    expect(carveFrame(C, R, 0.5, 1)).toEqual(carveFrame(C, R, 0.5, 1));
  });
});

describe("gangue", () => {
  it("épaisseur bornée et continue autour du diamant", () => {
    for (let a = -Math.PI; a < Math.PI; a += 0.05) {
      const t = rockThickness(a);
      expect(t).toBeGreaterThanOrEqual(0.9);
      expect(t).toBeLessThanOrEqual(4.3);
      expect(Math.abs(rockThickness(a + 0.001) - t)).toBeLessThan(0.05);
    }
    expect(rockThickness(0)).toBeCloseTo(rockThickness(2 * Math.PI));
  });
});
