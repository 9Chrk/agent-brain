// Web Worker : rend le fond ASCII dans un OffscreenCanvas (le thread UI reste fluide).
// Champ de base (engine.ts) + effets réactifs (fx.ts) : sillage, ondes, aura, balayage, flux.
/// <reference lib="webworker" />
import { cell, glyph, DEFAULT_STATE, frameInterval, type SceneState } from "./engine";
import { EMPTY_FX, alienGlyph, fxActive, fxAt, pruneRipples, pushTrail, type Fx, type RippleKind } from "./fx";

type Msg =
  | { type: "init"; canvas: OffscreenCanvas; width: number; height: number; dpr: number; color: string; hot: string; hot2: string; font: string }
  | { type: "resize"; width: number; height: number; dpr: number }
  | { type: "state"; state: Partial<SceneState> }
  | { type: "theme"; color: string; hot: string; hot2: string }
  | { type: "visibility"; visible: boolean; reducedMotion: boolean; onBattery: boolean }
  | { type: "pointer"; x: number; y: number }
  | { type: "ripple"; x: number; y: number; kind: RippleKind }
  | { type: "focus"; rect: { x0: number; y0: number; x1: number; y1: number } | null }
  | { type: "sweep" };

let ctx: OffscreenCanvasRenderingContext2D | null = null;
let canvas: OffscreenCanvas | null = null;
let W = 0, H = 0, DPR = 1, color = "#888", hot = "#a8f", hot2 = "#fff", font = "monospace";
let state: SceneState = { ...DEFAULT_STATE };
let fx: Fx = { ...EMPTY_FX };
let visible = true, reduced = false, battery = false;
let last = 0;
const t0 = performance.now();
const CELL_W = 9, CELL_H = 16;
const now = () => (performance.now() - t0) / 1000;

// tampons réutilisés (pas d'allocation par image)
const tiers: { g: string[]; x: number[]; y: number[] }[] = [0, 1, 2].map(() => ({ g: [], x: [], y: [] }));

function draw(ms: number) {
  if (!ctx || !canvas) return;
  const t = (ms - t0) / 1000;
  const cols = Math.ceil(W / CELL_W), rows = Math.ceil(H / CELL_H);
  fx.w = W;
  fx.h = H;
  fx.stream = state.mode === "llm" ? Math.max(1, Math.min(state.tokensPerSec / 40, 4)) : 0;
  const withFx = !reduced;
  for (const tr of tiers) tr.g.length = tr.x.length = tr.y.length = 0;

  for (let r = 0; r < rows; r++) {
    const py = r * CELL_H + CELL_H / 2;
    for (let c = 0; c < cols; c++) {
      let v = cell(c, r, cols, rows, t, state);
      let e = 0;
      let g: string;
      if (withFx) {
        const f = fxAt(c * CELL_W + CELL_W / 2, py, c, r, t, fx);
        v = Math.min(1, v + f.v);
        e = f.e;
        if (v < 0.09) continue;
        g = f.alien ? alienGlyph(c, r, t) : glyph(v);
      } else {
        if (v < 0.09) continue;
        g = glyph(v);
      }
      const tier = e > 0.55 ? 2 : e > 0.18 || v > 0.82 ? 1 : 0;
      const tr = tiers[tier];
      tr.g.push(g);
      tr.x.push(c * CELL_W);
      tr.y.push(r * CELL_H);
    }
  }

  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.clearRect(0, 0, W, H);
  ctx.font = `12px ${font}`;
  ctx.textBaseline = "top";
  const fills = [color, hot, hot2];
  for (let i = 0; i < 3; i++) {
    const tr = tiers[i];
    ctx.fillStyle = fills[i];
    for (let k = 0; k < tr.g.length; k++) ctx.fillText(tr.g[k], tr.x[k], tr.y[k]);
  }
}

function loop(ms: number) {
  const t = (ms - t0) / 1000;
  let interval = frameInterval(state.mode, reduced, battery);
  // champ figé (pause) : les effets de la souris restent vivants
  if (interval === Infinity && !reduced && fxActive(fx, t)) interval = 1000 / 30;
  if (visible && interval !== Infinity && ms - last >= interval) {
    last = ms;
    fx.ripples = pruneRipples(fx.ripples, t);
    draw(ms);
  }
  requestAnimationFrame(loop);
}

function size(w: number, h: number, dpr: number) {
  W = w;
  H = h;
  DPR = dpr;
  if (canvas) {
    canvas.width = W * DPR;
    canvas.height = H * DPR;
  }
}

self.onmessage = (e: MessageEvent<Msg>) => {
  const m = e.data;
  switch (m.type) {
    case "init":
      canvas = m.canvas;
      ({ color, hot, hot2, font } = m);
      size(m.width, m.height, m.dpr);
      ctx = canvas.getContext("2d");
      draw(performance.now());
      requestAnimationFrame(loop);
      break;
    case "resize":
      size(m.width, m.height, m.dpr);
      draw(performance.now());
      break;
    case "state":
      state = { ...state, ...m.state };
      draw(performance.now()); // une image immédiate (utile en pause / mouvement réduit)
      break;
    case "theme":
      ({ color, hot, hot2 } = m);
      draw(performance.now());
      break;
    case "visibility":
      visible = m.visible;
      reduced = m.reducedMotion;
      battery = m.onBattery;
      break;
    case "pointer":
      fx.trail = pushTrail(fx.trail, m.x, m.y, now());
      break;
    case "ripple":
      fx.ripples = [...pruneRipples(fx.ripples, now()), { x: m.x, y: m.y, t: now(), kind: m.kind }].slice(-12);
      break;
    case "focus":
      fx.focus = m.rect ? { ...m.rect, t: now() } : null;
      break;
    case "sweep":
      fx.sweepAt = now();
      break;
  }
};
