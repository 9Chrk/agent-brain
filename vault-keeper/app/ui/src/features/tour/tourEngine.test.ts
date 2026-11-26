import { describe, expect, it } from "vitest";
import { PAGES } from "../../nav";
import { TOUR_STEPS } from "./steps";
import { TOUR_KEY, finish, idle, loadTourStatus, next, placeBubble, prev, saveTourStatus, skip, spotlightRect, start } from "./tourEngine";

describe("contenu", () => {
  it("ids uniques et pages existantes", () => {
    const ids = TOUR_STEPS.map((s) => s.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const s of TOUR_STEPS) if (s.page) expect(PAGES.some((p) => p.id === s.page), s.id).toBe(true);
    expect(TOUR_STEPS.length).toBeGreaterThanOrEqual(8);
  });
});

describe("état", () => {
  it("avance, recule, termine", () => {
    let s = start();
    s = next(s, 3);
    expect(s.index).toBe(1);
    expect(prev(prev(s)).index).toBe(0);
    s = next(next(s, 3), 3);
    expect(s).toEqual({ index: 2, status: "done" });
    expect(next(s, 3)).toBe(s);
  });
  it("passer et terminer ne touchent qu'une visite active", () => {
    expect(skip(start()).status).toBe("skipped");
    expect(finish(start()).status).toBe("done");
    expect(skip(idle()).status).toBe("idle");
  });
});

describe("persistance", () => {
  it("lit et écrit une clé versionnée", () => {
    const m = new Map<string, string>();
    const st = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
    expect(loadTourStatus(st)).toBeNull();
    saveTourStatus("skipped", st);
    expect(m.get(TOUR_KEY)).toBe("skipped");
    expect(loadTourStatus(st)).toBe("skipped");
    m.set(TOUR_KEY, "n'importe quoi");
    expect(loadTourStatus(st)).toBeNull();
  });
  it("tolère un stockage qui lève", () => {
    const bad = {
      getItem: () => {
        throw new Error("x");
      },
      setItem: () => {
        throw new Error("x");
      },
    };
    expect(loadTourStatus(bad)).toBeNull();
    expect(() => saveTourStatus("done", bad)).not.toThrow();
  });
});

describe("géométrie", () => {
  it("projecteur : marge et clamp dans la fenêtre", () => {
    expect(spotlightRect({ x: 100, y: 100, w: 50, h: 40 }, 8, 800, 600)).toEqual({ x: 92, y: 92, w: 66, h: 56 });
    expect(spotlightRect({ x: 0, y: 0, w: 50, h: 40 }, 8, 800, 600)).toEqual({ x: 0, y: 0, w: 58, h: 48 });
    expect(spotlightRect({ x: 780, y: 580, w: 50, h: 40 }, 8, 800, 600)).toEqual({ x: 772, y: 572, w: 28, h: 28 });
  });
  it("bulle : côté préféré s'il y a la place, sinon le plus dégagé", () => {
    const b = { w: 300, h: 150 };
    const t = { x: 100, y: 100, w: 200, h: 50 };
    expect(placeBubble(t, b, 1000, 800, "bottom").side).toBe("bottom");
    expect(placeBubble(t, b, 1000, 800, "top").side).not.toBe("top"); // pas la place en haut
    expect(placeBubble({ x: 100, y: 700, w: 200, h: 50 }, b, 1000, 800, "bottom").side).not.toBe("bottom");
  });
  it("bulle : toujours dans la fenêtre ; centrée sans cible ou sans place", () => {
    const c = placeBubble(null, { w: 300, h: 100 }, 1000, 600);
    expect(c).toEqual({ side: "center", x: 350, y: 250 });
    const p = placeBubble({ x: 900, y: 10, w: 90, h: 30 }, { w: 300, h: 100 }, 1000, 600, "bottom");
    expect(p.x + 300).toBeLessThanOrEqual(1000);
    expect(placeBubble({ x: 0, y: 0, w: 400, h: 300 }, { w: 380, h: 280 }, 400, 300).side).toBe("center");
  });
});
