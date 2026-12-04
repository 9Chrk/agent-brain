// Acts 2-3: you. Light, blue, calm. The sleeper, the armed request (real pill + rebuilt card),
// the opening (rebuilt grid fills with your blue), the wake-up (real Lisbon card), the signature.
import * as M from '../lib/motion.js';
import { C, DISPLAY, SERIF, words, cursor, planningCard, tileXY, ROOMS, HOURS, GRID, gridH, caption, shadowCard,
  check, font, rrect, clamp, prog, lerp, E, springU, SPRING, backdrop } from '../lib/kit.js';
import { bedroom, breath } from './bedroom.js';
import { VO, WB, S } from '../timing.js';
const { W, H, fill, springKeys, mix, cover, crop } = M;
const DEMO = 'Interface réelle · données de démonstration';

// ---------------------------------------------------------------- toi, tu dors 
// Match cut from act 1: their eye closes in defeat, and we land in extreme close-up on YOUR closed eye
// (same place on screen, same tilt), then pull back in log space until the whole room is there.
export const SLEEP_ZOOM = { z0: 28, from: [W * 0.6, 700], beats: 2.4 };
export function sSleep(ctx, u) {
  const D0 = S.dors[0];
  const z = 1 + 0.035 * E.inOutSine(prog(u, D0, S.veille[0]));
  // the sleeper's eye (bedroom.js: head at (812, 628 - 3b), tilted -0.28, closed-eye arc around (22, 12))
  const r = -0.28, hy = 628 - breath(u) * 3;
  const ax = 812 + 22 * Math.cos(r) - 12 * Math.sin(r), ay = hy + 22 * Math.sin(r) + 12 * Math.cos(r);
  const px = W * 0.62 + (ax - W * 0.62) * z, py = H * 0.6 + (ay - H * 0.6) * z;   // where it sits after the slow push
  const p = E.inOutCubic(prog(u, D0, D0 + SLEEP_ZOOM.beats));
  const s = SLEEP_ZOOM.z0 ** (1 - p);
  ctx.save();
  ctx.translate(lerp(SLEEP_ZOOM.from[0], px, p), lerp(SLEEP_ZOOM.from[1], py, p));
  ctx.rotate(-r * (1 - p)); ctx.scale(s, s); ctx.translate(-px, -py);
  ctx.translate(W * 0.62, H * 0.6); ctx.scale(z, z); ctx.translate(-W * 0.62, -H * 0.6);
  bedroom(ctx, u, { clock: '02:14' });
  ctx.restore();
  words(ctx, u, VO.pendant.text, 120, 250, 46, { at: VO.pendant.at, w: VO.pendant.w, wb: WB, color: C.grey, weight: 520 });
  words(ctx, u, VO.dors.text, 116, 350, 100, { at: VO.dors.at, w: VO.dors.w, wb: WB * 1.3, color: C.ink, serif: true });
}

// ---------------------------------------------------------------- la veille 
// rebuilt "armed request" card: the app does arm a request for the opening (real pill shows it)
function requestCard(ctx, u, x, y) {
  const w = 620, h = 330;
  shadowCard(ctx, x, y, w, h, 26);
  ctx.save(); ctx.translate(x, y);
  ctx.fillStyle = C.ink; ctx.font = font(26, 680, DISPLAY); ctx.fillText('Nouvelle demande', 36, 58);
  ctx.fillStyle = C.grey; ctx.font = font(17, 480, DISPLAY); ctx.fillText('Réservée automatiquement à l’ouverture', 36, 86);
  const rows = [['Salle', 'Lisbon', VO.usalle.at], ['Créneau', 'Jeu. 19 · 09:00 – 14:00', VO.uheure.at], ['Ouverture', 'Demain · 08:00', VO.tout.at]];
  rows.forEach(([k, v, at], i) => {
    const ry = 120 + i * 62;
    const hl = E.outCubic(prog(u, at, at + 0.5)) * (1 - E.inCubic(prog(u, at + 1.6, at + 2.2)));
    if (hl > 0) { ctx.fillStyle = `rgba(0,113,227,${0.1 * hl})`; rrect(ctx, 20, ry - 6, w - 40, 54, 12); ctx.fill(); }
    ctx.fillStyle = C.grey; ctx.font = font(18, 500, DISPLAY); ctx.fillText(k, 36, ry + 28);
    ctx.fillStyle = hl > 0.3 ? C.blue : C.ink; ctx.font = font(21, 620, DISPLAY); ctx.fillText(v, 190, ry + 28);
  });
  // the switch: arms on "C'est tout."
  const on = springU(u, VO.tout.at + 0.9, SPRING.snappy);
  const sx = w - 110, sy = 34;
  rrect(ctx, sx, sy, 74, 42, 21); ctx.fillStyle = mix('#E3E5EA', C.blue, clamp(on)); ctx.fill();
  ctx.fillStyle = '#FFFFFF'; ctx.beginPath(); ctx.arc(sx + 21 + 32 * on, sy + 21, 17, 0, M.TAU); ctx.fill();
  ctx.restore();
  return [w, h];
}

export function sVeille(ctx, u, IMG) {
  backdrop(ctx);
  // backdrop: the real "Mes réservations" window, floating, slightly turned
  const k = springU(u, S.veille[0] - 1.3, SPRING.gentle);   // already landed on the cut: the first frame is composed
  const bw = 1180, bh = bw * 9 / 16;
  const bx = lerp(W + 80, 640, k), by = 150;
  ctx.save(); ctx.translate(bx, by); ctx.rotate(-0.02);
  shadowCard(ctx, 0, 0, bw, bh, 22, C.white, 70, 30, 0.2);
  if (IMG.bookings) cover(ctx, IMG.bookings, 0, 0, bw, bh, { fx: 0.5, fy: 0.2, zoom: 1, radius: 22 });
  ctx.restore();
  // the real armed pill lifts out of the window and grows
  const pk = springU(u, VO.veille.at + 1.7, SPRING.snappy);
  if (IMG.pill && pk > 0) {
    const pw = lerp(220, 600, pk), ph = pw * IMG.pill.height / IMG.pill.width;
    const px = lerp(bx + bw * 0.6, 1060, pk), py = lerp(by + 14, 196, pk);
    ctx.save(); ctx.globalAlpha = clamp(pk * 1.5);
    shadowCard(ctx, px - 6, py - 6, pw + 12, ph + 12, (ph + 12) / 2, C.white, 30, 12, 0.18);
    ctx.drawImage(IMG.pill, px, py, pw, ph); ctx.restore();
  }
  // rebuilt request card + a calm cursor (this time it's you, the day before, unhurried)
  const ck = springU(u, VO.usalle.at - 1.1, SPRING.snappy);
  if (ck > 0) {
    ctx.save(); ctx.globalAlpha = clamp(ck * 1.4);
    ctx.translate(980, 340 + (1 - ck) * 60); ctx.scale(1.25, 1.25);
    requestCard(ctx, u, 0, 0);
    ctx.restore();
    const [cx, cy] = springKeys(u, [[VO.usalle.at - 0.9, [1500, 980]], [VO.uheure.at - 0.4, [1560, 700]], [VO.tout.at - 0.3, [1668, 412]]], SPRING.gentle);
    cursor(ctx, cx, cy, 1, { click: u >= VO.tout.at + 0.9 ? (u - VO.tout.at - 0.9) / 0.5 : -1, clickColor: C.blue });
  }
  // words, left column
  words(ctx, u, 'La veille,', 120, 300, 76, { at: VO.veille.at, w: VO.veille.w?.slice(0, 2), wb: WB, color: C.ink, exit: S.ouverture[0] - 0.4 });
  words(ctx, u, 'tu dis à LIC Booking', 120, 372, 44, { at: VO.veille.at + 1.4, w: VO.veille.w?.slice(2, 7), wb: WB, color: C.body, weight: 560, exit: S.ouverture[0] - 0.4 });
  words(ctx, u, 'ce que tu veux.', 120, 428, 44, { at: VO.veille.at + 4.2, w: VO.veille.w?.slice(7, 11), wb: WB, color: C.body, weight: 560, exit: S.ouverture[0] - 0.4 });
  words(ctx, u, VO.usalle.text, 120, 590, 60, { at: VO.usalle.at, w: VO.usalle.w, wb: WB, hl: { 1: C.blue }, exit: S.ouverture[0] - 0.4 });
  words(ctx, u, VO.uheure.text, 120, 670, 60, { at: VO.uheure.at, w: VO.uheure.w, wb: WB, hl: { 1: C.blue }, exit: S.ouverture[0] - 0.4 });
  words(ctx, u, VO.tout.text, 120, 760, 64, { at: VO.tout.at, w: VO.tout.w, wb: WB, color: C.ink, serif: true, exit: S.ouverture[0] - 0.4 });
  if (u > S.veille[0] + 0.4) caption(ctx, DEMO, 120, 1030);
}

// ---------------------------------------------------------------- l'ouverture 
const MINE = [[3, 1], [3, 2], [3, 3], [3, 4], [3, 5]];   // Lisbon 09:00-14:00 (5 h, 3 blocks in the app)
export const mineAt = (i) => S.ouverture[0] + 1.5 + i * 0.5;   // one tile per half beat: the score plays a note on each
const openState = (u) => (r, c) => {
  const i = MINE.findIndex(([a, b]) => a === r && b === c);
  if (i >= 0) return u < mineAt(i) ? { kind: 'free' } : { kind: 'own', flip: clamp((u - mineAt(i)) / 0.5) };
  return { kind: ((r * 7 + c * 3) % 5 === 0) ? 'booked' : 'free' };
};

// The room as a card: (x,y,w,h) on screen, showing the reference room at scale s around (fx, fy).
export function roomCard(ctx, u, x, y, w, h, o, s = 0.72, fx = 1230, fy = 650, r = 28) {
  ctx.save();
  if (r > 0) shadowCard(ctx, x, y, w, h, r, C.white, 60, 26, 0.16);
  rrect(ctx, x, y, w, h, r); ctx.clip();
  ctx.translate(x + w / 2, y + h / 2); ctx.scale(s, s); ctx.translate(-fx, -fy);
  bedroom(ctx, u, o);
  ctx.restore();
}

export function sOpen(ctx, u, IMG) {
  backdrop(ctx);
  // transition in: the full-frame room shrinks into a card on the left (the sleeper stays asleep)
  const O = S.ouverture[0];
  const k = springU(u, O - 0.3, SPRING.gentle);
  const rx = lerp(0, 70, k), ry = lerp(0, 90, k), rw = lerp(W, 940, k), rh = lerp(H, 900, k);
  roomCard(ctx, u, rx, ry, rw, rh, { clock: u < O + 0.6 ? '07:59' : '08:00', phoneLit: mineAt(0), zUntil: S.reveil[0] + 2 },
    lerp(1, 0.7, k), lerp(960, 1230, k), lerp(540, 650, k), lerp(0, 28, k));
  // right: the rebuilt planning in a panel; the camera settles on the Lisbon row as it turns blue
  const gk = springU(u, O + 0.2, SPRING.gentle);
  const px = 1070, py = 300, pw = 800, ph = 690;
  ctx.save(); ctx.translate(0, (1 - gk) * 700);
  shadowCard(ctx, px, py, pw, ph, 26);
  rrect(ctx, px, py, pw, ph, 26); ctx.clip();
  const zp = E.inOutCubic(prog(u, O + 1, O + 4));
  const sc = lerp(0.66, 0.86, zp);
  const [, ly] = tileXY(3, 3);
  const fy = lerp(gridH() / 2, ly, zp);
  ctx.translate(px + 8, py + ph / 2); ctx.scale(sc, sc); ctx.translate(-10, -fy);
  planningCard(ctx, 0, 0, openState(u), { title: 'Jeudi 19 novembre · 08:00:00' });
  // a soft blue ring as each of your tiles lands (no cursor: the app does it)
  MINE.forEach(([r, c], i) => {
    const p = prog(u, mineAt(i) - 0.05, mineAt(i) + 0.7);
    if (p <= 0 || p >= 1) return;
    const [tx, ty] = tileXY(r, c);
    ctx.save(); ctx.globalAlpha = (1 - p) * 0.7; ctx.strokeStyle = C.blue; ctx.lineWidth = 3;
    rrect(ctx, tx - GRID.tileW / 2 - p * 16, ty - GRID.tileH / 2 - p * 16, GRID.tileW + p * 32, GRID.tileH + p * 32, 10);
    ctx.stroke(); ctx.restore();
  });
  ctx.restore();
  // words, above the panel
  words(ctx, u, VO.ouverture.text, 1070, 205, 44, { at: VO.ouverture.at, w: VO.ouverture.w, wb: WB * 0.8, color: C.ink, exit: VO.secondes.at - 0.3 });
  words(ctx, u, VO.secondes.text, 1070, 210, 58, { at: VO.secondes.at, w: VO.secondes.w, wb: WB, color: C.ink, exit: VO.avant.at - 0.3 });
  words(ctx, u, VO.avant.text, 1070, 210, 62, { at: VO.avant.at, w: VO.avant.w, wb: WB, hl: { 0: C.blue }, exit: S.reveil[0] - 0.4 });
  if (u > O + 0.5) caption(ctx, DEMO, 1070, 1040);
}

// ---------------------------------------------------------------- Lisbon, confirmed (rebuilt from the real card)
// Real card (assets/shots/card_lisbon.png): Lisbon · 09:00–14:00 · 5 h · Confirmée · 3 blocs.
export const LIS = { w: 980, h: 330 };
export const lisBlocks = () => [[0, 'Bloc 09:00 – 11:00', 260], [1, '11:00 – 13:00', 260], [2, '13:00 – 14:00', 160]]
  .map(([i, label, w], k, a) => ({ i, label, w, x: 44 + a.slice(0, k).reduce((s, b) => s + b[2] + 16, 0), y: 236, h: 54 }));
export function lisbonCard(ctx, u, x, y, s = 1, { badgeAt = 1e9, blocksAlpha = 1 } = {}) {
  ctx.save(); ctx.translate(x, y); ctx.scale(s, s);
  shadowCard(ctx, 0, 0, LIS.w, LIS.h, 28, C.white, 70, 30, 0.2);
  rrect(ctx, 40, 40, 72, 72, 18); ctx.fillStyle = C.own[0]; ctx.fill();
  ctx.save(); ctx.translate(76, 76); ctx.scale(1.9, 1.9);
  ctx.strokeStyle = C.own[1]; ctx.lineWidth = 1.8; rrect(ctx, -9, -8, 18, 17, 3); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(-9, -2); ctx.lineTo(9, -2); ctx.stroke();
  check(ctx, 0, 4, 0.55, C.own[1], 1.6);
  ctx.restore();
  ctx.fillStyle = C.ink; ctx.font = font(42, 680, DISPLAY); ctx.fillText('Lisbon', 136, 76);
  ctx.fillStyle = C.grey; ctx.font = font(26, 480, DISPLAY); ctx.fillText('Jeudi · 09:00–14:00 · 5 h', 136, 112);
  // badge pops on "confirmé"
  const bk = springU(u, badgeAt, SPRING.bouncy);
  const bs = clamp(bk) > 0 ? 0.6 + 0.4 * bk : 0;
  if (bs > 0) {
    ctx.save(); ctx.translate(LIS.w - 128, 66); ctx.scale(bs, bs);
    rrect(ctx, -92, -26, 184, 52, 26); ctx.fillStyle = C.free[0]; ctx.fill();
    ctx.fillStyle = C.free[1]; ctx.font = font(24, 620, DISPLAY); ctx.textAlign = 'center'; ctx.fillText('Confirmée', 0, 9);
    ctx.restore();
  }
  ctx.fillStyle = C.body; ctx.font = font(26, 480, DISPLAY); ctx.fillText('Tout est réservé.', 44, 196);
  ctx.globalAlpha *= blocksAlpha;
  lisBlocks().forEach((b) => {
    rrect(ctx, b.x, b.y, b.w, b.h, 14); ctx.fillStyle = C.own[0]; ctx.fill();
    ctx.fillStyle = C.own[1]; ctx.font = font(20, 600, DISPLAY); ctx.fillText(b.label, b.x + 20, b.y + 34);
  });
  ctx.restore();
}

// ---------------------------------------------------------------- le réveil
export const CARD_AT = VO.confirme.at - 0.7;   // the confirmed card lands (the score rings a bell)
export function sWake(ctx, u, IMG) {
  backdrop(ctx);
  const R0 = S.reveil[0];
  const k = springU(u, R0 - 0.2, SPRING.gentle);
  const day = E.inOutSine(prog(u, R0 - 0.2, VO.reveil.at + 2));
  const awake = clamp((u - VO.reveil.at - 0.7) / 0.6);
  // the room card grows back to full frame as morning comes
  roomCard(ctx, u, lerp(70, 0, k), lerp(90, 0, k), lerp(940, W, k), lerp(900, H, k),
    { day, awake, clock: '08:47', phoneLit: mineAt(0), zUntil: R0 }, lerp(0.7, 1, k), lerp(1230, 960, k), lerp(650, 540, k), lerp(28, 0, k));
  // morning veil so the card reads
  const ck = springU(u, CARD_AT - 0.2, SPRING.snappy);
  if (ck > 0) { ctx.fillStyle = `rgba(245,245,247,${0.55 * clamp(ck)})`; ctx.fillRect(0, 0, W, H); }
  words(ctx, u, VO.reveil.text, 120, 236, 70, { at: VO.reveil.at, w: VO.reveil.w, wb: WB, color: C.ink, exit: S.end[0] - 0.6 });
  if (ck > 0) lisbonCard(ctx, u, 820, lerp(H + 40, 520, ck), 1, { badgeAt: VO.confirme.at + 0.9 });
  words(ctx, u, VO.confirme.text, 116, 350, 96, { at: VO.confirme.at, w: VO.confirme.w, wb: WB * 1.2, color: C.ink, serif: true, exit: S.end[0] - 0.6 });
  if (u > CARD_AT) caption(ctx, 'Carte « Mes réservations » · données de démonstration', 120, 1040);
}

// ---------------------------------------------------------------- signature
export const LOGO_AT = S.end[0] + 0.2;
// the logo: three offset bars on a blue tile (site/public/favicon.svg), drawn from its geometry
function logo(ctx, u, x, y, size) {
  const s = size / 64;
  const k = springU(u, LOGO_AT, SPRING.bouncy);
  ctx.save(); ctx.translate(x + size / 2, y + size / 2); ctx.scale(k, k); ctx.translate(-size / 2, -size / 2);
  const g = ctx.createLinearGradient(0, 0, 0, size); g.addColorStop(0, '#4AA3FF'); g.addColorStop(1, '#0066D6');
  rrect(ctx, 0, 0, size, size, 15 * s); ctx.fillStyle = g; ctx.fill();
  ctx.fillStyle = 'rgba(255,255,255,0.22)';
  for (const yy of [17, 28, 39]) { rrect(ctx, 13 * s, yy * s, 38 * s, 8 * s, 4 * s); ctx.fill(); }
  ctx.restore();
}
// the logo's three white bars, in screen space
const LOGO = { size: 200, x: 500, y: 330 };   // the lockup (logo + name, ~930 px) centred on the frame
const logoBars = () => [[13, 17, 18], [25, 28, 16], [35, 39, 16]].map(([bx, by, bw]) => {
  const s = LOGO.size / 64; return { x: LOGO.x + bx * s, y: LOGO.y + by * s, w: bw * s, h: 8 * s };
});

export function sEnd(ctx, u) {
  backdrop(ctx);
  // signature: the Lisbon card's three blocks fly into the logo and become its bars
  const out = E.inCubic(prog(u, S.end[0], S.end[0] + 0.8));
  if (out < 1) { ctx.save(); ctx.globalAlpha = 1 - out; lisbonCard(ctx, u, 820, 520 + out * 40, 1, { badgeAt: 0, blocksAlpha: 0 }); ctx.restore(); }
  // brand light: a faint blue halo breathing behind the lockup (on the brand mark, never on UI)
  const hk = clamp(springU(u, LOGO_AT, SPRING.gentle));
  if (hk > 0) {
    const g = ctx.createRadialGradient(W / 2, LOGO.y + 160, 40, W / 2, LOGO.y + 160, 900);
    g.addColorStop(0, `rgba(74,163,255,${0.14 * hk})`); g.addColorStop(1, 'rgba(74,163,255,0)');
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  }
  logo(ctx, u, LOGO.x, LOGO.y, LOGO.size);
  const lb = logoBars();
  lisBlocks().forEach((b, i) => {
    const p = clamp(springU(u, S.end[0] + 0.1 + i * 0.35, SPRING.snappy));
    const fx = 820 + b.x, fy = 520 + b.y;
    const x = lerp(fx, lb[i].x, p), y = lerp(fy, lb[i].y, p), w = lerp(b.w, lb[i].w, p), h = lerp(b.h, lb[i].h, p);
    rrect(ctx, x, y, w, h, h / 2); ctx.fillStyle = M.mix(C.own[0], '#FFFFFF', clamp(p * 1.4)); ctx.fill();
  });
  const size = LOGO.size, lx = LOGO.x, ly = LOGO.y;
  words(ctx, u, 'LIC Booking', lx + size + 52, ly + 146, 124, { at: VO.brand.at, w: VO.brand.w, wb: 0.5, color: C.ink, weight: 660, track: -0.03 });
  words(ctx, u, VO.tagline.text, lx + 4, ly + 350, 66, { at: VO.tagline.at, w: VO.tagline.w, wb: WB, color: C.ink, serif: true });
  const tp = E.outCubic(prog(u, VO.tagline.at + 3.5, VO.tagline.at + 4.5));
  if (tp > 0) {
    ctx.save(); ctx.globalAlpha = tp; ctx.font = font(42, 540, DISPLAY); ctx.fillStyle = C.blue;
    ctx.fillText('lic-booking-app.vercel.app', lx + 4, ly + 470 + (1 - tp) * 20); ctx.restore();
  }
}
