// Le diamant « taillé » de l'écran de démarrage : fonctions PURES et testables.
// Une gangue de pierre brute apparaît autour du diamant, des plans de coupe l'enlèvent de
// l'extérieur vers l'intérieur (étincelles sur le front de coupe), puis les facettes se
// révèlent (`diamondFrame`) et le trou de serrure est percé en dernier.
import { hash2 } from "../ascii/fx";
import { diamondFrame, diamondHalfWidth, diamondShade } from "./diamond";

const ROCK = "·:░░▒▒▓";
const SPARK = "*+'·";

/** Marge de gangue autour du diamant (en cases). */
export const CARVE_PAD = { x: 7, y: 3 };

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);

/** Les trois phases imbriquées de la taille, à partir de la progression globale `p` ∈ [0, 1]. */
export function carvePhases(p: number): { rock: number; cut: number; gem: number } {
  return { rock: clamp01(p / 0.2), cut: clamp01((p - 0.15) / 0.6), gem: clamp01((p - 0.3) / 0.65) };
}

/**
 * Distance (en hauteurs de ligne) d'un point à la silhouette du diamant, 0 dedans.
 * `aspect` : largeur d'un caractère / hauteur de ligne (≈ 0,6 en mono).
 */
export function silhouetteDistance(u: number, y: number, cols: number, rows: number, aspect = 0.6): number {
  const sx = (cols / 2) * aspect, sy = rows;
  let dx: number, dy: number;
  if (y < 0) {
    dx = Math.max(0, Math.abs(u) - 0.42);
    dy = -y;
  } else if (y > 1) {
    dx = Math.abs(u);
    dy = y - 1;
  } else {
    dx = Math.max(0, Math.abs(u) - diamondHalfWidth(y));
    dy = 0;
  }
  return Math.hypot(dx * sx, dy * sy);
}

const PANS = 7;

/**
 * Épaisseur de la gangue (hauteurs de ligne) selon l'angle autour du centre : polygone
 * irrégulier à `PANS` sommets (interpolé) → silhouette de pierre brute à grands pans.
 */
export function rockThickness(angle: number): number {
  const a = ((angle / (2 * Math.PI)) % 1 + 1) % 1 * PANS;
  const k = Math.floor(a), f = a - k;
  const v = (i: number) => 0.9 + hash2(i % PANS, 7, 3) * 3.4;
  return v(k) * (1 - f) + v(k + 1) * f;
}

export interface CarveFrame {
  /** Gangue (teinte neutre, discrète). */
  rock: string[];
  /** Diamant + étincelles (couleur d'accent). */
  gem: string[];
}

/**
 * Image `(cols + 2·pad.x) × (rows + 2·pad.y)` en deux calques superposables de même taille.
 * À `p = 1` : plus de gangue, et le diamant est exactement `diamondFrame(cols, rows, 1, t)`.
 */
export function carveFrame(cols: number, rows: number, p: number, t: number, pad = CARVE_PAD): CarveFrame {
  const W = cols + 2 * pad.x, H = rows + 2 * pad.y;
  const ph = carvePhases(p);
  const gemArt = diamondFrame(cols, rows, ph.gem, t);
  const tick = Math.floor(t * 18);
  const rock: string[] = [], gem: string[] = [];
  for (let r = 0; r < H; r++) {
    let rl = "", gl = "";
    for (let c = 0; c < W; c++) {
      const gc = c - pad.x, gr = r - pad.y;
      const u = ((gc + 0.5) / cols) * 2 - 1, y = (gr + 0.5) / rows;
      const inGrid = gc >= 0 && gc < cols && gr >= 0 && gr < rows;
      const shade = y >= 0 && y <= 1 ? diamondShade(u, y) : -1;
      // facette déjà révélée : on montre le diamant
      if (shade >= 0 && inGrid && gemArt[gr][gc] !== " ") {
        rl += " ";
        gl += gemArt[gr][gc];
        continue;
      }
      // la gangue : polygone irrégulier autour du diamant (pierre brute)
      const thick = rockThickness(Math.atan2((y - 0.4) * rows, u * (cols / 2) * 0.6));
      const d = shade === -1 ? silhouetteDistance(u, y, cols, rows) : 0;
      if (d > thick || hash2(c, r, 5) > ph.rock) {
        rl += " ";
        gl += " ";
        continue;
      }
      // ordre de coupe : de l'extérieur vers le diamant ; le trou de serrure en dernier
      const cutAt = shade === -2 ? 0.9 + hash2(c, r, 9) * 0.06 : Math.min(0.96, (1 - d / thick) * 0.82 + hash2(c, r, 11) * 0.12);
      if (ph.cut >= cutAt) {
        rl += " ";
        gl += " ";
      } else if (cutAt - ph.cut < 0.05 && ph.cut > 0 && hash2(c, r, 17) < 0.55) {
        rl += " ";
        gl += SPARK[Math.floor(hash2(c, r, tick) * SPARK.length)];
      } else {
        const near = 1 - d / thick; // plus dense près du diamant
        rl += ROCK[Math.min(ROCK.length - 1, Math.floor((near * 0.7 + hash2(c, r, 13) * 0.3) * ROCK.length))];
        gl += " ";
      }
    }
    rock.push(rl);
    gem.push(gl);
  }
  return { rock, gem };
}
