// Shared drawing kit for the LIC Booking film. Pure functions of their arguments.
import * as M from './motion.js';
const { E, prog, lerp, clamp, springU, SPRING, font, rrect, hash01, noise1 } = M;

export const DISPLAY = 'Display', SERIF = 'UI';
// App tokens, measured from the real UI's computed styles (preview bench, 18 Nov 2026).
export const C = {
  night: '#0B0B0F', paper: '#F5F5F7', white: '#FFFFFF', ink: '#1D1D1F', body: '#424245', grey: '#6E6E73',
  line: '#E7E9ED', blue: '#0071E3', red: '#E5484D',
  free: ['#E2F4EA', '#238650'], booked: ['#FDE8EA', '#B3444D'], own: ['#E3EEFC', '#2C65AE'],
};

// ------------------------------------------------------------------ kinetic words (Insyder style, clean)
// Reveal `str` word by word from beat `at` (or the measured per-word onsets opts.w, in beats).
// Each word comes out of focus: blur -> sharp, a short rise, opacity; it leaves the same way (opts.exit).
// No boxes, no outlines: a key word is set in colour, opts.hl = { index: color } (a soft two-tone gradient).
// Medium weight, tight tracking, modest sizes (56-76 px at 1080p): it should read like the product, not captions.
const TXT_SPRING = { stiffness: 210, damping: 24 };
export function words(ctx, u, str, x, y, size, opts = {}) {
  const { at = 0, wb = 0.72, color = C.ink, weight = 560, serif = false, hl = {},
    exit = 1e9, align = 'left', track = -0.022, rise = 0.3, w = null } = opts;
  if (u < at - 0.3) return 0;
  const f = serif ? font(size, 400, SERIF) : font(size, weight, DISPLAY);
  ctx.font = f;
  if ('letterSpacing' in ctx) ctx.letterSpacing = `${track * size}px`;
  const parts = str.split(' ');
  const space = ctx.measureText(' ').width;
  const widths = parts.map((p) => ctx.measureText(p).width);
  const total = widths.reduce((a, b) => a + b, 0) + space * (parts.length - 1);
  let cx = align === 'center' ? x - total / 2 : align === 'right' ? x - total : x;
  parts.forEach((p, i) => {
    const u0 = (w && w[i] != null ? w[i] : at + i * wb) - 0.08;   // a hair early: the eye reads before the ear
    const k = springU(u, u0, TXT_SPRING);
    const ex = E.inOutCubic(prog(u, exit + i * 0.05, exit + 0.45 + i * 0.05));
    if (k > 0.001 && ex < 1) {
      const kk = clamp(k);
      ctx.save();
      ctx.globalAlpha *= clamp(k * 1.25) * (1 - ex);
      const blur = (1 - kk) * size * 0.2 + ex * size * 0.16;
      if (blur > 0.25) ctx.filter = `blur(${blur.toFixed(2)}px)`;
      const dy = (1 - k) * size * rise - ex * size * 0.22;
      if (hl[i]) {
        const g = ctx.createLinearGradient(cx, 0, cx + widths[i], 0);
        g.addColorStop(0, hl[i]); g.addColorStop(1, M.mix(hl[i], '#FFFFFF', 0.28));
        ctx.fillStyle = g;
      } else ctx.fillStyle = color;
      ctx.fillText(p, cx, y + dy);
      ctx.restore();
    }
    cx += widths[i] + space;
  });
  if ('letterSpacing' in ctx) ctx.letterSpacing = '0px';
  return total;
}

// ------------------------------------------------------------------ backdrop (one visual world)
// The Insyder ground: a flat tone with a faint square grid that fades out toward the edges.
export function backdrop(ctx, dark = false, step = 54) {
  const W = M.W, H = M.H;
  ctx.fillStyle = dark ? '#0B0709' : C.paper; ctx.fillRect(0, 0, W, H);
  ctx.save();
  ctx.strokeStyle = dark ? 'rgba(255,255,255,0.045)' : 'rgba(15,23,42,0.05)'; ctx.lineWidth = 1;
  ctx.beginPath();
  for (let x = (W / 2) % step; x < W; x += step) { ctx.moveTo(x + 0.5, 0); ctx.lineTo(x + 0.5, H); }
  for (let y = (H / 2) % step; y < H; y += step) { ctx.moveTo(0, y + 0.5); ctx.lineTo(W, y + 0.5); }
  ctx.stroke();
  const g = ctx.createRadialGradient(W / 2, H / 2, H * 0.25, W / 2, H / 2, W * 0.62);
  const bg = dark ? '11,7,9' : '245,245,247';
  g.addColorStop(0, `rgba(${bg},0)`); g.addColorStop(1, `rgba(${bg},1)`);
  ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  ctx.restore();
}

// ------------------------------------------------------------------ cursor
export function cursor(ctx, x, y, s = 1, { fill = '#fff', stroke = '#111', click = -1, clickColor = C.red } = {}) {
  ctx.save();
  ctx.translate(x, y); ctx.scale(s, s);
  if (click >= 0 && click < 1) {
    ctx.strokeStyle = clickColor; ctx.lineWidth = 3 * (1 - click); ctx.globalAlpha *= 1 - click;
    ctx.beginPath(); ctx.arc(0, 0, 10 + click * 34, 0, M.TAU); ctx.stroke();
    ctx.globalAlpha = 1;
  }
  ctx.beginPath();
  ctx.moveTo(0, 0); ctx.lineTo(0, 34); ctx.lineTo(8, 26); ctx.lineTo(14, 39); ctx.lineTo(20, 36); ctx.lineTo(14, 23); ctx.lineTo(25, 23);
  ctx.closePath();
  ctx.shadowColor = 'rgba(0,0,0,0.25)'; ctx.shadowBlur = 8; ctx.shadowOffsetY = 3;
  ctx.fillStyle = fill; ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.lineJoin = 'round'; ctx.lineWidth = 2.2; ctx.strokeStyle = stroke; ctx.stroke();
  ctx.restore();
}

// ------------------------------------------------------------------ icons (paths, no glyph fallback)
export function check(ctx, x, y, s, color, w = 2.4) {
  ctx.save(); ctx.strokeStyle = color; ctx.lineWidth = w; ctx.lineCap = 'round'; ctx.lineJoin = 'round';
  ctx.beginPath(); ctx.moveTo(x - 6 * s, y); ctx.lineTo(x - 2 * s, y + 4 * s); ctx.lineTo(x + 6 * s, y - 5 * s); ctx.stroke(); ctx.restore();
}
export function dash(ctx, x, y, s, color) {
  ctx.save(); ctx.strokeStyle = color; ctx.lineWidth = 2; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.moveTo(x - 5 * s, y); ctx.lineTo(x + 5 * s, y); ctx.stroke(); ctx.restore();
}
export function calIcon(ctx, x, y, s, color) {
  ctx.save(); ctx.strokeStyle = color; ctx.lineWidth = 1.8; ctx.lineJoin = 'round';
  rrect(ctx, x - 8 * s, y - 7 * s, 16 * s, 15 * s, 3 * s); ctx.stroke();
  ctx.beginPath(); ctx.moveTo(x - 8 * s, y - 2 * s); ctx.lineTo(x + 8 * s, y - 2 * s);
  ctx.moveTo(x - 4 * s, y - 10 * s); ctx.lineTo(x - 4 * s, y - 6 * s); ctx.moveTo(x + 4 * s, y - 10 * s); ctx.lineTo(x + 4 * s, y - 6 * s); ctx.stroke();
  check(ctx, x, y + 3 * s, s * 0.55, color, 1.6);
  ctx.restore();
}

// ------------------------------------------------------------------ planning grid (rebuilt from the app)
export const ROOMS = [
  ['Amsterdam', 'LIC.1.01 · 2 places'], ['Athens', 'LIC.1.02 · 4 places'], ['Barcelona', 'LIC.1.03 · 4 places'],
  ['Nairobi', 'LIC.2.07 · 4 places'], ['Buenos Aires', 'LIC.1.04 · 6 places'], ['Cairo', 'LIC.2.05 · 6 places'],
];
export const HOURS = ['08:00', '09:00', '10:00', '11:00', '12:00', '13:00', '14:00', '15:00'];
export const GRID = { w: 1180, rowH: 64, head: 70, nameW: 260, tileW: 100, tileH: 38, gap: 12, pad: 28 };
export const gridH = () => GRID.pad + GRID.head + ROOMS.length * GRID.rowH + GRID.pad;
export const tileXY = (r, c) => [GRID.pad + GRID.nameW + c * (GRID.tileW + GRID.gap) + GRID.tileW / 2, GRID.pad + GRID.head + r * GRID.rowH + GRID.rowH / 2];

// state(r, c) -> { kind: 'free'|'booked'|'own', flip: 0..1 (pop when it just changed) }
export function planningCard(ctx, x, y, state, { title = 'Jeudi 19 novembre', alpha = 1 } = {}) {
  const w = GRID.w, h = gridH();
  ctx.save(); ctx.translate(x, y); ctx.globalAlpha *= alpha;
  ctx.shadowColor = 'rgba(15,23,42,0.18)'; ctx.shadowBlur = 50; ctx.shadowOffsetY = 24;
  rrect(ctx, 0, 0, w, h, 24); ctx.fillStyle = C.white; ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.fillStyle = C.ink; ctx.font = font(22, 650, DISPLAY); ctx.fillText(title, GRID.pad, GRID.pad + 26);
  ctx.fillStyle = C.grey; ctx.font = font(15, 500, DISPLAY);
  HOURS.forEach((hh, c) => { const [tx] = tileXY(0, c); ctx.textAlign = 'center'; ctx.fillText(hh, tx, GRID.pad + 60); });
  ctx.textAlign = 'left';
  ROOMS.forEach(([name, sub], r) => {
    const ry = GRID.pad + GRID.head + r * GRID.rowH;
    ctx.strokeStyle = C.line; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(GRID.pad, ry); ctx.lineTo(w - GRID.pad, ry); ctx.stroke();
    ctx.fillStyle = C.ink; ctx.font = font(18, 620, DISPLAY); ctx.fillText(name, GRID.pad, ry + 30);
    ctx.fillStyle = C.grey; ctx.font = font(13, 450, DISPLAY); ctx.fillText(sub, GRID.pad, ry + 50);
    HOURS.forEach((_, c) => {
      const st = state(r, c); const [tx, ty] = tileXY(r, c);
      const pal = C[st.kind];
      const pop = 1 + 0.18 * Math.sin(Math.PI * clamp(st.flip ?? 1)) * (st.flip < 1 ? 1 : 0);
      ctx.save(); ctx.translate(tx, ty); ctx.scale(pop, pop);
      rrect(ctx, -GRID.tileW / 2, -GRID.tileH / 2, GRID.tileW, GRID.tileH, 7); ctx.fillStyle = pal[0]; ctx.fill();
      ctx.strokeStyle = pal[1] + '40'; ctx.lineWidth = 1.2; ctx.stroke();
      if (st.kind === 'free') check(ctx, 0, 0, 1, pal[1]);
      else if (st.kind === 'booked') dash(ctx, 0, 0, 1, pal[1]);
      else calIcon(ctx, 0, 0, 1, pal[1]);
      ctx.restore();
    });
  });
  ctx.restore();
  return [w, h];
}

// ------------------------------------------------------------------ small chrome
export function caption(ctx, str, x, y, color = 'rgba(110,110,115,0.9)') {
  ctx.save(); ctx.font = font(15, 500, DISPLAY); ctx.fillStyle = color; ctx.fillText(str, x, y); ctx.restore();
}
export function shadowCard(ctx, x, y, w, h, r = 22, fillc = C.white, blur = 50, oy = 24, sa = 0.16) {
  ctx.save(); ctx.shadowColor = `rgba(15,23,42,${sa})`; ctx.shadowBlur = blur; ctx.shadowOffsetY = oy;
  rrect(ctx, x, y, w, h, r); ctx.fillStyle = fillc; ctx.fill(); ctx.restore();
}
export function jitter(u, i, amp, speed = 3) {
  return [noise1(u * speed + i * 13.1, 7) * amp, noise1(u * speed + i * 7.7, 11) * amp];
}
export { hash01, lerp, prog, clamp, E, springU, SPRING, font, rrect };
