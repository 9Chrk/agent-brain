import { describe, expect, it } from "vitest";
import { place } from "./anchor";

const VP = { width: 1000, height: 800 };
const TIP = { width: 120, height: 30 };

describe("place (positionnement ancré)", () => {
  it("au-dessus et centré quand la place suffit", () => {
    const p = place({ top: 400, left: 440, width: 120, height: 20 }, TIP, VP, "top", 6);
    expect(p).toEqual({ top: 364, left: 440, side: "top" });
  });

  it("bascule en dessous quand l'ancre touche le haut de la fenêtre", () => {
    const p = place({ top: 10, left: 440, width: 120, height: 20 }, TIP, VP, "top", 6);
    expect(p.side).toBe("bottom");
    expect(p.top).toBe(36);
  });

  it("reste dans la fenêtre près des bords gauche et droit (jamais coincée à 0,0)", () => {
    expect(place({ top: 400, left: 0, width: 20, height: 20 }, TIP, VP).left).toBe(8);
    expect(place({ top: 400, left: 990, width: 10, height: 20 }, TIP, VP).left).toBe(1000 - 8 - 120);
  });

  it("alignement « start » pour les listes déroulantes", () => {
    const p = place({ top: 100, left: 300, width: 200, height: 30 }, { width: 200, height: 160 }, VP, "bottom", 4, "start");
    expect(p).toEqual({ top: 134, left: 300, side: "bottom" });
  });

  it("liste trop haute en bas d'écran : ouverte au-dessus", () => {
    const p = place({ top: 700, left: 300, width: 200, height: 30 }, { width: 200, height: 240 }, VP, "bottom", 4, "start");
    expect(p.side).toBe("top");
    expect(p.top).toBe(700 - 4 - 240);
  });

  it("côtés gauche / droit", () => {
    const p = place({ top: 400, left: 960, width: 30, height: 20 }, TIP, VP, "right", 6);
    expect(p.side).toBe("left");
    expect(p.left).toBe(960 - 6 - 120);
  });
});
