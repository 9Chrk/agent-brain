// Web Worker : fond « gravure » de l'écran Recherche, rendu dans un OffscreenCanvas.
// Les trois plans sont tracés une fois en glyphes (au redimensionnement / changement
// de teinte) ; chaque image ne fait que les composer (parallaxe), faire scintiller
// les étoiles et éclairer les glyphes sous le curseur. 30 images/s au plus.
/// <reference lib="webworker" />
import { glyphFor, inkOf, mix, parseHex, quantize } from "./glyphs";
import { buildScene, parallax, twinkle, type Layer, type Scene } from "./scene";

export type EngravingMsg =
  | { type: "init"; canvas: OffscreenCanvas; width: number; height: number; dpr: number; paper: string; ink: string; glow: string; dark: boolean; font: string; reduced: boolean; visible?: boolean }
  | { type: "resize"; width: number; height: number; dpr: number }
  | { type: "theme"; paper: string; ink: string; glow: string; dark: boolean }
  | { type: "pointer"; x: number; y: number; inside: boolean }
  | { type: "visibility"; visible: boolean; reduced: boolean };

const CELL_W = 6, CELL_H = 11, MARGIN = 4, LEVELS = 12, FRAME_MS = 1000 / 30;
const DEPTH = { sky: 0.08, far: 0.35, near: 1 };

let canvas: OffscreenCanvas | null = null;
let ctx: OffscreenCanvasRenderingContext2D | null = null;
let W = 0, H = 0, DPR = 1, font = "monospace";
let paper: [number, number, number] = [10, 9, 16], ink: [number, number, number] = [180, 170, 255], glow = "#e0aaff", dark = true;
let visible = true, reduced = false;
let scene: Scene | null = null;
let skyC: OffscreenCanvas | null = null, farC: OffscreenCanvas | null = null, nearC: OffscreenCanvas | null = null;
let farM: OffscreenCanvas | null = null, nearM: OffscreenCanvas | null = null;
// pointeur : cible (messages) et état lissé (par image)
let tx = 0, ty = 0, tIn = false, sx = 0, sy = 0, lamp = 0;
let last = 0;
const t0 = performance.now();

/** Couleur de tracé par palier d'encre (la gravure se lit en valeurs, pas en teintes). */
function palette(): string[] {
  return Array.from({ length: LEVELS }, (_, i) => mix(paper, ink, 0.14 + 0.86 * ((i + 0.5) / LEVELS) ** 0.85));
}

/** Trace un plan en glyphes (fond transparent) ; `alpha` absent = plan opaque (ciel). */
function bakeGlyphs(lum: Float32Array, alpha: Float32Array | null): OffscreenCanvas {
  const s = scene!;
  const c = new OffscreenCanvas(Math.ceil(s.cols * CELL_W * DPR), Math.ceil(s.rows * CELL_H * DPR));
  const g = c.getContext("2d")!;
  g.setTransform(DPR, 0, 0, DPR, 0, 0);
  g.font = `${CELL_H - 1}px ${font}`;
  g.textBaseline = "top";
  const fills = palette();
  // regroupement par palier : un seul changement de couleur par palier
  const buckets: number[][] = Array.from({ length: LEVELS }, () => []);
  for (let k = 0; k < lum.length; k++) {
    if (alpha && alpha[k] < 0.5) continue;
    const v = inkOf(lum[k], dark);
    if (v < 0.04) continue;
    buckets[quantize(v, LEVELS)].push(k);
  }
  for (let q = 0; q < LEVELS; q++) {
    g.fillStyle = fills[q];
    for (const k of buckets[q]) {
      const ch = glyphFor(inkOf(lum[k], dark));
      if (ch !== " ") g.fillText(ch, (k % s.cols) * CELL_W, Math.floor(k / s.cols) * CELL_H);
    }
  }
  return c;
}

/** Masque d'occultation d'un plan : 1 px par cellule, agrandi sans lissage. */
function bakeMask(layer: Layer): OffscreenCanvas {
  const s = scene!;
  const c = new OffscreenCanvas(s.cols, s.rows);
  const g = c.getContext("2d")!;
  const img = g.createImageData(s.cols, s.rows);
  for (let k = 0; k < layer.alpha.length; k++) img.data[k * 4 + 3] = layer.alpha[k] >= 0.5 ? 255 : 0;
  g.putImageData(img, 0, 0);
  return c;
}

function bake() {
  if (!W || !H) return;
  scene = buildScene({ width: W, height: H, cellW: CELL_W, cellH: CELL_H, margin: MARGIN });
  skyC = bakeGlyphs(scene.sky, null);
  farC = bakeGlyphs(scene.far.lum, scene.far.alpha);
  nearC = bakeGlyphs(scene.near.lum, scene.near.alpha);
  farM = bakeMask(scene.far);
  nearM = bakeMask(scene.near);
}

function drawLayer(glyphs: OffscreenCanvas, mask: OffscreenCanvas | null, ox: number, oy: number) {
  const g = ctx!, s = scene!;
  const x = -MARGIN * CELL_W + ox, y = oy;
  const w = s.cols * CELL_W, h = s.rows * CELL_H;
  if (mask) {
    // efface ce qui est derrière (étoiles, ciel) avant de poser le plan
    g.globalCompositeOperation = "destination-out";
    g.imageSmoothingEnabled = false;
    g.drawImage(mask, x, y, w, h);
    g.globalCompositeOperation = "source-over";
  }
  g.drawImage(glyphs, x, y, w, h);
}

function draw(ms: number) {
  if (!ctx || !canvas || !scene || !skyC || !farC || !nearC) return;
  const t = (ms - t0) / 1000;
  const g = ctx;
  g.setTransform(DPR, 0, 0, DPR, 0, 0);
  g.globalCompositeOperation = "source-over";
  g.clearRect(0, 0, W, H);
  // pointeur normalisé -1..1 (lissé) → parallaxe
  const px = W ? (sx / W) * 2 - 1 : 0, py = H ? (sy / H) * 2 - 1 : 0;
  const pin = reduced ? 0 : lamp;
  const [kx, ky] = parallax(px * pin, py * pin, DEPTH.sky);
  drawLayer(skyC, null, kx, ky);

  // étoiles (scintillement) — avant les plans qui les occultent
  g.font = `${CELL_H - 1}px ${font}`;
  g.textBaseline = "top";
  const starRgb = mix(paper, ink, 1);
  g.fillStyle = dark ? starRgb : mix(paper, ink, 0.9);
  for (const st of scene.stars) {
    const b = reduced ? st.b : twinkle(st, t);
    g.globalAlpha = 0.35 + 0.65 * b;
    g.fillText(b > 0.72 ? "*" : b > 0.45 ? "+" : "·", (st.c - MARGIN) * CELL_W + kx, st.r * CELL_H + ky);
  }
  g.globalAlpha = 1;

  const [fx, fy] = parallax(px * pin, py * pin, DEPTH.far);
  drawLayer(farC, farM, fx, fy);
  const [nx, ny] = parallax(px * pin, py * pin, DEPTH.near);
  drawLayer(nearC, nearM, nx, ny);

  // lanterne : éclaire les glyphes existants (source-atop), sans peindre le vide
  if (pin > 0.01) {
    const r = Math.min(260, Math.max(160, Math.min(W, H) * 0.28));
    const grad = g.createRadialGradient(sx, sy, 0, sx, sy, r);
    grad.addColorStop(0, glow);
    grad.addColorStop(1, "transparent");
    g.globalCompositeOperation = "source-atop";
    g.globalAlpha = 0.85 * pin;
    g.fillStyle = grad;
    g.fillRect(sx - r, sy - r, r * 2, r * 2);
    g.globalAlpha = 1;
    g.globalCompositeOperation = "source-over";
  }
}

let raf = 0;

function wake() {
  if (!raf && visible && !reduced && canvas) raf = requestAnimationFrame(step);
}

function step(ms: number) {
  raf = 0;
  if (!visible || reduced) return;
  if (ms - last >= FRAME_MS) {
    last = ms;
    // lissage du pointeur et allumage/extinction progressifs de la lanterne
    sx += (tx - sx) * 0.18;
    sy += (ty - sy) * 0.18;
    lamp += ((tIn ? 1 : 0) - lamp) * 0.08;
    draw(ms);
  }
  raf = requestAnimationFrame(step);
}

function size(w: number, h: number, dpr: number) {
  W = Math.max(1, Math.round(w));
  H = Math.max(1, Math.round(h));
  DPR = dpr;
  if (canvas) {
    canvas.width = Math.round(W * DPR);
    canvas.height = Math.round(H * DPR);
  }
  bake();
}

function theme(m: { paper: string; ink: string; glow: string; dark: boolean }) {
  paper = parseHex(m.paper);
  ink = parseHex(m.ink);
  glow = m.glow;
  dark = m.dark;
}

self.onmessage = (e: MessageEvent<EngravingMsg>) => {
  const m = e.data;
  switch (m.type) {
    case "init":
      canvas = m.canvas;
      ctx = canvas.getContext("2d");
      font = m.font;
      reduced = m.reduced;
      visible = m.visible ?? true;
      theme(m);
      size(m.width, m.height, m.dpr);
      tx = sx = W * 0.62;
      ty = sy = H * 0.4;
      draw(performance.now());
      wake();
      break;
    case "resize":
      size(m.width, m.height, m.dpr);
      draw(performance.now());
      break;
    case "theme":
      theme(m);
      bake();
      draw(performance.now());
      break;
    case "pointer":
      tx = m.x;
      ty = m.y;
      tIn = m.inside;
      wake();
      break;
    case "visibility":
      visible = m.visible;
      reduced = m.reduced;
      if (!visible || reduced) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      if (!visible) {
        tIn = false;
        lamp = 0;
      } else draw(performance.now());
      wake();
      break;
  }
};
