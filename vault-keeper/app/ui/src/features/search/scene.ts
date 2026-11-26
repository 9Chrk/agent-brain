// Scène originale, entièrement procédurale (aucune image, aucune ressource
// distante) : un temple en ruine — trois colonnes cannelées sous une
// architrave brisée — devant une ville antique effacée, sous la Voie lactée.
// Rendue en luminance, en trois plans (ciel, lointain, proche) pour la parallaxe.
import { downsample } from "./glyphs";

export interface Star {
  c: number;
  r: number;
  /** Éclat 0..1. */
  b: number;
  /** Phase de scintillement (radians). */
  phase: number;
}

export interface Layer {
  /** Luminance par cellule (0..1). */
  lum: Float32Array;
  /** Couverture par cellule (0 = transparent, 1 = opaque). */
  alpha: Float32Array;
}

export interface Scene {
  cols: number;
  rows: number;
  sky: Float32Array;
  far: Layer;
  near: Layer;
  stars: Star[];
}

export interface Geometry {
  /** Taille de la vue en px. */
  width: number;
  height: number;
  cellW: number;
  cellH: number;
  /** Cellules ajoutées de chaque côté (marge de parallaxe). */
  margin: number;
}

// ---------- bruit déterministe
export function hash2(x: number, y: number): number {
  let h = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

function vnoise(x: number, y: number): number {
  const xi = Math.floor(x), yi = Math.floor(y);
  const xf = x - xi, yf = y - yi;
  const s = (t: number) => t * t * (3 - 2 * t);
  const a = hash2(xi, yi), b = hash2(xi + 1, yi), c = hash2(xi, yi + 1), d = hash2(xi + 1, yi + 1);
  const u = s(xf), v = s(yf);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}

export function fbm(x: number, y: number, oct = 4): number {
  let s = 0, amp = 0.5, f = 1, n = 0;
  for (let i = 0; i < oct; i++) {
    s += amp * vnoise(x * f, y * f);
    n += amp;
    amp *= 0.5;
    f *= 2.03;
  }
  return s / n;
}

const clamp = (v: number, a = 0, b = 1) => (v < a ? a : v > b ? b : v);
const smooth = (e0: number, e1: number, x: number) => {
  const t = clamp((x - e0) / (e1 - e0));
  return t * t * (3 - 2 * t);
};

/** Hauteur de l'horizon (fraction de la hauteur). */
export const HORIZON = 0.74;

// ---------- plans (x, y en unités de hauteur : y ∈ [0,1], x ∈ [0, aspect])

function skyAt(x: number, y: number, aspect: number): number {
  // dégradé : nuit profonde en haut, lueur à l'horizon (lune basse à droite)
  let l = 0.06 + 0.3 * Math.pow(clamp(y / HORIZON), 2.4);
  const mx = aspect * 0.64, my = HORIZON - 0.02;
  const dm = Math.hypot((x - mx) * 0.8, (y - my) * 1.6);
  l += 0.32 * Math.exp(-dm * dm * 9);
  // Voie lactée : bande diagonale, nuages de poussière en fbm, lignes sombres
  const ax = aspect * 0.42, ay = 1.05, bx = aspect * 0.98, by = -0.05;
  const dx = bx - ax, dy = by - ay;
  const len = Math.hypot(dx, dy);
  const d = Math.abs((x - ax) * dy - (y - ay) * dx) / len;
  const band = Math.exp(-((d / 0.16) ** 2));
  const dust = fbm(x * 4.2, y * 4.2, 5);
  const lanes = smooth(0.52, 0.7, fbm(x * 7 + 3.1, y * 7 - 1.7, 4));
  l += band * (0.12 + 0.5 * dust) * (1 - 0.65 * lanes) * clamp(1.15 - y / HORIZON);
  // voile de nuages bas
  l += 0.08 * smooth(0.55, 0.85, fbm(x * 2.2, y * 9, 3)) * smooth(HORIZON - 0.25, HORIZON, y);
  return clamp(l);
}

/** Silhouette des collines et de la ville lointaine : hauteur du bord supérieur (y). */
function farTop(x: number, aspect: number): number {
  let top = HORIZON - 0.015 - 0.03 * fbm(x * 3.1, 0.5, 3);
  // colline à gauche (avec un dôme), ruines à droite
  top -= 0.07 * Math.exp(-(((x - aspect * 0.1) / 0.16) ** 2));
  const bumps: [number, number, number][] = [
    [0.09, 0.05, 0.085], // dôme (centre, demi-largeur, hauteur)
    [0.56, 0.06, 0.06], // temple périptère
    [0.74, 0.035, 0.05], // arc
    [0.86, 0.05, 0.07], // amphithéâtre
    [0.94, 0.01, 0.11], // campanile
  ];
  for (const [cx, hw, h] of bumps) {
    const k = Math.abs(x - aspect * cx) / hw;
    if (k < 1) top = Math.min(top, HORIZON - 0.02 - h * (cx === 0.09 ? Math.sqrt(1 - k * k) : 1));
  }
  // colonnes isolées
  for (const cx of [0.48, 0.5, 0.66, 0.69]) if (Math.abs(x - aspect * cx) < 0.006) top = Math.min(top, HORIZON - 0.06);
  return top;
}

function farAt(x: number, y: number, aspect: number): [number, number] {
  const top = farTop(x, aspect);
  if (y < top) return [0, 0];
  // ouvertures (colonnade du temple, arche) : le ciel transparaît
  const t = (x - aspect * 0.56) / 0.06;
  if (Math.abs(t) < 0.9 && y > top + 0.012 && y < HORIZON - 0.005 && Math.sin(t * 28) > 0.35) return [0, 0];
  const ar = Math.hypot((x - aspect * 0.74) / 0.016, (y - (HORIZON - 0.01)) / 0.03);
  if (ar < 1) return [0, 0];
  // matière sombre, liseré éclairé par la lueur de l'horizon
  const rim = Math.exp(-(y - top) * 160) * 0.22;
  const g = 0.1 + 0.08 * fbm(x * 20, y * 20, 3) - 0.08 * smooth(HORIZON, 1, y) + rim;
  return [clamp(g), 1];
}

/** Colonnes du premier plan (centres, en fraction de largeur ; bornées en unités de hauteur). */
function columnsX(aspect: number): number[] {
  const x0 = Math.min(aspect * 0.16, 0.36);
  return [x0, x0 + 0.13, x0 + 0.26];
}

const COL_TOP = 0.27, COL_BASE = 0.84, COL_R = 0.033;

function nearAt(x: number, y: number, aspect: number): [number, number] {
  const cx = columnsX(aspect);
  // rochers et marches au premier plan
  const rocks = 0.86 + 0.05 * (fbm(x * 3.3, 7.7, 4) - 0.5) - 0.03 * Math.exp(-(((x - cx[1]) / 0.32) ** 2));
  if (y > rocks) {
    const tex = fbm(x * 18, y * 18, 4);
    const crack = smooth(0.62, 0.7, fbm(x * 9 + 9, y * 30, 3));
    return [clamp(0.06 + 0.16 * tex * (1 - (y - rocks) * 2.2) - 0.06 * crack + 0.12 * Math.exp(-(y - rocks) * 90)), 1];
  }
  // degrés du stylobate
  const stepTop = COL_BASE;
  const stepL = cx[0] - 0.09, stepR = cx[2] + 0.09;
  for (let k = 0; k < 3; k++) {
    const sy = stepTop + k * 0.018, ext = k * 0.025;
    if (y >= sy && y < sy + 0.018 && x > stepL - ext && x < stepR + ext) {
      const face = y - sy < 0.004 ? 0.34 : 0.16;
      return [clamp(face + 0.06 * fbm(x * 40, y * 40, 2) - 0.08 * smooth(0.6, 0.75, fbm(x * 12, k, 2))), 1];
    }
  }
  // architrave brisée au-dessus des deux premières colonnes
  const entL = cx[0] - 0.055, entR = cx[1] + 0.05 + 0.02 * fbm(y * 30, 3, 2);
  if (y > COL_TOP - 0.075 && y < COL_TOP - 0.012 && x > entL && x < entR) {
    const broken = x > entR - 0.03 && y < COL_TOP - 0.075 + 0.04 * fbm(x * 40, 1, 2);
    if (!broken) {
      const band = Math.floor(((y - (COL_TOP - 0.075)) / 0.063) * 3);
      return [clamp(0.14 + 0.07 * band + 0.08 * fbm(x * 30, y * 30, 3) - (x < entL + 0.01 ? 0.06 : 0)), 1];
    }
  }
  for (let i = 0; i < cx.length; i++) {
    const c = cx[i];
    const broken = i === 2 ? COL_TOP + 0.06 + 0.03 * fbm(x * 50, 2, 2) : COL_TOP;
    // chapiteau (plus large) et base moulurée
    const capital = y > broken - 0.012 && y < broken + 0.028 && i < 2;
    const base = y > COL_BASE - 0.03 && y < COL_BASE;
    const r = capital ? COL_R * (1.55 - (y - broken) * 14) : base ? COL_R * 1.3 : COL_R * (1 - 0.06 * (y - COL_TOP));
    const dx = (x - c) / r;
    if (Math.abs(dx) < 1 && y > broken - (capital ? 0.012 : 0) && y < COL_BASE) {
      // cylindre éclairé à droite, cannelures, usure
      const nx = dx, nz = Math.sqrt(1 - nx * nx);
      const lambert = clamp(0.25 * nz + 0.85 * nx * 0.6 + 0.2);
      const flutes = capital || base ? 1 : 0.72 + 0.28 * Math.abs(Math.cos(Math.asin(nx) * 10));
      const wear = 0.85 + 0.3 * (fbm(x * 60, y * 25, 3) - 0.5);
      const drum = Math.abs(((y - COL_TOP) * 9) % 1) < 0.03 ? 0.6 : 1;
      return [clamp(0.03 + 0.5 * lambert * flutes * wear * drum), 1];
    }
  }
  // broussailles à la base
  const bush = fbm(x * 14, y * 14, 4);
  if (y > COL_BASE - 0.06 && bush > 0.62 - (y - (COL_BASE - 0.06)) * 3) return [clamp(0.04 + 0.12 * fbm(x * 50, y * 50, 2)), 1];
  return [0, 0];
}

/**
 * Construit la scène pour une grille. Suréchantillonnage ×2 puis réduction
 * (`downsample`) : c'est la conversion image → glyphes.
 */
export function buildScene(g: Geometry, density = 0.012): Scene {
  const cols = Math.ceil(g.width / g.cellW) + 2 * g.margin;
  const rows = Math.ceil(g.height / g.cellH);
  const S = 2;
  const sw = cols * S, sh = rows * S;
  const aspect = g.width / g.height;
  const sky = new Float32Array(sw * sh), farL = new Float32Array(sw * sh), farA = new Float32Array(sw * sh);
  const nearL = new Float32Array(sw * sh), nearA = new Float32Array(sw * sh);
  for (let j = 0; j < sh; j++) {
    const y = ((j + 0.5) / S) * g.cellH / g.height;
    for (let i = 0; i < sw; i++) {
      const x = (((i + 0.5) / S - g.margin) * g.cellW) / g.height;
      const k = j * sw + i;
      sky[k] = skyAt(x, y, aspect);
      const [fl, fa] = farAt(x, y, aspect);
      farL[k] = fl;
      farA[k] = fa;
      const [nl, na] = nearAt(x, y, aspect);
      nearL[k] = nl;
      nearA[k] = na;
    }
  }
  const scene: Scene = {
    cols,
    rows,
    sky: downsample(sky, sw, sh, cols, rows),
    far: { lum: downsample(farL, sw, sh, cols, rows), alpha: downsample(farA, sw, sh, cols, rows) },
    near: { lum: downsample(nearL, sw, sh, cols, rows), alpha: downsample(nearA, sw, sh, cols, rows) },
    stars: [],
  };
  // étoiles : plus nombreuses dans la Voie lactée, jamais devant le décor
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const k = r * cols + c;
      if (scene.far.alpha[k] > 0.05 || scene.near.alpha[k] > 0.05) continue;
      const h = hash2(c * 7 + 1, r * 13 + 5);
      const p = density * (0.6 + 2.2 * scene.sky[k]);
      if (h < p) scene.stars.push({ c, r, b: 0.35 + 0.65 * hash2(c, r + 99) ** 2, phase: hash2(r, c) * Math.PI * 2 });
    }
  }
  return scene;
}

/** Éclat d'une étoile à l'instant `t` (s) : scintillement doux, jamais éteinte. */
export function twinkle(s: Star, t: number): number {
  const w = 1.3 + 2.1 * ((s.phase * 7.3) % 1);
  return s.b * (0.55 + 0.45 * Math.sin(t * w + s.phase));
}

/** Décalage de parallaxe (px) d'un plan pour un pointeur normalisé (-1..1). */
export function parallax(px: number, py: number, depth: number, max = 14): [number, number] {
  return [-clamp(px, -1, 1) * max * depth, -clamp(py, -1, 1) * max * depth * 0.5];
}
