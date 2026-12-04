// Act 1: the others. Night, red, eyes glued to a screen, frantic cursors. No invented Flex screens:
// eyes, type, cursors, the clock and the app's own planning grid rebuilt in code.
// Every time here is anchored on timing.js (VO onsets, S scene bounds), so a new VO take re-times it.
import * as M from '../lib/motion.js';
import { C, DISPLAY, words, cursor, planningCard, tileXY, ROOMS, HOURS, GRID, gridH, jitter, font, rrect,
  clamp, prog, lerp, E, springU, SPRING, hash01, backdrop } from '../lib/kit.js';
import { eye, skinBand, saccade, blink, nervousBlinks, screenLight, IRIS, SKIN } from '../lib/eye.js';
import { VO, WB, S } from '../timing.js';
const { W, H, fill, shake, mix, noise1 } = M;

export const T08 = S.huit[0];                       // 08:00:00 (one clock second = 2 beats = 1 s)
const BG = '#0E0608';                                // act 1 night, warmed toward red
const RED = '#FF4A55';                               // the alarm accent on dark (C.red, lifted for contrast)
// clock seconds tick every 2 beats, counted back from 08:00 (the score ticks on the same beats)
export const tickAt = (k) => T08 - 2 * k;            // k = 1 -> 07:59:59 ... k = 8 -> 07:59:52
const lastTick = (u) => u >= T08 ? T08 + 2 * Math.floor((u - T08) / 2) : T08 - 2 * Math.ceil((T08 - u) / 2);
export const clockStr = (u) => {
  if (u >= T08) { const s = Math.floor((u - T08) / 2); return `08:00:${String(s).padStart(2, '0')}`; }
  return `07:59:${60 - Math.ceil((T08 - u) / 2)}`;
};

// a held camera: slow drift, never still (eye shots only)
function handheld(ctx, u, amp = 1) {
  ctx.translate(noise1(u * 0.7, 31) * 7 * amp, noise1(u * 0.7, 32) * 5 * amp);
  ctx.rotate(noise1(u * 0.5, 33) * 0.004 * amp);
}

// red alarm: edges burn toward blood red (multiply), and flare on every tick (screen); grows toward 08:00
function redVignette(ctx, u, base = 0.25, kick = 0.35, glow = false) {
  const since = u - lastTick(u);
  const a = clamp(base * 1.6), f = kick * Math.exp(-since * 3.2);
  ctx.save();
  if (glow) {   // on a near-black ground multiply shows nothing: light the edges blood red instead
    const g0 = ctx.createRadialGradient(W / 2, H / 2, H * 0.35, W / 2, H / 2, W * 0.7);
    g0.addColorStop(0, 'rgba(150,18,28,0)'); g0.addColorStop(1, `rgba(150,18,28,${0.75 * base})`);
    ctx.fillStyle = g0; ctx.fillRect(0, 0, W, H);
  }
  ctx.globalCompositeOperation = 'multiply';
  let g = ctx.createRadialGradient(W / 2, H / 2, H * 0.32, W / 2, H / 2, W * 0.62);
  g.addColorStop(0, '#FFFFFF'); g.addColorStop(1, mix('#FFFFFF', '#6A0A12', a));
  ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  if (f > 0.01) {
    ctx.globalCompositeOperation = 'screen';
    g = ctx.createRadialGradient(W / 2, H / 2, H * 0.4, W / 2, H / 2, W * 0.66);
    g.addColorStop(0, 'rgba(229,72,77,0)'); g.addColorStop(1, `rgba(229,72,77,${0.5 * f})`);
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  }
  ctx.restore();
}
function smallClock(ctx, u, x = 110, y = 118, size = 40) {
  const since = u - lastTick(u);
  ctx.save(); ctx.font = font(size, 700, DISPLAY); ctx.fillStyle = '#FF5A60';
  if ('fontVariantNumeric' in ctx) ctx.fontVariantNumeric = 'tabular-nums';
  const k = 1 + 0.08 * Math.exp(-since * 6);
  ctx.translate(x, y); ctx.scale(k, k); ctx.fillText(clockStr(u), 0, 0); ctx.restore();
}

// what the screen shows, reflected in their eyes (320x200 box)
const reflClock = (u, bright = 1) => (ctx) => {
  const since = u - lastTick(u);
  ctx.fillStyle = 'rgba(12,8,12,0.85)'; ctx.fillRect(0, 0, 320, 200);
  ctx.font = font(64, 700, DISPLAY); ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  if ('fontVariantNumeric' in ctx) ctx.fontVariantNumeric = 'tabular-nums';
  ctx.fillStyle = mix('#FF4D55', '#FFFFFF', 0.25 * Math.exp(-since * 5) * bright);
  ctx.fillText(clockStr(u), 160, 104);
};
const reflSpinner = (u) => (ctx) => {
  ctx.fillStyle = 'rgba(245,245,247,0.9)'; ctx.fillRect(0, 0, 320, 200);
  for (let c = 0; c < 6; c++) for (let r = 0; r < 3; r++) {
    ctx.fillStyle = C.booked[0]; rrect(ctx, 22 + c * 48, 22 + r * 30, 40, 20, 4); ctx.fill();
  }
  ctx.save(); ctx.translate(160, 150); ctx.rotate(u * 5);
  ctx.strokeStyle = '#1D1D1F'; ctx.lineWidth = 7; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.arc(0, 0, 22, 0, Math.PI * 1.4); ctx.stroke(); ctx.restore();
};
const reflLost = (ctx) => {
  ctx.fillStyle = 'rgba(245,245,247,0.92)'; ctx.fillRect(0, 0, 320, 200);
  ctx.fillStyle = C.booked[0]; rrect(ctx, 70, 55, 180, 90, 14); ctx.fill();
  ctx.strokeStyle = C.booked[1]; ctx.lineWidth = 8; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.moveTo(135, 100); ctx.lineTo(185, 100); ctx.stroke();
};

// ---------------------------------------------------------------- 1. the clock is in an eye (0 .. tous)
const A_END = VO.tous.at;
export function sClock(ctx, u) {
  const sk = SKIN[1];
  fill(ctx, BG);
  ctx.save(); shake(ctx, u, lastTick(u), 5, 3, 0.1);
  skinBand(ctx, -40, -40, W + 80, H + 80, sk, 1, 0.3);
  // log zoom: from inside the reflection (the clock fills the frame) out to the whole eye
  const p = E.inOutCubic(prog(u, 1.0, A_END - 0.3));
  const s = 3000 * (860 / 3000) ** p;
  const R = [-0.05, -0.046];
  const ax = lerp(R[0], 0, p), ay = lerp(R[1], 0.02, p);
  const wake = clamp((u - 3.6) / 1.2);
  const look = saccade(u, 41, 1.5, 0.7, 0.35).map((v) => v * wake);
  const bl = blink(u, [3.1, 4.7, 5.05]);
  eye(ctx, W / 2 - ax * s, H / 2 - ay * s, s, {
    side: 1, open: 1.25 * (1 - bl), look, pupil: 0.64, veins: lerp(0.25, 0.7, p), seed: 11,
    iris: IRIS[0], skin: sk, reflect: reflClock(u), red: 0.15, bags: 0.6, brow: { raise: 0.8 },
  });
  screenLight(ctx, u, W / 2, H * 1.1, 1500, 0.1 * p, 0.06 * Math.exp(-(u - lastTick(u)) * 5) * p);
  ctx.restore();
  redVignette(ctx, u, lerp(0.12, 0.3, p), 0.4);
}

// ---------------------------------------------------------------- 2. they are all there (tous .. yeux)
const PEOPLE = [0, 1, 2, 3, 4].map((k) => ({ skin: SKIN[(k * 3) % 5], iris: IRIS[(k * 2 + 1) % 5], seed: 100 + k * 17,
  dx: (hash01(k, 5) - 0.5) * 140, blinks: nervousBlinks(200 + k, VO.tous.at, T08, 2.4) }));
function eyePair(ctx, u, P, cx, cy, s, o = {}) {
  const bl = blink(u, P.blinks);
  const common = { iris: P.iris, skin: P.skin, bags: 0.5, ...o, open: (o.open ?? 1.15) * (1 - bl) };
  eye(ctx, cx - s * 1.25, cy, s, { ...common, side: -1, seed: P.seed });
  eye(ctx, cx + s * 1.25, cy, s, { ...common, side: 1, seed: P.seed + 1 });
}
export function sWall(ctx, u) {
  backdrop(ctx, true);
  redVignette(ctx, u, 0.35, 0, true);
  const at = VO.tous.at;
  const x0 = 900, w = W - x0 - 40, n = 5, gap = 10, h = (H - 50 - gap * (n - 1)) / n, y0 = 25;
  for (let k = 0; k < n; k++) {
    const pk = springU(u, at - 1.1 + k * 0.42, SPRING.snappy);   // 2-3 strips already landed on the cut
    if (pk <= 0.001) continue;
    const y = y0 + k * (h + gap), xo = (1 - pk) * 1150;
    const P = PEOPLE[k];
    ctx.save(); ctx.beginPath(); ctx.rect(x0 + xo, y, w, h); ctx.clip();
    skinBand(ctx, x0 + xo, y, w, h, P.skin, 1, 0.25);
    // every one of them stares at the same thing, a hair out of sync
    const look = saccade(u - k * 0.06, 77, 1.6, 0.8, 0.4);
    eyePair(ctx, u, P, x0 + xo + w / 2 + P.dx, y + h / 2 + 14, 118,
      { look, veins: 0.5, pupil: 0.5, reflect: reflClock(u), red: 0.2 });
    screenLight(ctx, u + k, x0 + xo + w / 2, y + h + 30, 640, 0.13);
    ctx.restore();
  }
  redVignette(ctx, u, 0.22, 0.38);
  smallClock(ctx, u);
  words(ctx, u, VO.tous.text, 450, 560, 70, { at, w: VO.tous.w, wb: WB, color: '#F4F1F2', align: 'center', exit: VO.yeux.at - 0.45, hl: { 2: RED } });
}

// ---------------------------------------------------------------- 3. eyes on the screen, finger on the mouse (yeux .. 08:00)
const lead = (u) => [W / 2 + noise1(u * 1.7, 5) * 720, 640 + noise1(u * 1.7, 6) * 280];
function swarm(ctx, u, n, area, freeze = 1e9) {
  const uf = Math.min(u, freeze);
  for (let i = 0; i < n; i++) {
    const bx = area.x + hash01(i, 21) * area.w, by = area.y + hash01(i, 22) * area.h;
    const [jx, jy] = jitter(uf, i, 30, 3.2);
    const born = VO.doigt.at + (i / 44) * 4.5;
    const k = springU(u, born, SPRING.bouncy);
    if (k <= 0.01) continue;
    const ph = ((uf * 2 + hash01(i, 23) * 4) % 4) / 4;
    const click = u < freeze && ph < 0.3 ? ph / 0.3 : -1;
    ctx.save(); ctx.globalAlpha *= clamp(k);
    cursor(ctx, bx + jx, by + jy, 0.85 + 0.5 * hash01(i, 24) * k, { click });
    ctx.restore();
  }
}
export function sPair(ctx, u) {
  const P = PEOPLE[2], yA = VO.yeux.at, dA = VO.doigt.at, F = T08 - 0.9;   // F: the held breath before 08:00
  fill(ctx, BG);
  ctx.save(); shake(ctx, u, lastTick(u), lerp(4, 12, prog(u, yA, T08)), 7, 0.1);
  handheld(ctx, u, 1);
  const z = 1.14 ** E.inOutSine(prog(u, yA, T08));
  ctx.translate(W / 2, 690); ctx.scale(z, z); ctx.translate(-W / 2, -690);
  skinBand(ctx, -200, -200, W + 400, H + 400, P.skin, 1, 0.3);
  // gaze: darting while they watch, then locked on the lead cursor, then frozen wide at 08:00
  let look = saccade(u, 91, 2.4, 0.9, 0.45);
  if (u >= dA) {
    const [lx, ly] = lead(Math.min(u, F) - 0.06);
    const tr = [clamp((lx - W / 2) / 760, -1, 1), clamp((ly - 640) / 380, -1, 1)];
    const m = clamp((u - dA) / 0.4);
    look = [lerp(look[0], tr[0], m), lerp(look[1], tr[1], m)];
  }
  const fz = springU(u, F, SPRING.snappy);
  const open = lerp(1.18, 1.42, clamp(fz));
  const pupil = lerp(0.52, 0.2, clamp(springU(u, T08 - 0.55, SPRING.snappy)));
  const veins = 0.35 + 0.65 * prog(u, yA, F);
  eyePair(ctx, u, { ...P, blinks: P.blinks.filter((b) => b < F - 0.4) }, W / 2, 690, 300,
    { open, look, pupil, veins, reflect: reflClock(u), rscale: 1.3, red: 0.2 + 0.2 * prog(u, yA, T08), bags: 0.8, brow: { raise: lerp(0.4, 1, clamp(fz)) } });
  // the screen lights their face; every click of the lead cursor flickers it
  screenLight(ctx, u, W / 2, H + 120, 1400, 0.15, u >= dA && u < F ? 0.05 * Math.exp(-((u * 2) % 1) * 7) : 0);
  ctx.restore();
  if (u >= dA) {
    swarm(ctx, u, Math.floor(lerp(0, 44, prog(u, dA, F - 0.4))), { x: 60, y: 300, w: W - 120, h: 760 }, F);
    const [lx, ly] = lead(Math.min(u, F));
    cursor(ctx, lx, ly, 1.5, { click: u < F ? ((u * 2) % 1) / 0.6 : -1 });
  }
  redVignette(ctx, u, lerp(0.25, 0.45, prog(u, yA, T08)), 0.4);
  smallClock(ctx, u);
  words(ctx, u, VO.yeux.text, W / 2, 205, 64, { at: yA, w: VO.yeux.w, wb: WB, color: '#F4F1F2', align: 'center', exit: dA - 0.45, hl: { 1: RED } });
  words(ctx, u, VO.doigt.text, W / 2, 205, 64, { at: dA, w: VO.doigt.w, wb: WB, color: '#F4F1F2', align: 'center', exit: T08 - 0.5, hl: { 4: RED } });
}

// ---------------------------------------------------------------- 4. 08:00 slams
export function sHuit(ctx, u) {
  const flash = Math.exp(-(u - T08) * 3);
  fill(ctx, mix('#2A070B', '#8A1018', flash));
  ctx.save(); shake(ctx, u, T08, 22, 5, 0.25);
  const k = springU(u, T08 - 0.1, SPRING.bouncy);
  const s = lerp(1.7, 1, k);
  ctx.translate(W / 2, H / 2); ctx.scale(s, s);
  ctx.font = font(380, 800, DISPLAY); ctx.fillStyle = '#FFFFFF'; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  if ('letterSpacing' in ctx) ctx.letterSpacing = '-12px';
  ctx.fillText('08:00', 0, 10);
  ctx.restore();
  // the frozen swarm lets go: every cursor fires at once
  for (let i = 0; i < 44; i++) {
    const a = (i / 44) * M.TAU + hash01(i, 8);
    const r = lerp(260, 560 + hash01(i, 9) * 420, E.outCubic(prog(u, T08, T08 + 1.4)));
    cursor(ctx, W / 2 + Math.cos(a) * r * 1.5, H / 2 + Math.sin(a) * r, 0.9 + 0.4 * hash01(i, 24), { click: (u - T08 - hash01(i, 3) * 0.6) / 0.6 });
  }
  redVignette(ctx, u, 0.35, 0.3);
}

// ---------------------------------------------------------------- 5. the rush: free tiles flip to booked under the cursors
const TARGET = [2, 2];   // Barcelona, 10:00: the room you wanted
const SPREAD = (S.perte[0] - S.ruee[0]) / 10;   // the cascade fills the rush, whatever its length
const flipAt = (r, c) => (r === TARGET[0] && c === TARGET[1]) ? VO.partie.at - 0.15 :   // just before « Partie »: the click must not mask its P
  S.ruee[0] + (0.8 + c * 0.95 + r * 0.22 + hash01(r * 9 + c, 31) * 1.1) * SPREAD;
const initFree = (r, c) => (r === TARGET[0] && c === TARGET[1]) || hash01(r * 9 + c, 32) < 0.72;
export const LOSS = flipAt(...TARGET);   // the beat your room goes (the score hits it)
export const rushFlips = () => {   // for the score: every tile that flips in act 1, with its beat
  const out = [];
  ROOMS.forEach((_, r) => HOURS.forEach((__, c) => { if (initFree(r, c)) out.push([flipAt(r, c), r, c]); }));
  return out.sort((a, b) => a[0] - b[0]);
};
const rushState = (u) => (r, c) => {
  if (!initFree(r, c)) return { kind: 'booked' };
  const f = flipAt(r, c);
  return u < f ? { kind: 'free' } : { kind: 'booked', flip: clamp((u - f) / 0.5) };
};

function gridCursors(ctx, u, ox, oy, sc) {
  rushFlips().forEach(([f, r, c], i) => {
    if (u < f - 0.9 || u > f + 0.5) return;
    const [tx, ty] = tileXY(r, c);
    const p = E.outCubic(prog(u, f - 0.9, f - 0.05));
    const fx = tx + 260 * (hash01(i, 41) - 0.5), fy = ty + 220 * (hash01(i, 42) - 0.2);
    const x = ox + lerp(fx, tx + 6, p) * sc, y = oy + lerp(fy, ty + 4, p) * sc;
    ctx.save(); ctx.globalAlpha *= clamp((u - f + 0.9) * 3) * clamp((f + 0.5 - u) * 3);
    cursor(ctx, x, y, 0.95, { click: u >= f ? (u - f) / 0.5 : -1 });
    ctx.restore();
  });
}
function spinner(ctx, u, x, y, a = 1) {
  ctx.save(); ctx.globalAlpha *= a; ctx.translate(x, y); ctx.rotate(u * 5);
  ctx.strokeStyle = '#F4F1F2'; ctx.lineWidth = 5; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.arc(0, 0, 19, 0, Math.PI * 1.4); ctx.stroke(); ctx.restore();
}

// "Ça rame.": cut to another face, the spinner turning in both pupils
function sRame(ctx, u) {
  const P = PEOPLE[3], at = VO.rame.at;
  fill(ctx, BG);
  ctx.save(); shake(ctx, u, lastTick(u), 6, 9, 0.1);
  handheld(ctx, u, 1.2);
  const z = 1.06 * (1 / 1.06) ** E.outCubic(prog(u, at, at + 3));
  ctx.translate(W / 2, 640); ctx.scale(z, z); ctx.translate(-W / 2, -640);
  skinBand(ctx, -200, -200, W + 400, H + 400, P.skin, 1, 0.35);
  const twitch = 0.06 * noise1(u * 26, 3) * clamp((u - at - 0.8) * 2);
  eyePair(ctx, u, { ...P, blinks: [at + 1.6, at + 2.05] }, W / 2, 660, 330,
    { open: 1.12 + twitch, look: [noise1(u * 14, 4) * 0.04, 0.12], pupil: 0.5, veins: 1, reflect: reflSpinner(u), rscale: 1.55, red: 0.35, bags: 1, brow: { raise: 0.3, knit: 1 } });
  screenLight(ctx, u, W / 2, H + 100, 1400, 0.2);   // a white page: more light on the face
  ctx.restore();
  redVignette(ctx, u, 0.4, 0.35);
  smallClock(ctx, u, 110, 1000, 34);
  const wr = words(ctx, u, VO.rame.text, W / 2 - 30, 205, 64, { at, w: VO.rame.w, wb: WB, color: '#F4F1F2', align: 'center', exit: S.perte[0] - 0.5, hl: { 1: RED } });
  if (u > at + 0.8 && u < S.perte[0] - 0.3) spinner(ctx, u, W / 2 - 30 + wr / 2 + 44, 184, clamp((u - at - 0.8) * 3) * (1 - prog(u, S.perte[0] - 0.6, S.perte[0] - 0.3)));
}

// "Partie.": one of them, defeated, eye closing on a red tile; the lid comes down into the next scene
function sClose(ctx, u) {
  const P = PEOPLE[2], c0 = VO.partie.at + 1.1, end = S.dors[0];
  fill(ctx, BG);
  const sk = P.skin;
  const fade = 0;
  ctx.save();
  handheld(ctx, u, 0.8);
  const z = 1 + 0.06 * E.outCubic(prog(u, c0, end));
  ctx.translate(W * 0.6, 600); ctx.scale(z, z); ctx.translate(-W * 0.6, -600);
  skinBand(ctx, -200, -200, W + 400, H + 400, sk, 1, 0.3);
  const open = 1 - E.inOutCubic(prog(u, c0 + 0.5, end - 0.35));
  eye(ctx, W * 0.6, 620, 760, { side: 1, open, look: [0.05, 0.3], pupil: lerp(0.35, 0.55, prog(u, c0, end)), veins: 1,
    seed: P.seed + 1, iris: P.iris, skin: sk, reflect: reflLost, red: 0.3, bags: 1, brow: { raise: 0.1, knit: 0.6 } });
  screenLight(ctx, u, W * 0.6, H + 100, 1300, 0.14 * (1 - prog(u, c0 + 0.5, end - 0.35)));   // as the lid closes, the light goes
  ctx.restore();
  redVignette(ctx, u, 0.35 * (1 - fade), 0.15);
  words(ctx, u, VO.partie.text, 110, 236, 104, { at: VO.partie.at, w: VO.partie.w, wb: WB, color: '#FFFFFF', hl: { 0: RED }, weight: 600, exit: end - 0.8 });
}   // no fade to black: film.js dissolves this closed lid into the sleeper's closed eye (match cut)

export function sRush(ctx, u) {
  if (u >= VO.rame.at && u < S.perte[0]) return sRame(ctx, u);
  if (u >= VO.partie.at + 1.1) return sClose(ctx, u);
  backdrop(ctx, true);
  if (u < S.perte[0]) redVignette(ctx, u, 0.45, 0.45, true);   // the rush: red burns around the card, the UI stays clean
  // camera: card lands, then (scene "perte") pushes into the target tile in log space
  const land = springU(u, S.ruee[0] - 0.3, SPRING.gentle);
  const gh = gridH();
  const ox0 = 690, oy0 = lerp(H + 60, (H - gh) / 2 + 40, land);
  const [tx, ty] = tileXY(...TARGET);
  const P0 = S.perte[0];
  const zp = E.inOutCubic(prog(u, P0, P0 + 4));
  const z = Math.exp(Math.log(3.4) * zp);
  const fx = W * 0.66, fy = H * 0.56;   // where the target tile ends up on screen
  ctx.save();
  shake(ctx, u, lastTick(u), 4, 2, 0.08);
  const rot = lerp(-0.035, 0, zp);
  const ax = ox0 + tx, ay = oy0 + ty;
  ctx.translate(lerp(ax, fx, zp), lerp(ay, fy, zp)); ctx.rotate(rot); ctx.scale(z, z); ctx.translate(-tx, -ty);
  planningCard(ctx, 0, 0, rushState(u), { title: 'Jeudi 19 novembre · ouverture' });
  if (u > P0 && u < LOSS) {   // the room you wanted, still free, pulsing
    const [x, y] = tileXY(...TARGET);
    ctx.strokeStyle = C.free[1]; ctx.lineWidth = 2.5 / z * 1.4; ctx.globalAlpha = 0.6 + 0.4 * Math.sin(u * 6);
    rrect(ctx, x - GRID.tileW / 2 - 6, y - GRID.tileH / 2 - 6, GRID.tileW + 12, GRID.tileH + 12, 10); ctx.stroke();
    ctx.globalAlpha = 1;
  }
  ctx.restore();
  // the night closes in from the left so the words stay readable; red closes in on the grid
  // as the camera pushes in, the night closes in from the left so the question stays readable
  const vg = E.outCubic(prog(u, P0 - 0.2, P0 + 1.5));
  if (vg > 0) {
    // a band of night across the top for the words (the grid itself stays clean below)
    const g = ctx.createLinearGradient(0, 0, 0, 360);
    g.addColorStop(0, `rgba(14,6,8,${0.92 * vg})`); g.addColorStop(0.6, `rgba(14,6,8,${0.72 * vg})`); g.addColorStop(1, 'rgba(14,6,8,0)');
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, 360);
    redVignette(ctx, u, lerp(0.15, 0.5, prog(u, P0, LOSS)), 0.3);
  }
  if (u < VO.rame.at) gridCursors(ctx, u, ox0, oy0, 1);
  if (u >= LOSS - 2.6 && u < LOSS + 0.6) {   // a crowd converges on your tile
    for (let i = 0; i < 16; i++) {
      const p = E.outCubic(prog(u, LOSS - 2.6 + i * 0.1, LOSS));
      const a0 = (i / 16) * M.TAU + 0.4;
      const x = fx + Math.cos(a0) * lerp(900, 70, p), y = fy + Math.sin(a0) * lerp(700, 50, p);
      cursor(ctx, x, y, 1.1, { click: u >= LOSS ? (u - LOSS) / 0.6 : -1 });
    }
  }
  if (u >= LOSS) {   // red flash on the loss
    const f = Math.exp(-(u - LOSS) * 4);
    ctx.fillStyle = `rgba(229,72,77,${0.35 * f})`; ctx.fillRect(0, 0, W, H);
  }
  words(ctx, u, VO.clique.text, 110, 200, 64, { at: VO.clique.at, w: VO.clique.w, wb: WB, color: '#F4F1F2', exit: VO.bloc.at - 0.45 });
  words(ctx, u, VO.bloc.text, 110, 200, 64, { at: VO.bloc.at, w: VO.bloc.w, wb: WB, color: '#F4F1F2', exit: VO.rame.at - 0.35, hl: { 2: RED } });
  words(ctx, u, VO.salle.text, 110, 200, 60, { at: VO.salle.at, w: VO.salle.w, wb: WB * 0.85, color: '#F4F1F2', exit: VO.partie.at - 0.4 });
  words(ctx, u, VO.partie.text, 110, 236, 104, { at: VO.partie.at, w: VO.partie.w, wb: WB, color: '#FFFFFF', hl: { 0: RED }, weight: 600 });
  if (u < P0) smallClock(ctx, u, 110, 1000, 34);
}
