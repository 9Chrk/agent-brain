// Graphe de notes du Cortex : données → nœuds placés sur le cerveau, arêtes, voisinages,
// placement des étiquettes. Pur (aucun three.js, aucun DOM), testé dans graph.test.ts.

import type { CortexGraphData, Job } from "../../../ipc/api";
import { clamp, mulberry32, projectDirection, type Part, type Vec3 } from "./anatomy";

export interface CortexHub {
  id: string;
  label: string;
  short?: string;
  /** Direction (non normalisée) vers la zone du cerveau où placer le pôle. */
  dir: [number, number, number];
  part?: Part;
  excerpt: string;
  tags: string[];
  sync: string;
  edits: string;
}

export interface CortexDomain {
  id: string;
  /** Nom affiché (le coffre). */
  name: string;
  short: string;
  regionLabel: string;
  /** −1 hémisphère gauche, +1 droit, 0 selon la direction de chaque pôle. */
  side: number;
  hubs: CortexHub[];
  satellites: string[];
}

export interface CortexData {
  domains: CortexDomain[];
  /** Liens voulus entre pôles (ids), y compris entre coffres. */
  bridges: [string, string][];
  /** Pôle mis au point à l'ouverture. */
  focus?: string;
  /** Données d'exemple (backend simulé) ou dérivées des coffres réels. */
  demo: boolean;
}

export interface CortexNode {
  index: number;
  id: string;
  label: string;
  short: string;
  domainId: string;
  domainName: string;
  regionLabel: string;
  isHub: boolean;
  parentHubIndex?: number;
  pos: Vec3;
  excerpt: string;
  tags: string[];
  sync: string;
  edits: string;
  neighbors: Set<number>;
  inCount: number;
  outCount: number;
  /** Activité sur 14 jours (0..1). */
  spark: number[];
  /** Métadonnées réelles (Option A) : permettent l'aperçu Markdown et l'ouverture dans Obsidian. */
  vaultId?: string;
  notePath?: string;
  folder?: string;
  words?: number;
  real?: boolean;
}

export type EdgeKind = "spoke" | "hub" | "bridge" | "local";
export interface CortexEdge {
  a: number;
  b: number;
  kind: EdgeKind;
}

export interface CortexGraph {
  nodes: CortexNode[];
  edges: CortexEdge[];
  hubById: Map<string, CortexNode>;
  domainHubs: Map<string, CortexNode[]>;
  focus: number;
}

const dist = (a: Vec3, b: Vec3) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);

/** Construit le graphe : pôles, satellites en grappe autour d'eux, rayons, ponts et liens locaux. */
export function buildGraph(data: CortexData, maxNodes = 260, maxEdges = 520, seed = 20261126): CortexGraph {
  const rng = mulberry32(seed ^ 0x5bd1e995);
  const nodes: CortexNode[] = [];
  const hubById = new Map<string, CortexNode>();
  const domainHubs = new Map<string, CortexNode[]>();

  for (const dom of data.domains) {
    const dHubs: CortexNode[] = [];
    for (const h of dom.hubs) {
      const part = h.part ?? "cortex";
      const side = part === "cortex" ? (dom.side !== 0 ? dom.side : h.dir[0] >= 0 ? 1 : -1) : 0;
      const node: CortexNode = {
        index: nodes.length,
        id: h.id,
        label: h.label,
        short: h.short ?? h.label,
        domainId: dom.id,
        domainName: dom.name,
        regionLabel: dom.regionLabel,
        isHub: true,
        pos: projectDirection(h.dir, side, part, 0.975),
        excerpt: h.excerpt,
        tags: h.tags,
        sync: h.sync,
        edits: h.edits,
        neighbors: new Set(),
        inCount: 0,
        outCount: 0,
        spark: Array.from({ length: 14 }, () => 0.18 + rng() * 0.78),
      };
      nodes.push(node);
      hubById.set(h.id, node);
      dHubs.push(node);
    }
    domainHubs.set(dom.id, dHubs);
  }

  for (const dom of data.domains) {
    const dHubs = domainHubs.get(dom.id)!;
    if (dHubs.length === 0) continue;
    for (let i = 0; i < dom.satellites.length && nodes.length < maxNodes; i++) {
      const label = dom.satellites[i];
      const parent = dHubs[i % dHubs.length];
      const meta = dom.hubs[i % dom.hubs.length];
      const part: Part = parent.pos.y < -0.52 && parent.pos.z < -0.45 ? "cerebellum" : parent.pos.y < -0.95 ? "brainstem" : "cortex";
      const jitter: [number, number, number] = [meta.dir[0] + (rng() - 0.5) * 0.58, meta.dir[1] + (rng() - 0.5) * 0.54, meta.dir[2] + (rng() - 0.5) * 0.58];
      const side = part === "cortex" ? (dom.side !== 0 ? dom.side : jitter[0] >= 0 ? 1 : -1) : 0;
      const pos = projectDirection(jitter, side, part, 0.905 + rng() * 0.08);
      if (dist(pos, parent.pos) < 0.09) {
        pos.x += (rng() - 0.5) * 0.14;
        pos.y += (rng() - 0.5) * 0.14;
        pos.z += (rng() - 0.5) * 0.14;
      }
      nodes.push({
        index: nodes.length,
        id: `sat-${nodes.length}`,
        label,
        short: label.includes("/") ? label.split("/").pop()! : label,
        domainId: dom.id,
        domainName: dom.name,
        regionLabel: dom.regionLabel,
        isHub: false,
        parentHubIndex: parent.index,
        pos,
        excerpt: `Note liée au pôle ${parent.label} dans ${dom.name}.`,
        tags: [`#${dom.id}`, `#${parent.id.replace(/[^a-z0-9]/gi, "").toLowerCase()}`],
        sync: rng() < 0.5 ? `Il y a ${Math.floor(8 + rng() * 50)} min` : `Il y a ${Math.floor(1 + rng() * 8)} h`,
        edits: `+${Math.floor(2 + rng() * 14)} éditions`,
        neighbors: new Set(),
        inCount: 0,
        outCount: 0,
        spark: Array.from({ length: 14 }, () => 0.1 + rng() * 0.68),
      });
    }
  }

  const edges: CortexEdge[] = [];
  const seen = new Set<string>();
  const addEdge = (from: number, to: number, kind: EdgeKind) => {
    if (from === to) return;
    const a = Math.min(from, to);
    const b = Math.max(from, to);
    const key = `${a}:${b}`;
    if (seen.has(key)) return;
    seen.add(key);
    edges.push({ a, b, kind });
    nodes[a].neighbors.add(b);
    nodes[b].neighbors.add(a);
    nodes[from].outCount++;
    nodes[to].inCount++;
  };
  for (const n of nodes) if (!n.isHub && n.parentHubIndex !== undefined) addEdge(n.index, n.parentHubIndex, "spoke");
  for (const [ia, ib] of data.bridges) {
    const a = hubById.get(ia);
    const b = hubById.get(ib);
    if (a && b) addEdge(a.index, b.index, a.domainId === b.domainId ? "hub" : "bridge");
  }
  for (const n of nodes) {
    if (edges.length >= maxEdges) break;
    if (n.isHub) continue;
    let best = -1;
    let bestD = 0.44;
    for (const o of nodes) {
      if (o.index === n.index || o.domainId !== n.domainId || n.neighbors.has(o.index)) continue;
      const d = dist(n.pos, o.pos);
      if (d < bestD) [best, bestD] = [o.index, d];
    }
    if (best !== -1) addEdge(n.index, best, "local");
  }
  const focus = data.focus ? (hubById.get(data.focus)?.index ?? 0) : 0;
  return { nodes, edges, hubById, domainHubs, focus };
}

/** Distance en sauts depuis le nœud focal : 0, 1, 2, ou 3 (au-delà). */
export function hopsFrom(g: CortexGraph, focus: number): Uint8Array {
  const hops = new Uint8Array(g.nodes.length).fill(3);
  if (!g.nodes[focus]) return hops;
  hops[focus] = 0;
  for (const n1 of g.nodes[focus].neighbors) hops[n1] = 1;
  for (const n1 of g.nodes[focus].neighbors) for (const n2 of g.nodes[n1].neighbors) if (hops[n2] > 2) hops[n2] = 2;
  return hops;
}

/** État de chaque arête : 2 = touche le focus, 1 = dans le voisinage à 2 sauts, 0 = hors voisinage. */
export function edgeStates(g: CortexGraph, hops: Uint8Array): Uint8Array {
  return Uint8Array.from(g.edges, (e) => {
    const ha = hops[e.a];
    const hb = hops[e.b];
    if ((ha === 0 && hb === 1) || (hb === 0 && ha === 1)) return 2;
    return ha <= 2 && hb <= 2 ? 1 : 0;
  });
}

/** Voisins à étiqueter (pôles d'abord, puis les plus connectés). */
export function labelNeighbors(g: CortexGraph, focus: number, max = 6): number[] {
  return Array.from(g.nodes[focus]?.neighbors ?? [])
    .sort((a, b) => {
      const na = g.nodes[a];
      const nb = g.nodes[b];
      if (na.isHub !== nb.isHub) return nb.isHub ? 1 : -1;
      return nb.neighbors.size - na.neighbors.size;
    })
    .slice(0, max);
}

/** Pôles lointains affichés en « fantômes ». */
export function ghostHubs(g: CortexGraph, focus: number, exclude: number[], max = 6): number[] {
  const ex = new Set([focus, ...exclude]);
  const f = g.nodes[focus].pos;
  return g.nodes
    .filter((n) => n.isHub && !ex.has(n.index))
    .sort((a, b) => dist(b.pos, f) - dist(a.pos, f))
    .slice(0, max)
    .map((n) => n.index);
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface LabelIn {
  /** Point projeté du nœud. */
  nx: number;
  ny: number;
  w: number;
  h: number;
}

/**
 * Place les étiquettes des voisins en éventail autour du réticule, sans chevauchement
 * (répulsion du réticule, de l'étiquette principale et entre cartes), dans les limites données.
 */
export function placeLabels(labels: LabelIn[], fx: number, fy: number, primary: Box, bounds: { minX: number; maxX: number; minY: number; maxY: number }): Box[] {
  const boxes = labels.map((l, i) => {
    let dx = l.nx - fx;
    let dy = l.ny - fy;
    let d = Math.hypot(dx, dy);
    if (d < 1) {
      const ang = (i / Math.max(1, labels.length)) * Math.PI * 2 + 0.6;
      dx = Math.cos(ang);
      dy = Math.sin(ang);
      d = 1;
    }
    const push = d < 85 ? 98 - d : 26;
    return { x: l.nx + (dx / d) * push - l.w / 2, y: l.ny + (dy / d) * push - l.h / 2, w: l.w, h: l.h };
  });
  const pad = 10;
  for (let iter = 0; iter < 10; iter++) {
    for (let i = 0; i < boxes.length; i++) {
      const a = boxes[i];
      const rdx = a.x + a.w / 2 - fx;
      const rdy = a.y + a.h / 2 - fy;
      const rd = Math.hypot(rdx, rdy) || 0.01;
      const minRet = 54 + Math.min(a.w, a.h) / 2;
      if (rd < minRet) {
        const f = (minRet - rd) * 0.55;
        a.x += (rdx / rd) * f;
        a.y += (rdy / rd) * f;
      }
      const oxP = Math.min(a.x + a.w + pad, primary.x + primary.w + pad) - Math.max(a.x, primary.x);
      const oyP = Math.min(a.y + a.h + pad, primary.y + primary.h + pad) - Math.max(a.y, primary.y);
      if (oxP > 0 && oyP > 0) {
        if (oyP < oxP) a.y += (a.y + a.h / 2 < primary.y + primary.h / 2 ? -oyP : oyP) * 0.65;
        else a.x += (a.x + a.w / 2 < primary.x + primary.w / 2 ? -oxP : oxP) * 0.65;
      }
      for (let j = i + 1; j < boxes.length; j++) {
        const b = boxes[j];
        const ox = Math.min(a.x + a.w + pad, b.x + b.w + pad) - Math.max(a.x, b.x);
        const oy = Math.min(a.y + a.h + pad, b.y + b.h + pad) - Math.max(a.y, b.y);
        if (ox > 0 && oy > 0) {
          if (oy < ox) {
            const s = oy * 0.52;
            if (a.y < b.y) [a.y, b.y] = [a.y - s, b.y + s];
            else [a.y, b.y] = [a.y + s, b.y - s];
          } else {
            const s = ox * 0.52;
            if (a.x < b.x) [a.x, b.x] = [a.x - s, b.x + s];
            else [a.x, b.x] = [a.x + s, b.x - s];
          }
        }
      }
      a.x = clamp(a.x, bounds.minX, Math.max(bounds.minX, bounds.maxX - a.w));
      a.y = clamp(a.y, bounds.minY, Math.max(bounds.minY, bounds.maxY - a.h));
    }
  }
  return boxes;
}

/** Tracé SVG de la courbe d'activité (ligne, aire) dans une boîte w × h. */
export function sparkPaths(values: number[], w = 280, h = 44): { line: string; area: string } {
  if (values.length < 2) return { line: "", area: "" };
  const line = values
    .map((v, i) => `${i === 0 ? "M" : "L"} ${((i / (values.length - 1)) * w).toFixed(1)} ${(h - 5 - clamp(v, 0, 1) * (h - 10)).toFixed(1)}`)
    .join(" ");
  return { line, area: `${line} L ${w} ${h} L 0 ${h} Z` };
}

// --- Données réelles : un domaine par coffre, ses pôles = dossiers d'arrivée des derniers jobs ---

/** Directions réparties sur un hémisphère (spirale de Fibonacci côté externe). */
function spread(i: number, n: number): [number, number, number] {
  const golden = Math.PI * (3 - Math.sqrt(5));
  const y = 0.85 - (i / Math.max(1, n - 1)) * 1.4;
  const r = Math.sqrt(Math.max(0, 1 - y * y));
  const th = i * golden;
  return [0.45 + Math.abs(Math.cos(th)) * r * 0.55, y, Math.sin(th) * r];
}

const ago = (iso: string, now: number) => {
  const m = Math.max(0, Math.round((now - new Date(iso).getTime()) / 60_000));
  return m < 60 ? `Il y a ${m} min` : m < 60 * 48 ? `Il y a ${Math.round(m / 60)} h` : `Il y a ${Math.round(m / 1440)} j`;
};

/**
 * Domaines dérivés de l'état réel : chaque coffre (`status.vaults`) devient un domaine,
 * ses jobs récents deviennent des notes (pôle = pipeline, satellite = fichier source).
 */
export function cortexFromVaults(vaults: [string, string, boolean][], jobs: Job[], now = Date.now()): CortexData {
  const sides = [1, -1];
  const domains: CortexDomain[] = vaults.map(([name, path], vi) => {
    const mine = jobs.filter((j) => (j.vault ?? vaults[0]?.[0]) === name);
    const groups = new Map<string, Job[]>();
    for (const j of mine) groups.set(j.pipeline, [...(groups.get(j.pipeline) ?? []), j]);
    const keys = groups.size ? [...groups.keys()] : ["Inbox"];
    const hubs: CortexHub[] = keys.slice(0, 8).map((k, i) => {
      const js = groups.get(k) ?? [];
      const last = js[0];
      return {
        id: `${name}:${k}`,
        label: `${name}/${k}`,
        short: k,
        dir: spread(i + vi * 3, keys.length + vaults.length * 3),
        excerpt: js.length ? `${js.length} fichier(s) traités par « ${k} » vers ${path}.` : `Coffre ${path} : rien d'ingéré pour l'instant.`,
        tags: [`#${name}`, `#${k.replace(/[^a-z0-9]/gi, "").toLowerCase()}`],
        sync: last ? ago(last.updated_at, now) : "—",
        edits: `+${js.filter((j) => j.state === "applied").length} appliqués`,
      };
    });
    return {
      id: name,
      name,
      short: name,
      regionLabel: sides[vi % 2] > 0 ? "Hémisphère droit" : "Hémisphère gauche",
      side: sides[vi % 2],
      hubs,
      satellites: mine.map((j) => `${j.pipeline}/${j.source.name}`),
    };
  });
  const bridges: [string, string][] = [];
  for (const d of domains) for (let i = 1; i < d.hubs.length; i++) bridges.push([d.hubs[0].id, d.hubs[i].id]);
  for (let i = 1; i < domains.length; i++) if (domains[i].hubs[0] && domains[0].hubs[0]) bridges.push([domains[0].hubs[0].id, domains[i].hubs[0].id]);
  return { domains, bridges, focus: domains[0]?.hubs[0]?.id, demo: false };
}

// --- Activité : un job qui avance allume « son » nœud ---

/** Nœud attitré d'un job (hachage stable de son identifiant). */
export function jobNode(id: string, n: number): number {
  let h = 2166136261;
  for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
  return (h >>> 0) % Math.max(1, n);
}

export type Spark = "advance" | "applied" | "failed";

/** Ce qui a bougé entre deux instantanés de la file : étape franchie, job appliqué ou en échec. */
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

/** Nœud d'un job : sa note quand elle existe dans le graphe (données réelles), sinon un nœud stable. */
export function nodeForJob(g: CortexGraph, job: Pick<Job, "id" | "vault" | "pipeline" | "source">): number {
  const stem = job.source.name.replace(/\.[^.]+$/, "").toLowerCase();
  const label = `${job.pipeline}/${job.source.name}`;
  const hit = g.nodes.find(
    (n) =>
      (!job.vault || n.domainId === job.vault) &&
      (n.label === label ||
        n.notePath?.toLowerCase().endsWith(stem) ||
        n.short.toLowerCase() === stem),
  );
  return hit ? hit.index : jobNode(job.id, g.nodes.length);
}

/** Courbe d'activité réelle sur 14 jours à partir des dates de modification des notes et des jobs. */
function realActivitySpark(timestamps: string[], now: number): number[] {
  const buckets = new Array<number>(14).fill(0);
  const dayMs = 86_400_000;
  for (const iso of timestamps) {
    const t = Date.parse(iso);
    if (Number.isNaN(t)) continue;
    const daysAgo = Math.floor((now - t) / dayMs);
    if (daysAgo >= 0 && daysAgo < 14) {
      buckets[13 - daysAgo]++;
    }
  }
  const max = Math.max(1, ...buckets);
  return buckets.map((b) => (b === 0 ? 0.06 : 0.14 + (b / max) * 0.84));
}

/** L'activité de l'inspecteur se met à jour indépendamment de la scène WebGL. */
export function cortexActivity(
  data: CortexGraphData,
  node: CortexNode,
  jobs: Pick<Job, "vault" | "updated_at">[],
  now = Date.now(),
): number[] {
  if (!node.real) return node.spark;
  const dates = data.nodes.flatMap((note) =>
    note.vault === node.vaultId && note.folder === node.folder && note.updated_at ? [note.updated_at] : [],
  );
  for (const job of jobs) if (job.vault === node.vaultId) dates.push(job.updated_at);
  return realActivitySpark(dates, now);
}

/**
 * Construit le graphe Option A depuis le vrai graphe des coffres (`Engine::cortex_graph`) :
 * - conserve une représentation cérébrale riche et symétrique (hémisphères gauche/droit + cervelet),
 * - place chaque dossier comme pôle cortical et chaque note réelle comme neurone autour de son dossier,
 * - relie les notes par leurs vrais `[[wikilinks]]` + rayons de dossier + ponts inter-lobes,
 * - zéro métrique fabriquée : vrais compteurs de liens, vrais mots, vraies dates et activité 14 j réelle.
 */
export function buildGraphFromReal(data: CortexGraphData, jobs: Job[], now = Date.now(), seed = 20261126): CortexGraph {
  const rng = mulberry32(seed ^ 0x5bd1e995);
  const nodes: CortexNode[] = [];
  const hubById = new Map<string, CortexNode>();
  const domainHubs = new Map<string, CortexNode[]>();
  const indexById = new Map<string, number>();

  const vaultOrder = data.vaults.length
    ? data.vaults
    : Array.from(new Set(data.nodes.map((n) => n.vault))).map((id) => ({ id, name: id, path: id, note_count: 0 }));
  const vaultIndex = new Map(vaultOrder.map((v, i) => [v.id, i]));
  const vaultNameById = new Map(vaultOrder.map((v) => [v.id, v.name || v.id]));
  const singleVault = vaultOrder.length <= 1;

  // Groupe les notes par (coffre, dossier) afin de répartir les lobes harmonieusement sur les 2 hémisphères.
  const folderGroups = new Map<string, typeof data.nodes>();
  for (const n of data.nodes) {
    const key = `${n.vault}::${n.folder}`;
    const list = folderGroups.get(key) ?? [];
    list.push(n);
    folderGroups.set(key, list);
  }
  const folderKeys = Array.from(folderGroups.keys());
  const folderAnchor = new Map<string, { dir: [number, number, number]; side: number; part: Part; region: string; hubIdx: number }>();

  // Activité 14 jours réelle par (coffre, dossier) + jobs du coffre.
  const folderDates = new Map<string, string[]>();
  for (const n of data.nodes) {
    if (!n.updated_at) continue;
    const k = `${n.vault}::${n.folder}`;
    const arr = folderDates.get(k) ?? [];
    arr.push(n.updated_at);
    folderDates.set(k, arr);
  }
  for (const j of jobs) {
    if (!j.vault) continue;
    for (const fk of folderKeys) {
      if (fk.startsWith(`${j.vault}::`)) {
        const arr = folderDates.get(fk) ?? [];
        arr.push(j.updated_at);
        folderDates.set(fk, arr);
      }
    }
  }

  // 1) Place d'abord les pôles (1 pôle principal par dossier + MOCs explicites) sur la silhouette corticale.
  folderKeys.forEach((fk, fi) => {
    const group = folderGroups.get(fk)!;
    const vi = vaultIndex.get(group[0].vault) ?? 0;
    // Avec 1 seul coffre, alterne gauche/droite par dossier pour remplir les deux hémisphères du cerveau.
    const side = singleVault ? (fi % 2 === 0 ? 1 : -1) : vi % 2 === 0 ? 1 : -1;
    const part: Part = fi >= 6 && fi % 5 === 4 ? "cerebellum" : "cortex";
    const dir = spread(fi, Math.max(folderKeys.length, 6));
    const region = part === "cerebellum" ? "Cervelet" : side > 0 ? "Hémisphère droit" : "Hémisphère gauche";

    // Choisit le pôle principal du dossier (is_hub en tête).
    const hubSrc = group.find((n) => n.is_hub) ?? group[0];
    const spark = realActivitySpark(folderDates.get(fk) ?? [], now);
    const hubIdx = nodes.length;
    const hubPos = projectDirection(dir, part === "cortex" ? side : 0, part, 0.975);
    const hubNode: CortexNode = {
      index: hubIdx,
      id: hubSrc.id,
      label: hubSrc.title || hubSrc.path,
      short: hubSrc.title || hubSrc.path.split("/").pop() || hubSrc.path,
      domainId: hubSrc.vault,
      domainName: vaultNameById.get(hubSrc.vault) ?? hubSrc.vault,
      regionLabel: `${hubSrc.folder} · ${region}`,
      isHub: true,
      pos: hubPos,
      excerpt: hubSrc.excerpt,
      tags: hubSrc.tags,
      sync: hubSrc.updated_at ? ago(hubSrc.updated_at, now) : "—",
      edits: `${hubSrc.words} mots`,
      neighbors: new Set(),
      inCount: hubSrc.in_links,
      outCount: hubSrc.out_links,
      spark,
      vaultId: hubSrc.vault,
      notePath: hubSrc.path,
      folder: hubSrc.folder,
      words: hubSrc.words,
      real: true,
    };
    nodes.push(hubNode);
    hubById.set(hubNode.id, hubNode);
    indexById.set(hubNode.id, hubIdx);
    const dList = domainHubs.get(hubNode.domainId) ?? [];
    dList.push(hubNode);
    domainHubs.set(hubNode.domainId, dList);
    folderAnchor.set(fk, { dir, side, part, region, hubIdx });
  });

  // 2) Place toutes les autres notes réelles en grappes corticales denses autour du pôle de leur dossier.
  for (const fk of folderKeys) {
    const group = folderGroups.get(fk)!;
    const anchor = folderAnchor.get(fk)!;
    const parent = nodes[anchor.hubIdx];
    const spark = realActivitySpark(folderDates.get(fk) ?? [], now);
    for (const src of group) {
      if (indexById.has(src.id)) continue;
      const jitter: [number, number, number] = [
        anchor.dir[0] + (rng() - 0.5) * 0.62,
        anchor.dir[1] + (rng() - 0.5) * 0.58,
        anchor.dir[2] + (rng() - 0.5) * 0.62,
      ];
      const pos = projectDirection(jitter, anchor.part === "cortex" ? anchor.side : 0, anchor.part, 0.905 + rng() * 0.08);
      if (dist(pos, parent.pos) < 0.09) {
        pos.x += (rng() - 0.5) * 0.14;
        pos.y += (rng() - 0.5) * 0.14;
        pos.z += (rng() - 0.5) * 0.14;
      }
      const idx = nodes.length;
      const node: CortexNode = {
        index: idx,
        id: src.id,
        label: src.title || src.path,
        short: src.title || src.path.split("/").pop() || src.path,
        domainId: src.vault,
        domainName: vaultNameById.get(src.vault) ?? src.vault,
        regionLabel: `${src.folder} · ${anchor.region}`,
        isHub: src.is_hub,
        parentHubIndex: parent.index,
        pos,
        excerpt: src.excerpt,
        tags: src.tags,
        sync: src.updated_at ? ago(src.updated_at, now) : "—",
        edits: `${src.words} mots`,
        neighbors: new Set(),
        inCount: src.in_links,
        outCount: src.out_links,
        spark,
        vaultId: src.vault,
        notePath: src.path,
        folder: src.folder,
        words: src.words,
        real: true,
      };
      nodes.push(node);
      indexById.set(node.id, idx);
      if (src.is_hub) {
        hubById.set(node.id, node);
        const dList = domainHubs.get(node.domainId) ?? [];
        dList.push(node);
        domainHubs.set(node.domainId, dList);
      }
    }
  }

  // 3) Arêtes : vrais wikilinks en priorité, puis rayons de dossier et ponts structurants inter-lobes
  //    (les compteurs `inCount`/`outCount` restent strictement les vrais wikilinks du coffre).
  const edges: CortexEdge[] = [];
  const seen = new Set<string>();
  const linkVisual = (from: number, to: number, kind: EdgeKind) => {
    if (from === to) return;
    const a = Math.min(from, to);
    const b = Math.max(from, to);
    const key = `${a}:${b}`;
    if (seen.has(key)) return;
    seen.add(key);
    edges.push({ a, b, kind });
    nodes[a].neighbors.add(b);
    nodes[b].neighbors.add(a);
  };

  for (const e of data.edges) {
    const a = indexById.get(e.from);
    const b = indexById.get(e.to);
    if (a === undefined || b === undefined) continue;
    const sameFolder = nodes[a].folder === nodes[b].folder && nodes[a].domainId === nodes[b].domainId;
    linkVisual(a, b, sameFolder ? "local" : "bridge");
  }
  for (const n of nodes) {
    if (n.parentHubIndex !== undefined) {
      linkVisual(n.index, n.parentHubIndex, "spoke");
    }
  }
  // Relie les pôles corticaux d'un même coffre (et le premier pôle entre coffres) pour un maillage cérébral continu.
  const hubs = Array.from(hubById.values());
  for (let i = 1; i < hubs.length; i++) {
    const sameVault = hubs[i].domainId === hubs[0].domainId;
    linkVisual(hubs[0].index, hubs[i].index, sameVault ? "hub" : "bridge");
  }

  return { nodes, edges, hubById, domainHubs, focus: 0 };
}
