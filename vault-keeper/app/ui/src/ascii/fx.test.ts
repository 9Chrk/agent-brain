import { describe, expect, it } from "vitest";
import { EMPTY_FX, TRAIL_LIFE, fxActive, fxAt, pruneRipples, pushTrail, type Fx } from "./fx";

const fx = (p: Partial<Fx>): Fx => ({ ...EMPTY_FX, w: 1000, h: 600, ...p });
// fxAt ajoute parfois un scintillement alien rare ; on choisit une ligne/temps neutres
const at = (x: number, y: number, t: number, f: Fx) => fxAt(x, y, 3, 2, t, f);

describe("effets ASCII", () => {
  it("rien sans effet", () => {
    expect(at(100, 100, 1, fx({})).v).toBe(0);
  });

  it("sillage : vif près du curseur, s'élargit en V puis s'efface", () => {
    const trail = [{ x: 500, y: 300, t: 1 }];
    const near = at(500 + 10, 300, 1.05, fx({ trail }));
    const far = at(500 + 300, 300, 1.05, fx({ trail }));
    expect(near.v).toBeGreaterThan(0.1);
    expect(far.v).toBeLessThan(0.01);
    // plus tard, l'onde s'est élargie : un point plus loin s'allume
    expect(at(560, 300, 1.6, fx({ trail })).v).toBeGreaterThan(at(560, 300, 1.05, fx({ trail })).v);
    expect(at(510, 300, 1 + TRAIL_LIFE + 0.1, fx({ trail })).v).toBe(0);
  });

  it("onde de clic qui s'étend", () => {
    const ripples = [{ x: 0, y: 0, t: 0, kind: "click" as const }];
    expect(at(260, 0, 0.5, fx({ ripples })).v).toBeGreaterThan(at(60, 0, 0.5, fx({ ripples })).v);
  });

  it("éclosion en losange : plus loin en x qu'en y", () => {
    const ripples = [{ x: 500, y: 300, t: 0, kind: "bloom" as const }];
    const f = fx({ ripples });
    // rayon L1 à t=0.5 : 215 → x ≈ 269, y ≈ 143
    expect(at(500 + 269, 300, 0.5, f).v).toBeGreaterThan(0.35);
    expect(at(500, 300 + 143, 0.5, f).v).toBeGreaterThan(0.35);
    expect(at(500 + 143, 300, 0.5, f).v).toBeLessThan(0.1);
  });

  it("aura autour du rectangle survolé, faible à l'intérieur", () => {
    const focus = { x0: 100, y0: 100, x1: 200, y1: 140, t: 0 };
    const edge = at(205, 120, 1, fx({ focus }));
    const inside = at(150, 120, 1, fx({ focus }));
    expect(edge.v).toBeGreaterThan(inside.v);
    expect(edge.e).toBeGreaterThan(0.3);
  });

  it("balayage de navigation traverse l'écran", () => {
    const f = fx({ sweepAt: 0 });
    expect(at(80, 50, 0.08, f).v).toBeGreaterThan(at(900, 50, 0.08, f).v);
    expect(at(900, 50, 0.65, f).v).toBeGreaterThan(at(80, 50, 0.65, f).v);
  });

  it("sortie précoce : même résultat qu'un calcul complet, objet réutilisé sans allocation", () => {
    const f = fx({ ripples: [{ x: 300, y: 300, t: 0, kind: "click" }, { x: 600, y: 200, t: 0.2, kind: "drop" }, { x: 200, y: 400, t: 0.1, kind: "error" }] });
    const out = { v: 0, e: 0, alien: false };
    expect(fxAt(900, 580, 3, 2, 0.4, f, out)).toBe(out);
    // loin de tout anneau : rien (rejeté avant tout exp)
    expect(fxAt(5, 5, 3, 2, 0.05, f, out).v).toBe(0);
    // sur l'anneau du clic (R = 0,3 × 520 = 156) : allumé
    expect(fxAt(300 + 156, 300, 3, 2, 0.3, f, out).v).toBeGreaterThan(0.3);
  });

  it("effets plus fins : gain global < 1", () => {
    const trail = [{ x: 500, y: 300, t: 1 }];
    expect(at(510, 300, 1.05, fx({ trail })).v).toBeLessThan(0.6);
  });

  it("tampons bornés et purge", () => {
    let tr = pushTrail([], 0, 0, 0);
    for (let i = 1; i < 200; i++) tr = pushTrail(tr, i * 10, 0, i * 0.001);
    expect(tr.length).toBeLessThanOrEqual(48);
    expect(pushTrail(tr, 5000, 0, 100).length).toBe(1);
    expect(pruneRipples([{ x: 0, y: 0, t: 0, kind: "click" }], 5)).toEqual([]);
    expect(fxActive(fx({}), 10)).toBe(false);
    expect(fxActive(fx({ stream: 1 }), 10)).toBe(true);
  });
});
