// Web Worker : rend le fond ASCII dans un OffscreenCanvas (le thread UI reste fluide).
// Champ de base (engine.ts) + effets réactifs (fx.ts) + masque de lisibilité (mask.ts).
// Coût : voir docs/extending/ascii.md (chiffres avant / après, méthode de mesure).
/// <reference lib="webworker" />
import { cellP, params, RAMP, DEFAULT_STATE, frameInterval, type SceneState } from "./engine";
import { ALIEN, EMPTY_FX, alienGlyph, fxActive, fxAt, pruneRipples, pushTrail, type Fx, type FxCell, type RippleKind } from "./fx";
import { buildMask, type Rect } from "./mask";

type Msg =
  | { type: "init"; canvas: OffscreenCanvas; width: number; height: number; dpr: number; color: string; hot: string; hot2: string; font: string; visible: boolean; reducedMotion: boolean }
  | { type: "resize"; width: number; height: number; dpr: number }
  | { type: "state"; state: Partial<SceneState> }
  | { type: "theme"; color: string; hot: string; hot2: string }
  | { type: "visibility"; visible: boolean; reducedMotion: boolean; onBattery: boolean }
  | { type: "pointer"; x: number; y: number }
  | { type: "ripple"; x: number; y: number; kind: RippleKind }
  | { type: "focus"; rect: { x0: number; y0: number; x1: number; y1: number } | null }
  | { type: "mask"; rects: Rect[] }
  | { type: "sweep" }
  | { type: "stats" };

let ctx: OffscreenCanvasRenderingContext2D | null = null;
let canvas: OffscreenCanvas | null = null;
let W = 0, H = 0, DPR = 1, color = "#888", hot = "#a8f", hot2 = "#fff", font = "monospace";
let state: SceneState = { ...DEFAULT_STATE };
const fx: Fx = { ...EMPTY_FX, trail: [], ripples: [] };
let visible = true, reduced = false, battery = false;
let last = 0;
let fxWasLive = false;
const t0 = performance.now();
const CELL_W = 9, CELL_H = 16;
/** Intensité globale du champ de base (le fond est un décor, pas un sujet). */
const INTENSITY = 0.8;
const THRESHOLD = 0.09;
const now = () => (performance.now() - t0) / 1000;

// ---- grille, masque et tampons (réalloués seulement au redimensionnement)
let cols = 0, rows = 0;
let rects: Rect[] = [];
let mask: Float32Array | null = null;
const tierPos: Int32Array[] = [new Int32Array(0), new Int32Array(0), new Int32Array(0)];
const tierGlyph: Uint8Array[] = [new Uint8Array(0), new Uint8Array(0), new Uint8Array(0)];
const tierLen = [0, 0, 0];
const scratch: FxCell = { v: 0, e: 0, alien: false };

function layout() {
  cols = Math.ceil(W / CELL_W);
  rows = Math.ceil(H / CELL_H);
  const n = cols * rows;
  for (let i = 0; i < 3; i++) {
    if (tierPos[i].length < n) {
      tierPos[i] = new Int32Array(n);
      tierGlyph[i] = new Uint8Array(n);
    }
  }
  mask = rects.length ? buildMask(cols, rows, CELL_W, CELL_H, rects, undefined, mask ?? undefined) : null;
}

// ---- atlas de glyphes : chaque glyphe × couleur pré-rendu une fois → drawImage (bien moins
// cher que fillText, qui remet en forme le texte à chaque appel).
const CHARS = RAMP.slice(1) + ALIEN; // l'espace n'est jamais dessiné
const GI = new Map<string, number>([...CHARS].map((c, i) => [c, i]));
const SPRITE_W = 12, SPRITE_H = CELL_H; // marge : certains glyphes débordent de 9 px
let atlas: OffscreenCanvas | null = null;

function buildAtlas() {
  const n = CHARS.length;
  atlas = new OffscreenCanvas(Math.ceil(n * SPRITE_W * DPR), Math.ceil(3 * SPRITE_H * DPR));
  const a = atlas.getContext("2d");
  if (!a) return;
  a.setTransform(DPR, 0, 0, DPR, 0, 0);
  a.font = `12px ${font}`;
  a.textBaseline = "top";
  const fills = [color, hot, hot2];
  for (let tier = 0; tier < 3; tier++) {
    a.fillStyle = fills[tier];
    for (let i = 0; i < n; i++) a.fillText(CHARS[i], i * SPRITE_W, tier * SPRITE_H);
  }
}

const RAMP_IDX = [...RAMP].map((c) => (c === " " ? -1 : GI.get(c)!));
const glyphIndex = (v: number) => RAMP_IDX[Math.min(RAMP.length - 1, Math.floor(v * RAMP.length))];

const perf: number[] = [];

function draw(ms: number, fxLive: boolean) {
  if (!ctx || !canvas) return;
  const s0 = performance.now();
  const t = (ms - t0) / 1000;
  fx.w = W;
  fx.h = H;
  fx.stream = state.mode === "llm" ? Math.max(1, Math.min(state.tokensPerSec / 40, 4)) : 0;
  const p = params(state);
  tierLen[0] = tierLen[1] = tierLen[2] = 0;

  for (let r = 0; r < rows; r++) {
    const py = r * CELL_H + CELL_H / 2;
    const rowBase = r * cols;
    for (let c = 0; c < cols; c++) {
      const m = mask ? mask[rowBase + c] : 1;
      if (m === 0) continue; // sous le contenu : rien à calculer
      let v = cellP(c, r, cols, rows, t, state, p) * INTENSITY;
      let e = 0;
      let gi: number;
      if (fxLive) {
        const f = fxAt(c * CELL_W + CELL_W / 2, py, c, r, t, fx, scratch);
        v = Math.min(1, v + f.v) * m;
        e = f.e * m;
        if (v < THRESHOLD) continue;
        gi = f.alien ? GI.get(alienGlyph(c, r, t))! : glyphIndex(v);
      } else {
        v *= m;
        if (v < THRESHOLD) continue;
        gi = glyphIndex(v);
      }
      if (gi < 0) continue;
      const tier = e > 0.55 ? 2 : e > 0.18 || v > 0.85 ? 1 : 0;
      const k = tierLen[tier]++;
      tierPos[tier][k] = rowBase + c;
      tierGlyph[tier][k] = gi;
    }
  }

  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.clearRect(0, 0, W, H);
  if (atlas) {
    const sw = SPRITE_W * DPR, sh = SPRITE_H * DPR;
    for (let tier = 0; tier < 3; tier++) {
      const pos = tierPos[tier], gl = tierGlyph[tier], sy = tier * sh;
      for (let k = 0, n = tierLen[tier]; k < n; k++) {
        const i = pos[k];
        const row = (i / cols) | 0;
        ctx.drawImage(atlas, gl[k] * sw, sy, sw, sh, (i - row * cols) * CELL_W, row * CELL_H, SPRITE_W, SPRITE_H);
      }
    }
  }
  perf.push(performance.now() - s0);
  if (perf.length > 240) perf.shift();
}

let raf = 0;

function wake() {
  if (!raf && visible && canvas) raf = requestAnimationFrame(loop);
}

function loop(ms: number) {
  raf = 0;
  if (!visible) return;
  const t = (ms - t0) / 1000;
  const fxLive = !reduced && fxActive(fx, t);
  const interval = frameInterval(state.mode, reduced, battery, fxLive);
  // tolérance de 4 ms : sinon à 60 Hz on rate une image sur deux et 30 fps tombent à 20
  if (ms - last >= interval - 4) {
    last = ms;
    fx.ripples = pruneRipples(fx.ripples, t);
    draw(ms, fxLive);
  } else if (fxWasLive && !fxLive) {
    // dernier effet éteint en champ figé : une image propre, puis repos complet
    draw(ms, false);
  }
  fxWasLive = fxLive;
  if (interval < Infinity || fxLive) {
    raf = requestAnimationFrame(loop);
  }
}

function redraw() {
  const ms = performance.now();
  draw(ms, !reduced && fxActive(fx, (ms - t0) / 1000));
}

function size(w: number, h: number, dpr: number) {
  W = w;
  H = h;
  DPR = dpr;
  if (canvas) {
    canvas.width = W * DPR;
    canvas.height = H * DPR;
  }
  layout();
  buildAtlas();
}

self.onmessage = (e: MessageEvent<Msg>) => {
  const m = e.data;
  switch (m.type) {
    case "init":
      canvas = m.canvas;
      ({ color, hot, hot2, font } = m);
      visible = m.visible;
      reduced = m.reducedMotion;
      ctx = canvas.getContext("2d");
      size(m.width, m.height, m.dpr);
      break;
    case "resize":
      size(m.width, m.height, m.dpr);
      if (visible) redraw();
      break;
    case "state":
      state = { ...state, ...m.state };
      if (visible) redraw(); // une image immédiate (utile en pause / mouvement réduit)
      wake();
      break;
    case "theme":
      ({ color, hot, hot2 } = m);
      buildAtlas();
      if (visible) redraw();
      break;
    case "mask":
      rects = m.rects;
      mask = rects.length ? buildMask(cols, rows, CELL_W, CELL_H, rects, undefined, mask ?? undefined) : null;
      if (visible) redraw();
      break;
    case "visibility":
      visible = m.visible;
      reduced = m.reducedMotion;
      battery = m.onBattery;
      if (visible) {
        redraw();
        wake();
      } else {
        cancelAnimationFrame(raf);
        raf = 0;
        fx.trail = [];
        fx.ripples = [];
        fx.focus = null;
        fx.sweepAt = EMPTY_FX.sweepAt;
        fxWasLive = false;
      }
      break;
    case "pointer":
      fx.trail = pushTrail(fx.trail, m.x, m.y, now());
      wake();
      break;
    case "ripple":
      fx.ripples = [...pruneRipples(fx.ripples, now()), { x: m.x, y: m.y, t: now(), kind: m.kind }].slice(-12);
      wake();
      break;
    case "focus":
      fx.focus = m.rect ? { ...m.rect, t: now() } : null;
      wake();
      break;
    case "sweep":
      fx.sweepAt = now();
      wake();
      break;
    case "stats": {
      const v = [...perf].sort((a, b) => a - b);
      perf.length = 0; // fenêtre suivante
      self.postMessage({ type: "stats", frames: v.length, median: v[v.length >> 1] ?? 0, p95: v[Math.floor(v.length * 0.95)] ?? 0, cells: cols * rows });
      break;
    }
  }
};
