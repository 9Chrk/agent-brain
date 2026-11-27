// Le diamant du logo en ASCII (logo, splash, QCM) : fonctions PURES et testables.
// Géométrie : couronne / table / pavillon / trou de serrure, en caractères.
import { hash2, ALIEN } from "../ascii/fx";

const FILL = " ·:-=+*#%@";

const GIRDLE = 0.3;

/** Demi-largeur de la silhouette à la hauteur `y` ∈ [0, 1] (table 0,42 → ceinture 1 → pointe 0). */
export function diamondHalfWidth(y: number): number {
  return y < GIRDLE ? 0.42 + (y / GIRDLE) * 0.58 : (1 - y) / (1 - GIRDLE);
}

/** Ombrage de la facette (lumière en haut à gauche), ou -1 hors du diamant, -2 trou de serrure. */
export function diamondShade(u: number, y: number): number {
  // u ∈ [-1, 1] (gauche → droite), y ∈ [0, 1] (table → pointe)
  const half = diamondHalfWidth(y);
  if (y < 0 || y > 1 || Math.abs(u) > half) return -1;
  // trou de serrure (sur le pavillon)
  const kx = u / 0.11, ky = (y - 0.47) / 0.11;
  if (kx * kx + ky * ky < 1 || (y > 0.47 && y < 0.66 && Math.abs(u) < 0.045 + (y - 0.47) * 0.12)) return -2;
  if (y < GIRDLE) {
    const s = u / half; // position relative sur la largeur locale
    if (s < -0.6) return 0.55;
    if (s < -0.15) return 0.8;
    if (s < 0.2) return 1;
    if (s < 0.6) return 0.72;
    return 0.45;
  }
  const s = u / Math.max(half, 1e-6);
  if (s < -0.5) return 0.38;
  if (s < 0) return 0.75;
  if (s < 0.5) return 0.5;
  return 0.28;
}

/** Caractère de contour (arêtes) sinon remplissage par densité. */
function edgeGlyph(u: number, y: number, du: number, dy: number, girdle: boolean): string | null {
  const inside = (a: number, b: number) => diamondShade(a, b) !== -1;
  const me = inside(u, y);
  if (!me) return null;
  const l = inside(u - du, y), r = inside(u + du, y), up = inside(u, y - dy);
  if (!up && y < 0.05) return "_";
  if (girdle) return "=";
  if (!l && !r) return y < 0.3 ? "^" : "V";
  if (!l) return y < 0.3 ? "/" : "\\";
  if (!r) return y < 0.3 ? "\\" : "/";
  return null;
}

/** Une case de la grille : glyphe et teinte de la facette (0 = vide / trou). */
export interface DiamondCell {
  ch: string;
  shade: number;
}

function cell(c: number, r: number, cols: number, rows: number, progress: number, t: number): DiamondCell {
  const du = 2 / cols, dy = 1 / rows;
  const y = (r + 0.5) / rows;
  const u = ((c + 0.5) / cols) * 2 - 1;
  const sh = diamondShade(u, y);
  if (sh < 0) return { ch: " ", shade: 0 };
  const thr = hash2(c, r, 41) * 0.85;
  if (progress < thr) {
    const ch = progress > 0 && progress > thr - 0.12 ? ALIEN[Math.floor(hash2(c, r, Math.floor(t * 14)) * ALIEN.length)] : " ";
    return { ch, shade: ch === " " ? 0 : sh };
  }
  // une seule ligne de ceinture, quelle que soit la parité de `rows`
  const edge = edgeGlyph(u, y, du, dy, r === Math.min(rows - 1, Math.floor(0.3 * rows)));
  if (edge) return { ch: edge, shade: sh };
  const sweep = ((t * 0.5) % 1.6) - 0.3; // position du reflet
  const glint = Math.exp(-Math.pow((u * 0.5 + 0.5 - y * 0.4 - sweep) * 9, 2)) * 0.5;
  const v = Math.min(0.99, sh * 0.82 + glint);
  return { ch: FILL[Math.floor(v * FILL.length)], shade: sh };
}

/**
 * Image du diamant `cols × rows`. `progress` 0..1 : les cases apparaissent dans un ordre
 * pseudo-aléatoire, précédées d'un glyphe « alien » qui scintille (le logo se forme).
 * Ensuite un reflet balaie la table (`t` en secondes).
 *
 * Chaque ligne fait EXACTEMENT `cols` caractères : un `<pre>` qui hérite d'un
 * `text-align: center` recentrerait sinon chaque ligne à part et tordrait le diamant
 * (bug de l'écran « C'est prêt »).
 */
export function diamondFrame(cols: number, rows: number, progress: number, t: number): string[] {
  const out: string[] = [];
  for (let r = 0; r < rows; r++) {
    let line = "";
    for (let c = 0; c < cols; c++) line += cell(c, r, cols, rows, progress, t).ch;
    out.push(line);
  }
  return out;
}

/** Grille complète et statique (logo formé, sans reflet). */
export function diamondCells(cols: number, rows: number): DiamondCell[][] {
  return Array.from({ length: rows }, (_, r) => Array.from({ length: cols }, (_, c) => cell(c, r, cols, rows, 1, 0)));
}

/**
 * Variantes dessinées à la main pour les petites tailles (barre du haut à 22 px, états vides
 * à 40 px) : un remplissage par densité y devient de la bouillie, on garde les arêtes, la
 * table et le trou de serrure. Chaque glyphe porte la teinte de sa facette (0..1).
 */
const HAND: Record<"tiny" | "small", { art: string[]; shade: string[] }> = {
  tiny: {
    art: [" ___ ", "/_|_\\", " \\|/ "],
    shade: [" 898 ", "68986", " 493 "],
  },
  small: {
    art: ["  _____  ", " /_/_\\_\\ ", " \\  o  / ", "  \\ | /  ", "   \\ /   "],
    shade: ["  89998  ", " 6899875 ", " 4  0  3 ", "  4 0 3  ", "   4 3   "],
  },
};

function handGrid(name: "tiny" | "small"): DiamondCell[][] {
  const { art, shade } = HAND[name];
  return art.map((line, r) =>
    [...line].map((ch, c) => {
      const d = shade[r][c];
      return { ch, shade: ch === " " ? 0 : d === "0" ? 1 : Number(d) / 10 + 0.05 };
    }),
  );
}

export interface LogoGrid {
  cols: number;
  rows: number;
  cells: DiamondCell[][];
}

/** Paliers de taille (px) → grille. Pré-calculés une fois (le logo n'est jamais recalculé au rendu). */
export const LOGO_TIERS: { max: number; cols: number; rows: number }[] = [
  { max: 28, cols: 5, rows: 3 },
  { max: 64, cols: 9, rows: 5 },
  { max: 140, cols: 19, rows: 10 },
  { max: Infinity, cols: 31, rows: 16 },
];

const cache = new Map<number, LogoGrid>();

/** Grille du logo adaptée à une taille en px (variante minuscule sous 28 px). */
export function logoGrid(size: number): LogoGrid {
  const i = LOGO_TIERS.findIndex((tier) => size <= tier.max);
  const hit = cache.get(i);
  if (hit) return hit;
  const { cols, rows } = LOGO_TIERS[i];
  const cells = i === 0 ? handGrid("tiny") : i === 1 ? handGrid("small") : diamondCells(cols, rows);
  const grid = { cols, rows, cells };
  cache.set(i, grid);
  return grid;
}
