// Masque de lisibilité du fond ASCII : fonctions PURES (aucun DOM).
// Le thread UI envoie au Worker les rectangles des zones de contenu (panneaux, texte, barre
// latérale…) ; chaque case reçoit un facteur 0..1 : 0 sous le contenu (case sautée, aucun calcul),
// rampe douce sur `feather` px autour, 1 dans les marges libres. Le fond reste un décor.
// Recette : docs/extending/ascii.md

export interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** Plancher sous le contenu : 0 = rien dessiné (lisibilité maximale et cases gratuites). */
export const MASK_FLOOR = 0;
/** Largeur (px) de la transition entre contenu et marge libre. */
export const MASK_FEATHER = 36;

/** Distance (px) d'un point à un rectangle (0 à l'intérieur). */
export function distToRect(px: number, py: number, r: Rect): number {
  const ox = Math.max(r.x0 - px, 0, px - r.x1);
  const oy = Math.max(r.y0 - py, 0, py - r.y1);
  return ox === 0 && oy === 0 ? 0 : Math.sqrt(ox * ox + oy * oy);
}

/** Facteur 0..1 au point (centre de case). */
export function maskAt(px: number, py: number, rects: readonly Rect[], feather = MASK_FEATHER): number {
  let m = 1;
  for (let i = 0; i < rects.length; i++) {
    const r = rects[i];
    // rejet rapide hors de la zone d'influence
    if (px < r.x0 - feather || px > r.x1 + feather || py < r.y0 - feather || py > r.y1 + feather) continue;
    const d = distToRect(px, py, r);
    const k = d >= feather ? 1 : MASK_FLOOR + (1 - MASK_FLOOR) * smoothstep(d / feather);
    if (k < m) m = k;
    if (m === 0) break;
  }
  return m;
}

const smoothstep = (x: number) => x * x * (3 - 2 * x);

/**
 * Grille des facteurs (une valeur par case, ligne par ligne), recalculée seulement quand les
 * rectangles ou la taille changent — jamais à chaque image.
 */
export function buildMask(cols: number, rows: number, cellW: number, cellH: number, rects: readonly Rect[], feather = MASK_FEATHER, into?: Float32Array): Float32Array {
  const n = cols * rows;
  const out = into && into.length === n ? into : new Float32Array(n);
  for (let r = 0; r < rows; r++) {
    const py = r * cellH + cellH / 2;
    for (let c = 0; c < cols; c++) out[r * cols + c] = maskAt(c * cellW + cellW / 2, py, rects, feather);
  }
  return out;
}

/** Arrondit et fusionne les doublons (le thread UI n'envoie un message que si la liste a changé). */
export function normalizeRects(rects: readonly Rect[], w: number, h: number): Rect[] {
  const seen = new Set<string>();
  const out: Rect[] = [];
  for (const r of rects) {
    const q = { x0: Math.max(0, Math.round(r.x0)), y0: Math.max(0, Math.round(r.y0)), x1: Math.min(w, Math.round(r.x1)), y1: Math.min(h, Math.round(r.y1)) };
    if (q.x1 <= q.x0 || q.y1 <= q.y0) continue;
    const k = `${q.x0},${q.y0},${q.x1},${q.y1}`;
    if (seen.has(k)) continue;
    seen.add(k);
    out.push(q);
  }
  return out;
}

export function sameRects(a: readonly Rect[], b: readonly Rect[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i].x0 !== b[i].x0 || a[i].y0 !== b[i].y0 || a[i].x1 !== b[i].x1 || a[i].y1 !== b[i].y1) return false;
  return true;
}
