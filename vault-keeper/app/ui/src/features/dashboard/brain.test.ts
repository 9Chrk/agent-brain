import { describe, expect, it } from "vitest";
import { glyphFor, inBrain, jobNode, layout, lineCells, makeBrain, nodeGlow, snapshot, sparkLevel, sparks, strokeGlyph } from "./brain";

describe("silhouette", () => {
  it("contient le centre, le cervelet et le tronc, pas les coins", () => {
    expect(inBrain(0, -0.2)).toBe(true);
    expect(inBrain(0.56, 0.5)).toBe(true);
    expect(inBrain(0.24, 0.85)).toBe(true);
    for (const [x, y] of [[-0.98, -0.98], [0.98, -0.98], [-0.95, 0.95], [0.98, 0.95]]) expect(inBrain(x, y)).toBe(false);
  });
  it("le dessous de l'avant est creux (pas d'ellipse pleine)", () => {
    expect(inBrain(-0.75, 0.6)).toBe(false);
  });
});

describe("graphe", () => {
  const g = makeBrain(96, 7);
  it("est déterministe pour une graine donnée", () => {
    expect(makeBrain(96, 7)).toEqual(g);
    expect(makeBrain(96, 8).nodes[0]).not.toEqual(g.nodes[0]);
  });
  it("place beaucoup de nœuds, tous dans la silhouette", () => {
    expect(g.nodes.length).toBeGreaterThan(70);
    for (const n of g.nodes) expect(inBrain(n.x, n.y)).toBe(true);
  });
  it("relie chaque nœud, sans doublon ni boucle", () => {
    const keys = g.edges.map(([a, b]) => `${a}-${b}`);
    expect(new Set(keys).size).toBe(keys.length);
    for (const [a, b] of g.edges) expect(a).toBeLessThan(b);
    g.adj.forEach((ns) => expect(ns.length).toBeGreaterThan(0));
  });
});

describe("traits ASCII", () => {
  it("choisit le glyphe selon la pente", () => {
    expect(strokeGlyph(5, 0)).toBe("-");
    expect(strokeGlyph(0, 5)).toBe("|");
    expect(strokeGlyph(5, 5)).toBe("\\");
    expect(strokeGlyph(5, -5)).toBe("/");
    expect(strokeGlyph(-5, 5)).toBe("/");
  });
  it("trace un segment continu sans ses extrémités", () => {
    const cells = lineCells(0, 0, 6, 0);
    expect(cells.map((c) => c.c)).toEqual([1, 2, 3, 4, 5]);
    expect(cells.every((c) => c.ch === "-")).toBe(true);
    expect(lineCells(0, 0, 1, 0)).toEqual([]);
    const diag = lineCells(0, 0, 4, 4);
    for (let i = 1; i < diag.length; i++) expect(Math.max(Math.abs(diag[i].c - diag[i - 1].c), Math.abs(diag[i].r - diag[i - 1].r))).toBe(1);
  });
  it("tient le cerveau dans la grille", () => {
    const g = makeBrain(80, 3);
    const { cells, edges, outline, sulci } = layout(g, 90, 30);
    expect(outline.length).toBeGreaterThan(40);
    for (const p of [...cells, ...edges.flat(), ...outline, ...sulci]) {
      expect(p.c).toBeGreaterThanOrEqual(0);
      expect(p.c).toBeLessThan(90);
      expect(p.r).toBeGreaterThanOrEqual(0);
      expect(p.r).toBeLessThan(30);
    }
  });
});

describe("pulsation et activations", () => {
  const n = { x: 0, y: 0, phase: 0, speed: 1, weight: 0.5 };
  it("reste dans [0, 1] et monte quand le nœud est activé", () => {
    for (let t = 0; t < 10; t += 0.37) {
      const v = nodeGlow(n, t);
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThanOrEqual(1);
    }
    expect(nodeGlow(n, 0, 0.5)).toBeGreaterThan(nodeGlow(n, 0));
    expect(glyphFor(0)).toBe("·");
    expect(glyphFor(1)).toBe("✦");
  });
  it("attribue un nœud stable à chaque job", () => {
    expect(jobNode("abc", 50)).toBe(jobNode("abc", 50));
    expect(jobNode("abc", 50)).toBeLessThan(50);
  });
  it("détecte étape franchie, application et échec, pas l'existant", () => {
    const prev = snapshot([
      { id: "a", state: "running", stage: "convert" },
      { id: "b", state: "running", stage: "plan" },
      { id: "c", state: "running", stage: "distill" },
      { id: "d", state: "applied", stage: "garden" },
    ]);
    const out = sparks(prev, [
      { id: "a", state: "running", stage: "redact" },
      { id: "b", state: "applied", stage: "garden" },
      { id: "c", state: "failed", stage: "distill" },
      { id: "d", state: "applied", stage: "garden" },
      { id: "e", state: "queued", stage: "detect" },
      { id: "f", state: "applied", stage: "garden" },
    ]);
    expect(out).toEqual([
      { id: "a", kind: "advance" },
      { id: "b", kind: "applied" },
      { id: "c", kind: "failed" },
      { id: "e", kind: "advance" },
    ]);
  });
  it("l'onde atteint les voisins après un délai puis s'éteint", () => {
    expect(sparkLevel("applied", 0, 0)).toBeGreaterThan(0);
    expect(sparkLevel("applied", 0.1, 1)).toBe(0);
    expect(sparkLevel("applied", 0.6, 1)).toBeGreaterThan(0);
    expect(sparkLevel("advance", 10, 0)).toBe(0);
  });
});
