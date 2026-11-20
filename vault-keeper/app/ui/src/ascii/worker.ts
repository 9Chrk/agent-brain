// Web Worker : rend le fond ASCII dans un OffscreenCanvas (le thread UI reste fluide).
/// <reference lib="webworker" />
import { cell, glyph, DEFAULT_STATE, frameInterval, type SceneState } from "./engine";

type Msg =
  | { type: "init"; canvas: OffscreenCanvas; width: number; height: number; dpr: number; color: string; hot: string; font: string }
  | { type: "resize"; width: number; height: number; dpr: number }
  | { type: "state"; state: Partial<SceneState> }
  | { type: "theme"; color: string; hot: string }
  | { type: "visibility"; visible: boolean; reducedMotion: boolean; onBattery: boolean };

let ctx: OffscreenCanvasRenderingContext2D | null = null;
let canvas: OffscreenCanvas | null = null;
let W = 0, H = 0, DPR = 1, color = "#888", hot = "#a8f", font = "monospace";
let state: SceneState = { ...DEFAULT_STATE };
let visible = true, reduced = false, battery = false;
let last = 0;
const t0 = performance.now();
const CELL_W = 9, CELL_H = 16;

function draw(now: number) {
  if (!ctx || !canvas) return;
  const t = (now - t0) / 1000;
  const cols = Math.ceil(W / CELL_W), rows = Math.ceil(H / CELL_H);
  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.clearRect(0, 0, W, H);
  ctx.font = `12px ${font}`;
  ctx.textBaseline = "top";
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const v = cell(c, r, cols, rows, t, state);
      if (v < 0.09) continue;
      ctx.fillStyle = v > 0.82 ? hot : color;
      ctx.fillText(glyph(v), c * CELL_W, r * CELL_H);
    }
  }
}

function loop(now: number) {
  const interval = frameInterval(state.mode, reduced, battery);
  if (visible && interval !== Infinity && now - last >= interval) {
    last = now;
    draw(now);
  }
  requestAnimationFrame(loop);
}

self.onmessage = (e: MessageEvent<Msg>) => {
  const m = e.data;
  switch (m.type) {
    case "init":
      canvas = m.canvas;
      ({ width: W, height: H, dpr: DPR, color, hot, font } = m);
      canvas.width = W * DPR;
      canvas.height = H * DPR;
      ctx = canvas.getContext("2d");
      draw(performance.now());
      requestAnimationFrame(loop);
      break;
    case "resize":
      ({ width: W, height: H, dpr: DPR } = m);
      if (canvas) {
        canvas.width = W * DPR;
        canvas.height = H * DPR;
      }
      draw(performance.now());
      break;
    case "state":
      state = { ...state, ...m.state };
      draw(performance.now()); // une image immédiate (utile en pause / mouvement réduit)
      break;
    case "theme":
      color = m.color;
      hot = m.hot;
      draw(performance.now());
      break;
    case "visibility":
      visible = m.visible;
      reduced = m.reducedMotion;
      battery = m.onBattery;
      break;
  }
};
