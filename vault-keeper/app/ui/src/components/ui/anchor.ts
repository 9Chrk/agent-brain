// Positionnement ancré (info-bulles, listes déroulantes) : logique PURE, testée sans DOM.
// Coordonnées « viewport » (position: fixed), comme getBoundingClientRect.

export interface Box {
  top: number;
  left: number;
  width: number;
  height: number;
}
export interface Size {
  width: number;
  height: number;
}
export type Side = "top" | "bottom" | "left" | "right";
export interface Placed {
  top: number;
  left: number;
  side: Side;
}

const MARGIN = 8; // distance minimale aux bords de la fenêtre

const OPPOSITE: Record<Side, Side> = { top: "bottom", bottom: "top", left: "right", right: "left" };

function fits(side: Side, a: Box, s: Size, vp: Size, gap: number): boolean {
  switch (side) {
    case "top":
      return a.top - gap - s.height >= MARGIN;
    case "bottom":
      return a.top + a.height + gap + s.height <= vp.height - MARGIN;
    case "left":
      return a.left - gap - s.width >= MARGIN;
    case "right":
      return a.left + a.width + gap + s.width <= vp.width - MARGIN;
  }
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, Math.max(lo, hi)));

/**
 * Place une surface de taille `s` contre l'ancre `a`. Côté préféré, sinon le côté opposé s'il
 * tient, sinon le côté préféré quand même ; puis recentrage borné dans la fenêtre.
 * `align: "start"` aligne le bord gauche (listes déroulantes), `"center"` centre (info-bulles).
 */
export function place(a: Box, s: Size, vp: Size, side: Side = "top", gap = 6, align: "center" | "start" = "center"): Placed {
  const chosen = fits(side, a, s, vp, gap) ? side : fits(OPPOSITE[side], a, s, vp, gap) ? OPPOSITE[side] : side;
  let top: number;
  let left: number;
  if (chosen === "top" || chosen === "bottom") {
    top = chosen === "top" ? a.top - gap - s.height : a.top + a.height + gap;
    left = align === "start" ? a.left : a.left + a.width / 2 - s.width / 2;
    left = clamp(left, MARGIN, vp.width - MARGIN - s.width);
  } else {
    left = chosen === "left" ? a.left - gap - s.width : a.left + a.width + gap;
    top = align === "start" ? a.top : a.top + a.height / 2 - s.height / 2;
    top = clamp(top, MARGIN, vp.height - MARGIN - s.height);
  }
  return { top: Math.round(top), left: Math.round(left), side: chosen };
}
