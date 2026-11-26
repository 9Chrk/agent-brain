import { useEffect, useMemo, useRef } from "react";
import type { Job } from "../../ipc/api";
import { glyphFor, jobNode, layout, makeBrain, nodeGlow, snapshot, sparkLevel, sparks, type Cell, type Spark } from "./brain";

const FPS = 30;
const FONT_PX = 12;

interface Live {
  node: number;
  kind: Spark;
  at: number;
}

/**
 * Cerveau ASCII : un seul canvas, ≤ 30 images/s, en pause quand la fenêtre est masquée
 * ou le cerveau hors écran, image fixe si `prefers-reduced-motion`.
 * Les traits sont pré-rendus une fois par taille ; chaque image ne redessine que les nœuds.
 */
export function BrainCanvas({ jobs }: { jobs: Job[] }) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const graph = useMemo(() => makeBrain(130, 11), []);
  const live = useRef<Live[]>([]);
  const running = useRef<Set<number>>(new Set());
  const prev = useRef<Map<string, string> | null>(null);
  const kick = useRef<() => void>(() => {});

  // Jobs → activations : une étape franchie allume un nœud, une application fait une onde.
  useEffect(() => {
    const n = graph.nodes.length;
    const now = performance.now() / 1000;
    if (prev.current) for (const s of sparks(prev.current, jobs)) live.current.push({ node: jobNode(s.id, n), kind: s.kind, at: now });
    prev.current = snapshot(jobs);
    running.current = new Set(jobs.filter((j) => j.state === "running").map((j) => jobNode(j.id, n)));
    live.current = live.current.filter((l) => now - l.at < 4).slice(-40);
    kick.current();
  }, [jobs, graph]);

  useEffect(() => {
    const el = canvas.current;
    const box = host.current;
    const ctx = el?.getContext("2d");
    if (!el || !box || !ctx) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    const font = `${FONT_PX}px ${getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim() || "monospace"}`;

    let cw = 7;
    let ch = 15;
    let cols = 0;
    let rows = 0;
    let dpr = 1;
    let cells: { c: number; r: number }[] = [];
    let edgeCells: Cell[][] = [];
    let edgesOf: number[][] = [];
    let base: HTMLCanvasElement | null = null;
    let halo: HTMLCanvasElement | null = null;
    let colors = { faint: "#6c6680", fg: "#a39db8", accent: "#a78bfa", accent2: "#e0aaff", danger: "#ff8a98", ok: "#5ee6a8" };

    const readColors = () => {
      const s = getComputedStyle(document.documentElement);
      const v = (k: string, d: string) => s.getPropertyValue(k).trim() || d;
      colors = { faint: v("--fg-faint", colors.faint), fg: v("--fg-muted", colors.fg), accent: v("--accent", colors.accent), accent2: v("--accent-2", colors.accent2), danger: v("--danger", colors.danger), ok: v("--ok", colors.ok) };
    };

    const build = () => {
      readColors();
      const r = box.getBoundingClientRect();
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      el.width = Math.max(1, Math.round(r.width * dpr));
      el.height = Math.max(1, Math.round(r.height * dpr));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.font = font;
      cw = ctx.measureText("M").width || 7;
      ch = Math.round(FONT_PX * 1.3);
      cols = Math.floor(r.width / cw);
      rows = Math.floor(r.height / ch);
      const l = layout(graph, cols, rows, ch / cw);
      cells = l.cells;
      edgeCells = l.edges;
      edgesOf = graph.nodes.map(() => []);
      graph.edges.forEach(([a, b], i) => {
        edgesOf[a].push(i);
        edgesOf[b].push(i);
      });
      // couche fixe : les liaisons, en traits fins et discrets
      base = document.createElement("canvas");
      base.width = el.width;
      base.height = el.height;
      const b = base.getContext("2d")!;
      b.setTransform(dpr, 0, 0, dpr, 0, 0);
      b.font = font;
      b.textBaseline = "middle";
      b.textAlign = "center";
      const put = (p: Cell) => b.fillText(p.ch, (p.c + 0.5) * cw, (p.r + 0.5) * ch);
      b.fillStyle = colors.faint;
      b.globalAlpha = 0.5;
      l.outline.forEach(put);
      b.globalAlpha = 0.4;
      l.sulci.forEach(put);
      b.globalAlpha = 0.32;
      for (const e of edgeCells) e.forEach(put);
      // halo pré-rendu (dégradé radial), réutilisé par drawImage : pas de shadowBlur coûteux
      halo = document.createElement("canvas");
      const hs = 64;
      halo.width = halo.height = hs;
      const h = halo.getContext("2d")!;
      const grd = h.createRadialGradient(hs / 2, hs / 2, 0, hs / 2, hs / 2, hs / 2);
      grd.addColorStop(0, colors.accent);
      grd.addColorStop(0.35, colors.accent + "55");
      grd.addColorStop(1, "transparent");
      h.fillStyle = grd;
      h.fillRect(0, 0, hs, hs);
    };

    const frame = (t: number) => {
      if (!base || !halo) return;
      const r = el.width / dpr;
      ctx.clearRect(0, 0, r, el.height / dpr);
      ctx.globalAlpha = 1;
      ctx.drawImage(base, 0, 0, r, el.height / dpr);
      // niveau d'activation par nœud (le nœud, puis ses voisins, puis les voisins des voisins)
      const lit = new Float32Array(graph.nodes.length);
      const tone = new Array<Spark | undefined>(graph.nodes.length);
      for (const l of live.current) {
        const age = t - l.at;
        const bump = (i: number, hop: 0 | 1 | 2) => {
          const v = sparkLevel(l.kind, age, hop);
          if (v > lit[i]) {
            lit[i] = v;
            tone[i] = l.kind;
          }
        };
        bump(l.node, 0);
        for (const a of graph.adj[l.node]) {
          bump(a, 1);
          for (const b2 of graph.adj[a]) if (b2 !== l.node) bump(b2, 2);
        }
      }
      running.current.forEach((i) => {
        const v = 0.22 + 0.12 * Math.sin(t * 4);
        if (v > lit[i]) lit[i] = v;
      });
      ctx.font = font;
      ctx.textBaseline = "middle";
      ctx.textAlign = "center";
      // liaisons parcourues par une activation : on les ravive
      const hotEdges = new Map<number, number>();
      lit.forEach((v, i) => {
        if (v > 0.12) for (const e of edgesOf[i]) hotEdges.set(e, Math.max(hotEdges.get(e) ?? 0, v));
      });
      ctx.fillStyle = colors.accent;
      hotEdges.forEach((v, e) => {
        ctx.globalAlpha = Math.min(0.9, v);
        for (const p of edgeCells[e]) ctx.fillText(p.ch, (p.c + 0.5) * cw, (p.r + 0.5) * ch);
      });
      // nœuds : halo + glyphe fin
      graph.nodes.forEach((n, i) => {
        const g = nodeGlow(n, t, lit[i]);
        const x = (cells[i].c + 0.5) * cw;
        const y = (cells[i].r + 0.5) * ch;
        if (g > 0.42) {
          const s = (10 + n.weight * 14 + lit[i] * 40) * 1.4;
          ctx.globalAlpha = Math.min(0.85, (g - 0.35) * 1.1);
          ctx.drawImage(halo!, x - s / 2, y - s / 2, s, s);
        }
        ctx.globalAlpha = 0.35 + g * 0.65;
        ctx.fillStyle = tone[i] === "failed" && lit[i] > 0.1 ? colors.danger : lit[i] > 0.3 ? colors.accent2 : g > 0.5 ? colors.accent : colors.fg;
        ctx.fillText(glyphFor(g), x, y);
      });
      ctx.globalAlpha = 1;
    };

    let raf = 0;
    let last = 0;
    let visible = true;
    const loop = (ms: number) => {
      raf = 0;
      if (!visible || document.hidden) return;
      if (ms - last >= 1000 / FPS - 1) {
        last = ms;
        frame(ms / 1000);
      }
      if (!reduced.matches) raf = requestAnimationFrame(loop);
    };
    const start = () => {
      if (reduced.matches) {
        frame(performance.now() / 1000);
        return;
      }
      if (!raf) raf = requestAnimationFrame(loop);
    };
    kick.current = start;

    build();
    start();
    const ro = new ResizeObserver(() => {
      build();
      frame(performance.now() / 1000);
    });
    ro.observe(box);
    const io = new IntersectionObserver(([e]) => {
      visible = e.isIntersecting;
      if (visible) start();
    });
    io.observe(box);
    const onVis = () => !document.hidden && start();
    const onTheme = () => {
      build();
      start();
    };
    document.addEventListener("visibilitychange", onVis);
    dark.addEventListener("change", onTheme);
    reduced.addEventListener("change", onTheme);
    return () => {
      cancelAnimationFrame(raf);
      kick.current = () => {};
      ro.disconnect();
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
      dark.removeEventListener("change", onTheme);
      reduced.removeEventListener("change", onTheme);
    };
  }, [graph]);

  return (
    <div ref={host} className="brain" role="img" aria-label={`Cerveau de tes coffres : ${graph.nodes.length} nœuds reliés, qui s'allument quand un fichier avance.`}>
      <canvas ref={canvas} />
    </div>
  );
}
