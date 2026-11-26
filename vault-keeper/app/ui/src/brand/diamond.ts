// Le diamant du logo en ASCII (splash, états vides) : fonctions PURES et testables.
// Même géométrie que Logo.tsx (couronne / table / pavillon / trou de serrure), en caractères.
import { hash2, ALIEN } from "../ascii/fx";

const FILL = " ·:-=+*#%@";

/** Ombrage de la facette (lumière en haut à gauche), ou -1 hors du diamant, -2 trou de serrure. */
export function diamondShade(u: number, y: number): number {
  // u ∈ [-1, 1] (gauche → droite), y ∈ [0, 1] (table → pointe)
  const GIRDLE = 0.3;
  const half = y < GIRDLE ? 0.42 + (y / GIRDLE) * 0.58 : (1 - y) / (1 - GIRDLE);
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
function edgeGlyph(u: number, y: number, du: number, dy: number): string | null {
  const inside = (a: number, b: number) => diamondShade(a, b) !== -1;
  const me = inside(u, y);
  if (!me) return null;
  const l = inside(u - du, y), r = inside(u + du, y), up = inside(u, y - dy);
  if (!up && y < 0.05) return "_";
  if (Math.abs(y - 0.3) < dy / 2) return "=";
  if (!l) return y < 0.3 ? "/" : "\\";
  if (!r) return y < 0.3 ? "\\" : "/";
  return null;
}

/**
 * Image du diamant `cols × rows`. `progress` 0..1 : les cases apparaissent dans un ordre
 * pseudo-aléatoire, précédées d'un glyphe « alien » qui scintille (le logo se forme).
 * Ensuite un reflet balaie la table (`t` en secondes).
 */
export function diamondFrame(cols: number, rows: number, progress: number, t: number): string[] {
  const out: string[] = [];
  const du = 2 / cols, dy = 1 / rows;
  const sweep = ((t * 0.5) % 1.6) - 0.3; // position du reflet
  for (let r = 0; r < rows; r++) {
    let line = "";
    const y = (r + 0.5) / rows;
    for (let c = 0; c < cols; c++) {
      const u = ((c + 0.5) / cols) * 2 - 1;
      const sh = diamondShade(u, y);
      if (sh === -1 || sh === -2) {
        line += " ";
        continue;
      }
      const thr = hash2(c, r, 41) * 0.85;
      if (progress < thr) {
        line += progress > 0 && progress > thr - 0.12 ? ALIEN[Math.floor(hash2(c, r, Math.floor(t * 14)) * ALIEN.length)] : " ";
        continue;
      }
      const edge = edgeGlyph(u, y, du, dy);
      if (edge) {
        line += edge;
        continue;
      }
      const glint = Math.exp(-Math.pow((u * 0.5 + 0.5 - y * 0.4 - sweep) * 9, 2)) * 0.5;
      const v = Math.min(0.99, sh * 0.82 + glint);
      line += FILL[Math.floor(v * FILL.length)];
    }
    out.push(line.replace(/\s+$/, ""));
  }
  return out;
}
