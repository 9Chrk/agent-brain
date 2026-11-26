import { describe, expect, it } from "vitest";
import { diamondCells, diamondFrame, diamondShade, LOGO_TIERS, logoGrid } from "./diamond";

const edges = (line: string) => {
  const first = line.search(/\S/);
  const last = line.length - 1 - [...line].reverse().join("").search(/\S/);
  return [first, last];
};

describe("diamant ASCII", () => {
  it("silhouette : couronne large, pointe en bas, trou de serrure", () => {
    expect(diamondShade(0, 0.3)).toBeGreaterThan(0); // centre de la ceinture
    expect(diamondShade(0.95, 0.3)).toBeGreaterThan(0); // la ceinture est la plus large
    expect(diamondShade(0.95, 0.05)).toBe(-1); // la table est étroite
    expect(diamondShade(0.5, 0.95)).toBe(-1); // le pavillon se referme
    expect(diamondShade(0, 0.47)).toBe(-2); // trou de serrure
  });

  it("le logo se forme : vide au départ, complet à la fin, déterministe", () => {
    const start = diamondFrame(40, 16, 0, 0).join("");
    const end = diamondFrame(40, 16, 1, 0);
    expect(start.trim()).toBe("");
    expect(end.join("").replace(/\s/g, "").length).toBeGreaterThan(200);
    expect(diamondFrame(40, 16, 1, 0)).toEqual(end);
  });

  // Régression : écran « C'est prêt » (44 × 21 dans une section en text-align: center).
  // Les lignes étaient rognées à droite, donc recentrées une à une → diamant tordu.
  it.each([
    [44, 21],
    [30, 15],
    [46, 17],
    [31, 16],
    [19, 10],
  ])("%i × %i : lignes de largeur fixe et contour symétrique", (cols, rows) => {
    const frame = diamondFrame(cols, rows, 1, 0);
    expect(frame).toHaveLength(rows);
    for (const line of frame) expect(line).toHaveLength(cols);
    // même centrées ligne par ligne, toutes les lignes gardent la même position
    const centered = frame.map((l) => " ".repeat(Math.floor((cols - l.length) / 2)) + l);
    expect(centered).toEqual(frame);
    for (const line of frame) {
      if (!line.trim()) continue;
      const [first, last] = edges(line);
      expect(first).toBe(cols - 1 - last);
    }
  });

  it("une seule ligne de ceinture, quelle que soit la parité", () => {
    for (const rows of [10, 15, 16, 21]) {
      const girdles = diamondFrame(31, rows, 1, 0).filter((l) => /^\s*=+\s*$/.test(l));
      expect(girdles).toHaveLength(1);
    }
  });

  it("la pointe est fermée (une colonne centrale → « V »)", () => {
    const frame = diamondFrame(31, 16, 1, 0);
    expect(frame.filter((l) => l.trim()).at(-1)?.trim()).toBe("V");
  });
});

describe("grilles du logo", () => {
  it("paliers : variante dessinée sous 28 px, grilles calculées au-delà", () => {
    expect(logoGrid(16).cols).toBe(5);
    expect(logoGrid(22).cols).toBe(5);
    expect(logoGrid(40).cols).toBe(9);
    expect(logoGrid(84).cols).toBe(19);
    expect(logoGrid(240).cols).toBe(31);
    expect(LOGO_TIERS.at(-1)?.max).toBe(Infinity);
  });

  it("chaque grille est rectangulaire, non vide, avec des teintes 0..1", () => {
    for (const size of [22, 40, 84, 240]) {
      const g = logoGrid(size);
      expect(g.cells).toHaveLength(g.rows);
      for (const row of g.cells) expect(row).toHaveLength(g.cols);
      const ink = g.cells.flat().filter((c) => c.ch !== " ");
      expect(ink.length).toBeGreaterThan(g.cols);
      for (const c of ink) {
        expect(c.shade).toBeGreaterThan(0);
        expect(c.shade).toBeLessThanOrEqual(1);
      }
    }
  });

  it("pré-calcul : la même grille est réutilisée", () => {
    expect(logoGrid(22)).toBe(logoGrid(24));
    expect(logoGrid(100)).toBe(logoGrid(84));
  });

  it("grille statique = image finale sans « alien »", () => {
    const text = diamondCells(19, 10).map((r) => r.map((c) => c.ch).join(""));
    expect(text.join("")).not.toMatch(/[◇◆◈∴∵⋄×⁘⁙⌖※]/);
  });
});
