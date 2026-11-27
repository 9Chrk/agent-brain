// Moteur pur de la visite guidée : état, persistance, géométrie. Aucun accès au DOM ici (testé en vitest).
export type TourStatus = "idle" | "active" | "done" | "skipped";
export interface TourState {
  index: number;
  status: TourStatus;
}
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export type Side = "top" | "bottom" | "left" | "right" | "center";

export const TOUR_KEY = "vk.tour.v1";

export const idle = (): TourState => ({ index: 0, status: "idle" });
export const start = (): TourState => ({ index: 0, status: "active" });
export const next = (s: TourState, total: number): TourState =>
  s.status !== "active" ? s : s.index >= total - 1 ? { index: s.index, status: "done" } : { index: s.index + 1, status: "active" };
export const prev = (s: TourState): TourState => (s.status !== "active" ? s : { ...s, index: Math.max(0, s.index - 1) });
export const skip = (s: TourState): TourState => (s.status === "active" ? { ...s, status: "skipped" } : s);
export const finish = (s: TourState): TourState => (s.status === "active" ? { ...s, status: "done" } : s);
export const isLast = (s: TourState, total: number) => s.index >= total - 1;

/** Mémoire de la visite : `done` | `skipped`, ou rien si jamais vue. Tout échec de stockage est toléré. */
export function loadTourStatus(storage?: Pick<Storage, "getItem">): "done" | "skipped" | null {
  try {
    const v = (storage ?? localStorage).getItem(TOUR_KEY);
    return v === "done" || v === "skipped" ? v : null;
  } catch {
    return null;
  }
}
export function saveTourStatus(v: "done" | "skipped", storage?: Pick<Storage, "setItem">): void {
  try {
    (storage ?? localStorage).setItem(TOUR_KEY, v);
  } catch {
    /* stockage indisponible : la visite pourra se relancer, sans gravité */
  }
}

const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), Math.max(lo, hi));

/** Découpe du projecteur : le rectangle cible élargi de `margin`, resté dans la fenêtre. */
export function spotlightRect(r: Rect, margin: number, vw: number, vh: number): Rect {
  const x = clamp(r.x - margin, 0, vw);
  const y = clamp(r.y - margin, 0, vh);
  const x2 = clamp(r.x + r.w + margin, 0, vw);
  const y2 = clamp(r.y + r.h + margin, 0, vh);
  return { x, y, w: Math.max(0, x2 - x), h: Math.max(0, y2 - y) };
}

export interface BubblePlacement {
  side: Side;
  x: number;
  y: number;
}

/** Place la bulle (haut/bas/gauche/droite) du côté préféré s'il y a la place, sinon du côté le plus dégagé. Sans cible : centrée. */
export function placeBubble(target: Rect | null, bubble: { w: number; h: number }, vw: number, vh: number, preferred?: Side, gap = 14, pad = 12): BubblePlacement {
  const cx = (vw - bubble.w) / 2;
  const cy = (vh - bubble.h) / 2;
  if (!target) return { side: "center", x: Math.max(pad, cx), y: Math.max(pad, cy) };
  const room: Record<Exclude<Side, "center">, number> = {
    top: target.y - pad,
    bottom: vh - (target.y + target.h) - pad,
    left: target.x - pad,
    right: vw - (target.x + target.w) - pad,
  };
  const need = (s: Exclude<Side, "center">) => (s === "top" || s === "bottom" ? bubble.h : bubble.w) + gap;
  const sides = ["top", "bottom", "left", "right"] as const;
  const fits = sides.filter((s) => room[s] >= need(s));
  const pref = preferred && preferred !== "center" ? preferred : undefined;
  const side = pref && fits.includes(pref) ? pref : (fits.sort((a, b) => room[b] - room[a])[0] ?? null);
  if (!side) return { side: "center", x: Math.max(pad, cx), y: Math.max(pad, cy) };
  const midX = target.x + target.w / 2 - bubble.w / 2;
  const midY = target.y + target.h / 2 - bubble.h / 2;
  const pos = {
    top: { x: midX, y: target.y - bubble.h - gap },
    bottom: { x: midX, y: target.y + target.h + gap },
    left: { x: target.x - bubble.w - gap, y: midY },
    right: { x: target.x + target.w + gap, y: midY },
  }[side];
  return { side, x: clamp(pos.x, pad, vw - bubble.w - pad), y: clamp(pos.y, pad, vh - bubble.h - pad) };
}
