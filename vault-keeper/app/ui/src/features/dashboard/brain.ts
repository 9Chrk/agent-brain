// Cerveau ASCII de l'Accueil : logique pure (aucun DOM), testée dans brain.test.ts.
// Coordonnées normalisées : x ∈ [-1, 1] (avant du cerveau à gauche), y ∈ [-1, 1] (vers le bas).

import type { Job } from "../../ipc/api";

export interface BrainNode {
  x: number;
  y: number;
  /** Décalage de phase de la pulsation (radians). */
  phase: number;
  /** Vitesse propre de la pulsation (rad/s). */
  speed: number;
  /** Poids visuel 0..1 : les gros nœuds sont des « hubs ». */
  weight: number;
}

export interface BrainGraph {
  nodes: BrainNode[];
  /** Paires d'indices (a < b), sans doublon. */
  edges: [number, number][];
  /** Voisins de chaque nœud (pour propager une activation). */
  adj: number[][];
}

const inEllipse = (x: number, y: number, cx: number, cy: number, rx: number, ry: number) =>
  ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1;

/** Silhouette d'un cerveau vu de profil : cerveau, lobe temporal, cervelet, tronc. */
export function inBrain(x: number, y: number): boolean {
  const cerebrum = inEllipse(x, y, -0.02, -0.12, 0.96, 0.7) && y <= 0.36;
  const frontal = inEllipse(x, y, -0.55, 0.12, 0.42, 0.38);
  const temporal = inEllipse(x, y, -0.12, 0.3, 0.5, 0.26);
  const cerebellum = inEllipse(x, y, 0.56, 0.5, 0.33, 0.21);
  const stem = inEllipse(x, y, 0.24, 0.68, 0.1, 0.3) && y <= 0.98;
  return cerebrum || frontal || temporal || cerebellum || stem;
}

/** Générateur pseudo-aléatoire déterministe (mulberry32). */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Graphe de nœuds répartis dans la silhouette (échantillonnage avec espacement minimal),
 * reliés à leurs plus proches voisins sans sortir du cerveau.
 */
export function makeBrain(count = 96, seed = 7, k = 2): BrainGraph {
  const r = rng(seed);
  const nodes: BrainNode[] = [];
  const minD = 1.55 / Math.sqrt(count);
  let tries = 0;
  while (nodes.length < count && tries < count * 400) {
    tries++;
    const x = r() * 2 - 1;
    const y = r() * 2 - 1;
    if (!inBrain(x, y)) continue;
    if (nodes.some((n) => Math.hypot(n.x - x, n.y - y) < minD)) continue;
    nodes.push({ x, y, phase: r() * Math.PI * 2, speed: 0.6 + r() * 0.9, weight: r() ** 2.2 });
  }
  const seen = new Set<string>();
  const edges: [number, number][] = [];
  const adj: number[][] = nodes.map(() => []);
  const link = (a: number, b: number) => {
    const [i, j] = a < b ? [a, b] : [b, a];
    const key = `${i}-${j}`;
    if (i === j || seen.has(key)) return;
    seen.add(key);
    edges.push([i, j]);
    adj[i].push(j);
    adj[j].push(i);
  };
  const maxD = minD * 2.6;
  nodes.forEach((n, i) => {
    const near = nodes
      .map((m, j) => ({ j, d: Math.hypot(m.x - n.x, m.y - n.y) }))
      .filter((o) => o.j !== i && o.d <= maxD && inBrain((nodes[o.j].x + n.x) / 2, (nodes[o.j].y + n.y) / 2))
      .sort((p, q) => p.d - q.d)
      .slice(0, k);
    near.forEach((o) => link(i, o.j));
    // nœud isolé : on le rattache coûte que coûte à son plus proche voisin
    if (adj[i].length === 0 && nodes.length > 1) {
      let best = -1;
      let bd = Infinity;
      nodes.forEach((m, j) => {
        const d = Math.hypot(m.x - n.x, m.y - n.y);
        if (j !== i && d < bd) [best, bd] = [j, d];
      });
      link(i, best);
    }
  });
  return { nodes, edges, adj };
}

/** Glyphe d'un trait selon sa pente (écran : y vers le bas). */
export function strokeGlyph(dx: number, dy: number): string {
  if (dx === 0 && dy === 0) return "·";
  const a = Math.atan2(dy, dx); // -π..π
  const deg = ((a * 180) / Math.PI + 180) % 180; // direction sans sens
  if (deg < 22.5 || deg >= 157.5) return "-";
  if (deg < 67.5) return "\\";
  if (deg < 112.5) return "|";
  return "/";
}

export interface Cell {
  c: number;
  r: number;
  ch: string;
}

/** Cellules d'un segment (Bresenham), extrémités exclues : elles portent les nœuds. */
export function lineCells(c0: number, r0: number, c1: number, r1: number): Cell[] {
  const out: Cell[] = [];
  const dx = Math.abs(c1 - c0);
  const dy = -Math.abs(r1 - r0);
  const sx = c0 < c1 ? 1 : -1;
  const sy = r0 < r1 ? 1 : -1;
  // pente mesurée en pixels : une cellule est ~2× plus haute que large
  const ch = strokeGlyph(c1 - c0, (r1 - r0) * 2);
  let err = dx + dy;
  let c = c0;
  let r = r0;
  for (let guard = 0; guard < 4096; guard++) {
    if (c === c1 && r === r1) break;
    const e2 = 2 * err;
    if (e2 >= dy) {
      err += dy;
      c += sx;
    }
    if (e2 <= dx) {
      err += dx;
      r += sy;
    }
    if (c === c1 && r === r1) break;
    out.push({ c, r, ch });
  }
  return out;
}

/** Le cerveau est plus long que haut : étirement horizontal appliqué à la mise en page. */
export const STRETCH_X = 1.4;

/** Sillons (fissure latérale, sillon central, cervelet) en coordonnées normalisées. */
export const SULCI: [number, number][][] = [
  [[-0.62, 0.06], [-0.35, 0.02], [-0.05, 0.0], [0.28, -0.08], [0.5, -0.2]],
  [[0.02, -0.78], [0.0, -0.55], [0.08, -0.32], [0.04, -0.12]],
  [[0.3, 0.42], [0.55, 0.36], [0.82, 0.44]],
];

export interface Layout {
  cells: { c: number; r: number }[];
  edges: Cell[][];
  /** Contour du cortex (cellules de bord de la silhouette). */
  outline: Cell[];
  sulci: Cell[];
}

/** Place le graphe dans une grille de `cols` × `rows` cellules (marge comprise). */
export function layout(g: BrainGraph, cols: number, rows: number, cellAspect = 2): Layout {
  // la silhouette fait ~2 × 1,85 unités, étirée en largeur ; on garde ses proportions en pixels
  const shapeW = 2 * STRETCH_X;
  const shapeH = 1.85;
  const scale = Math.min((cols - 4) / shapeW, ((rows - 2) * cellAspect) / shapeH);
  const cx = cols / 2;
  const cy = rows / 2;
  const at = (x: number, y: number) => ({ c: Math.round(cx + x * STRETCH_X * scale), r: Math.round(cy + ((y - 0.08) * scale) / cellAspect) });
  const back = (c: number, r: number) => ({ x: (c - cx) / (STRETCH_X * scale), y: ((r - cy) * cellAspect) / scale + 0.08 });
  const cells = g.nodes.map((n) => at(n.x, n.y));
  const edges = g.edges.map(([a, b]) => lineCells(cells[a].c, cells[a].r, cells[b].c, cells[b].r));
  const inside = (c: number, r: number) => {
    const p = back(c, r);
    return inBrain(p.x, p.y);
  };
  const outline: Cell[] = [];
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < cols; c++) {
      if (!inside(c, r)) continue;
      const edgeH = !inside(c - 1, r) || !inside(c + 1, r);
      const edgeV = !inside(c, r - 1) || !inside(c, r + 1);
      if (edgeH || edgeV) outline.push({ c, r, ch: edgeV && !edgeH ? "-" : edgeH && !edgeV ? "|" : "." });
    }
  const sulci: Cell[] = [];
  for (const line of SULCI)
    for (let i = 1; i < line.length; i++) {
      const a = at(...line[i - 1]);
      const b = at(...line[i]);
      sulci.push(...lineCells(a.c, a.r, b.c, b.r).map((p) => ({ ...p, ch: "~" })), { ...b, ch: "~" });
    }
  return { cells, edges, outline, sulci };
}

/** Glyphes fins des nœuds, du plus discret au plus vif. */
export const NODE_GLYPHS = ["·", "∘", "+", "*", "✦"] as const;

/** Luminosité 0..1 d'un nœud à l'instant `t` (s) : pulsation douce + activation qui décroît. */
export function nodeGlow(n: BrainNode, t: number, lit = 0): number {
  const base = 0.28 + n.weight * 0.3;
  const pulse = 0.14 * Math.sin(t * n.speed + n.phase);
  return Math.max(0, Math.min(1, base + pulse + lit));
}

export const glyphFor = (glow: number) => NODE_GLYPHS[Math.min(NODE_GLYPHS.length - 1, Math.floor(glow * NODE_GLYPHS.length))];

/** Nœud attitré d'un job (hachage stable de son identifiant). */
export function jobNode(id: string, n: number): number {
  let h = 2166136261;
  for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
  return (h >>> 0) % Math.max(1, n);
}

export type Spark = "advance" | "applied" | "failed";

/** Ce qui a bougé entre deux instantanés de la file : une étape franchie, un job appliqué ou en échec. */
export function sparks(prev: Map<string, string>, jobs: Pick<Job, "id" | "state" | "stage">[]): { id: string; kind: Spark }[] {
  const out: { id: string; kind: Spark }[] = [];
  for (const j of jobs) {
    const key = `${j.state}:${j.stage}`;
    const was = prev.get(j.id);
    if (was === key) continue;
    if (was === undefined && j.state !== "queued" && j.state !== "running") continue; // déjà là au chargement
    if (j.state === "applied") out.push({ id: j.id, kind: "applied" });
    else if (j.state === "failed") out.push({ id: j.id, kind: "failed" });
    else if (j.state === "running" || j.state === "queued" || j.state === "needs_review") out.push({ id: j.id, kind: "advance" });
  }
  return out;
}

export const snapshot = (jobs: Pick<Job, "id" | "state" | "stage">[]) => new Map(jobs.map((j) => [j.id, `${j.state}:${j.stage}`]));

/** Intensité d'une activation `age` secondes après son départ (onde qui gagne les voisins). */
export function sparkLevel(kind: Spark, age: number, hop: 0 | 1 | 2): number {
  const delay = hop * 0.35;
  const a = age - delay;
  if (a < 0) return 0;
  const peak = kind === "applied" ? 0.75 : kind === "failed" ? 0.6 : 0.5;
  const life = kind === "applied" ? 2.6 : 1.8;
  return (peak / (1 + hop)) * Math.max(0, 1 - a / life);
}
