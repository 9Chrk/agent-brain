// Moteur du fond ASCII : fonctions PURES (testables), sans DOM.
// Une grille de caractères pilotée par un champ de bruit, modulée par l'état réel de l'app.
// Recette pour le modifier : docs/extending/ascii.md

export const RAMP = " ·⠂⠒⠖⠶⠷⠿⡿⣿";

export type Mode = "idle" | "hover" | "ingest" | "llm" | "pause" | "error";

export interface SceneState {
  mode: Mode;
  /** Jobs actifs (densité). */
  activeJobs: number;
  /** Débit LLM en tokens/s (vitesse du flux). */
  tokensPerSec: number;
  /** Position normalisée (0..1) de la zone de dépôt, pour la convergence au survol. */
  focusX: number;
  focusY: number;
  /** Horodatage (ms) de la dernière onde (nouveau job). */
  pulseAt: number;
}

export const DEFAULT_STATE: SceneState = { mode: "idle", activeJobs: 0, tokensPerSec: 0, focusX: 0.5, focusY: 0.5, pulseAt: -1e9 };

// ---- bruit de valeur 3D lissé (léger, déterministe, sans dépendance)
function hash(x: number, y: number, z: number): number {
  let h = (x * 374761393 + y * 668265263 + z * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}
const smooth = (t: number) => t * t * (3 - 2 * t);
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export function noise3(x: number, y: number, z: number): number {
  const xi = Math.floor(x), yi = Math.floor(y), zi = Math.floor(z);
  const xf = smooth(x - xi), yf = smooth(y - yi), zf = smooth(z - zi);
  const c = (dx: number, dy: number, dz: number) => hash(xi + dx, yi + dy, zi + dz);
  const x00 = lerp(c(0, 0, 0), c(1, 0, 0), xf), x10 = lerp(c(0, 1, 0), c(1, 1, 0), xf);
  const x01 = lerp(c(0, 0, 1), c(1, 0, 1), xf), x11 = lerp(c(0, 1, 1), c(1, 1, 1), xf);
  return lerp(lerp(x00, x10, yf), lerp(x01, x11, yf), zf);
}

/** Paramètres de rendu dérivés de l'état (vitesse, densité, convergence…). */
export function params(s: SceneState) {
  const jobs = Math.min(s.activeJobs, 20);
  switch (s.mode) {
    case "pause":
      return { speed: 0, density: 0.25, converge: 0, flow: 0, glitch: 0 };
    case "hover":
      return { speed: 0.35, density: 0.55, converge: 0.8, flow: 0, glitch: 0 };
    case "ingest":
      return { speed: 0.3, density: 0.4 + jobs * 0.025, converge: 0, flow: 0, glitch: 0 };
    case "llm":
      return { speed: 0.3, density: 0.45 + jobs * 0.02, converge: 0, flow: Math.min(s.tokensPerSec / 80, 3), glitch: 0 };
    case "error":
      return { speed: 0.4, density: 0.5, converge: 0, flow: 0, glitch: 1 };
    default:
      return { speed: 0.12, density: 0.3, converge: 0, flow: 0, glitch: 0 };
  }
}

export type Params = ReturnType<typeof params>;

/** Valeur 0..1 d'une cellule au temps t (secondes). */
export function cell(col: number, row: number, cols: number, rows: number, t: number, s: SceneState): number {
  return cellP(col, row, cols, rows, t, s, params(s));
}

/** Variante sans allocation : `p = params(s)` calculé une fois par image (Worker). */
export function cellP(col: number, row: number, cols: number, rows: number, t: number, s: SceneState, p: Params): number {
  const nx = col / cols, ny = row / rows;
  let x = col * 0.08, y = row * 0.16;
  if (p.flow > 0) x -= t * p.flow * 2.2; // flux horizontal ∝ tokens/s
  if (p.converge > 0) {
    // les glyphes « tombent » vers la zone de dépôt
    const dx = nx - s.focusX, dy = ny - s.focusY;
    const d = Math.sqrt(dx * dx + dy * dy);
    x += (dx / (d + 0.05)) * p.converge * t * 0.6;
    y += (dy / (d + 0.05)) * p.converge * t * 0.6;
  }
  let v = noise3(x, y, t * p.speed);
  // onde circulaire à chaque nouveau job
  const since = (t * 1000 - s.pulseAt) / 1000;
  if (since >= 0 && since < 2.5) {
    const ax = (nx - 0.5) * (cols / rows) * 0.5, ay = ny - 0.5;
    const d = Math.sqrt(ax * ax + ay * ay);
    const ring = Math.exp(-Math.pow((d - since * 0.45) * 14, 2)) * (1 - since / 2.5);
    v += ring * 0.9;
  }
  v *= p.density * 1.6;
  if (p.glitch > 0 && hash(row, Math.floor(t * 12), 7) > 0.92) v = 1 - v;
  return Math.max(0, Math.min(1, v));
}

export function glyph(v: number): string {
  return RAMP[Math.min(RAMP.length - 1, Math.floor(v * RAMP.length))];
}

/** Rend une image texte (utile pour les tests et le repli sans canvas). */
export function frame(cols: number, rows: number, t: number, s: SceneState): string[] {
  const out: string[] = [];
  for (let r = 0; r < rows; r++) {
    let line = "";
    for (let c = 0; c < cols; c++) line += glyph(cell(c, r, cols, rows, t, s));
    out.push(line);
  }
  return out;
}

/**
 * Limiteur d'images. Le champ seul dérive lentement : 15 fps suffisent (moitié moins de travail).
 * Effets actifs (souris, ondes, flux) : 30 fps. Batterie : 10. Pause ou mouvement réduit : aucune
 * image (le Worker ne redessine que si un effet est vivant).
 */
export function frameInterval(mode: Mode, reducedMotion: boolean, onBattery: boolean, fxLive = false): number {
  if (reducedMotion) return Infinity;
  if (mode === "pause" && !fxLive) return Infinity;
  if (onBattery) return 1000 / 10;
  return fxLive ? 1000 / 30 : 1000 / 15;
}
