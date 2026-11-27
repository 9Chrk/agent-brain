import { describe, expect, it } from "vitest";
import { MASK_FEATHER, buildMask, distToRect, maskAt, normalizeRects, sameRects } from "./mask";

const panel = { x0: 100, y0: 100, x1: 300, y1: 200 };

describe("masque de lisibilité", () => {
  it("distance à un rectangle", () => {
    expect(distToRect(150, 150, panel)).toBe(0);
    expect(distToRect(310, 150, panel)).toBe(10);
    expect(distToRect(303, 204, panel)).toBe(5);
  });

  it("éteint sous le contenu, rampe douce autour, plein dans les marges", () => {
    expect(maskAt(150, 150, [panel])).toBe(0);
    const near = maskAt(300 + MASK_FEATHER / 4, 150, [panel]);
    const mid = maskAt(300 + MASK_FEATHER / 2, 150, [panel]);
    expect(near).toBeGreaterThan(0);
    expect(near).toBeLessThan(mid);
    expect(maskAt(300 + MASK_FEATHER + 1, 150, [panel])).toBe(1);
    expect(maskAt(900, 900, [])).toBe(1);
  });

  it("plusieurs zones : le minimum l'emporte", () => {
    const other = { x0: 306, y0: 100, x1: 400, y1: 200 };
    expect(maskAt(305, 150, [panel, other])).toBeLessThan(maskAt(305, 150, [panel]));
  });

  it("grille par case, réutilise le tampon", () => {
    const m = buildMask(10, 4, 50, 50, [{ x0: 0, y0: 0, x1: 100, y1: 100 }], 20);
    expect(m.length).toBe(40);
    expect(m[0]).toBe(0); // case (0,0), centre (25,25)
    expect(m[3 * 10 + 9]).toBe(1); // coin opposé
    expect(buildMask(10, 4, 50, 50, [], 20, m)).toBe(m);
  });

  it("normalise (arrondi, bornes, vides, doublons) et compare", () => {
    const r = normalizeRects([{ x0: -5, y0: 10.4, x1: 50.6, y1: 20 }, { x0: 0, y0: 10, x1: 51, y1: 20 }, { x0: 5, y0: 5, x1: 5, y1: 9 }, { x0: 0, y0: 0, x1: 2000, y1: 10 }], 1000, 800);
    expect(r).toEqual([{ x0: 0, y0: 10, x1: 51, y1: 20 }, { x0: 0, y0: 0, x1: 1000, y1: 10 }]);
    expect(sameRects(r, r.map((x) => ({ ...x })))).toBe(true);
    expect(sameRects(r, r.slice(1))).toBe(false);
  });
});
