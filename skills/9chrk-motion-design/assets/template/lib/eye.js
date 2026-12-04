// A human eye drawn in code, lit by a screen at night. Pure function of its arguments.
// Units: the eye is 2 wide (corners at x = -1 / +1), drawn at half-width `s` px.
// eye(ctx, x, y, s, o):
//   o.side   +1 for the eye on screen right (inner corner at -1), -1 for screen left
//   o.open   0 closed .. 1 relaxed .. 1.4 wide in terror (sclera shows above the iris)
//   o.look   [lx, ly] in -1..1 (where the iris points)
//   o.pupil  pupil radius / iris radius (0.2 pinpoint .. 0.65 dark-adapted)
//   o.veins  0..1 bloodshot
//   o.reflect(ctx) draws the screen reflected on the cornea, in a 320x200 box
//   o.brow   { raise 0..1, knit 0..1 } or null
import * as M from './motion.js';
const { clamp, lerp, hash01, noise1, E, TAU, mix } = M;

export const IRIS = ['#5A3A22', '#7A5A2A', '#4F6B3A', '#4C6C8A', '#3A2618'];
export const SKIN = ['#8D5A44', '#C68B6B', '#5E3A2B', '#E0AC8A', '#A86E52'];

const bz = (a, b, c, d, t) => { const m = 1 - t; return m * m * m * a + 3 * m * m * t * b + 3 * m * t * t * c + t * t * t * d; };
const bzd = (a, b, c, d, t) => { const m = 1 - t; return 3 * m * m * (b - a) + 6 * m * t * (c - b) + 3 * t * t * (d - c); };

function lids(open, side) {
  const inner = [-side, 0.07], outer = [side, -0.05];
  const uy = lerp(0.17, -0.5, open), ly = lerp(0.17, 0.42, clamp(open));
  return {
    up: [inner, [-side * 0.42, uy], [side * 0.48, uy * 0.96], outer],
    lo: [outer, [side * 0.5, ly], [-side * 0.45, ly], inner],
  };
}
const pt = (c, t) => [bz(c[0][0], c[1][0], c[2][0], c[3][0], t), bz(c[0][1], c[1][1], c[2][1], c[3][1], t)];
const tan = (c, t) => [bzd(c[0][0], c[1][0], c[2][0], c[3][0], t), bzd(c[0][1], c[1][1], c[2][1], c[3][1], t)];
function curve(ctx, c, move = true) {
  if (move) ctx.moveTo(c[0][0], c[0][1]);
  ctx.bezierCurveTo(c[1][0], c[1][1], c[2][0], c[2][1], c[3][0], c[3][1]);
}
const shifted = (c, dy, k = 1) => c.map(([x, y], i) => [x * k, y + dy * (i === 0 || i === 3 ? 0.35 : 1)]);

// seeded geometry, cached per seed
const VEINS = new Map(), STRI = new Map();
function veinsOf(seed) {
  if (VEINS.has(seed)) return VEINS.get(seed);
  const out = [];
  [-1, 1].forEach((c, ci) => {
    for (let v = 0; v < 6; v++) {
      const k = ci * 10 + v;
      let x = c * 0.97, y = (hash01(k, seed) - 0.5) * 0.28;
      let a = (c > 0 ? Math.PI : 0) + (hash01(k, seed + 1) - 0.5) * 1.3;
      const pts = [[x, y]], n = 5 + Math.floor(hash01(k, seed + 2) * 5);
      for (let i = 0; i < n; i++) {
        a += (hash01(k * 31 + i, seed + 3) - 0.5) * 0.9;
        x += Math.cos(a) * 0.065; y += Math.sin(a) * 0.065;
        pts.push([x, y]);
        if (i === 2 && hash01(k, seed + 4) < 0.7) {   // one branch
          let bx = x, by = y, ba = a + (hash01(k, seed + 5) < 0.5 ? 0.8 : -0.8);
          const br = [[bx, by]];
          for (let j = 0; j < 3; j++) { ba += (hash01(k * 7 + j, seed + 6) - 0.5) * 0.8; bx += Math.cos(ba) * 0.05; by += Math.sin(ba) * 0.05; br.push([bx, by]); }
          out.push({ pts: br, w: 0.5 });
        }
      }
      out.push({ pts, w: 1 });
    }
  });
  VEINS.set(seed, out); return out;
}
function striOf(seed) {
  if (STRI.has(seed)) return STRI.get(seed);
  const out = [];
  for (let i = 0; i < 90; i++) out.push([(i / 90) * TAU + hash01(i, seed + 20) * 0.05, hash01(i, seed + 21), 0.55 + hash01(i, seed + 22) * 0.45]);
  STRI.set(seed, out); return out;
}

// Saccades: the gaze jumps between seeded targets `rate` times per beat, with a fast ease and a tremor.
export function saccade(u, seed, rate = 1.2, ax = 1, ay = 0.55) {
  const x = u * rate, k = Math.floor(x), f = x - k;
  const T = (i) => [(hash01(i, seed) * 2 - 1) * ax, (hash01(i, seed + 1) * 2 - 1) * ay];
  const a = T(k - 1), b = T(k), p = E.outCubic(clamp(f / 0.22));
  return [lerp(a[0], b[0], p) + noise1(u * 20, seed + 2) * 0.03, lerp(a[1], b[1], p) + noise1(u * 20, seed + 3) * 0.03];
}
// Blink closure 0..1 at beat times `times`: closes fast, reopens slower.
export function blink(u, times, close = 0.1, reopen = 0.26) {
  let c = 0;
  for (const tb of times) {
    const d = u - tb;
    if (d > -close && d < 0) c = Math.max(c, E.inQuad(1 + d / close));
    else if (d >= 0 && d < reopen) c = Math.max(c, 1 - E.outCubic(d / reopen));
  }
  return c;
}
// Nervous blinks between beats a and b: irregular, some doubled.
export function nervousBlinks(seed, a, b, every = 2.2) {
  const out = []; let t = a + hash01(0, seed) * every * 0.6, i = 1;
  while (t < b) {
    out.push(t);
    if (hash01(i, seed + 1) < 0.45) out.push(t + 0.42);
    t += every * (0.55 + hash01(i, seed + 2) * 0.9); i++;
  }
  return out;
}

export function eye(ctx, x, y, s, o = {}) {
  const { side = 1, open = 1, look = [0, 0], pupil = 0.45, veins = 0, seed = 1, iris = IRIS[0], lum = 0.92,
    reflect = null, rscale = 1, brow = null, bags = 0.3, skin = SKIN[0], red = 0 } = o;
  const L = lids(Math.max(0, open), side);
  ctx.save(); ctx.translate(x, y); ctx.scale(s, s);
  const sk = mix(skin, '#050406', 0.5);
  // socket: soft shadow above the lid, bags below
  ctx.lineCap = 'round';
  ctx.strokeStyle = 'rgba(10,4,6,0.22)'; ctx.lineWidth = 0.34;
  ctx.beginPath(); curve(ctx, shifted(L.up, -0.2, 1.02)); ctx.stroke();
  if (bags > 0) {
    ctx.strokeStyle = `rgba(60,20,50,${0.3 * bags})`; ctx.lineWidth = 0.16;
    ctx.beginPath(); curve(ctx, shifted(L.lo.slice().reverse(), 0.16, 0.86)); ctx.stroke();
  }
  // crease
  ctx.strokeStyle = mix(sk, '#000000', 0.45); ctx.lineWidth = 0.03;
  ctx.beginPath(); curve(ctx, shifted(L.up, -0.2 - 0.06 * clamp(open - 1, 0, 1), 0.92)); ctx.stroke();
  // brow (fear: inner end raised)
  if (brow) {
    const r = brow.raise ?? 0, kn = brow.knit ?? 0;
    const bi = [-side * 0.95, -0.98 - r * 0.22 - kn * 0.05], bm = [side * 0.05, -1.12 - r * 0.12], bo = [side * 1.15, -0.92 - r * 0.02];
    ctx.fillStyle = mix(sk, '#000000', 0.6);
    ctx.beginPath(); ctx.moveTo(bi[0], bi[1] + 0.07);
    ctx.quadraticCurveTo(bm[0], bm[1] + 0.05, bo[0], bo[1]);
    ctx.quadraticCurveTo(bm[0], bm[1] - 0.06, bi[0], bi[1] - 0.06);
    ctx.closePath(); ctx.fill();
  }
  if (open > 0.02) {
    ctx.save();
    ctx.beginPath(); curve(ctx, L.up); curve(ctx, L.lo, false); ctx.closePath(); ctx.clip();
    const ix = look[0] * 0.42, iy = look[1] * 0.22 + 0.02, ir = 0.43;
    // sclera
    const scl = ctx.createRadialGradient(ix * 0.5, iy, 0.1, 0, 0, 1.15);
    scl.addColorStop(0, mix('#F3EBE5', '#120c0e', 1 - lum));
    scl.addColorStop(0.55, mix(mix('#E7D2CB', '#E0A49C', veins * 0.5 + red * 0.3), '#120c0e', 1 - lum));
    scl.addColorStop(1, mix(mix('#B98078', '#C0464C', veins * 0.6 + red * 0.4), '#120c0e', 1 - lum * 0.9));
    ctx.fillStyle = scl; ctx.fillRect(-1.2, -1.2, 2.4, 2.4);
    // caruncle at the inner corner
    ctx.fillStyle = mix('#C77F7A', '#2a1014', 1 - lum); ctx.beginPath(); ctx.ellipse(-side * 0.95, 0.06, 0.1, 0.14, 0, 0, TAU); ctx.fill();
    // veins
    if (veins > 0.01) {
      ctx.strokeStyle = '#B5222E'; ctx.lineJoin = 'round';
      veinsOf(seed).forEach(({ pts, w }, i) => {
        const grow = clamp(veins * 1.6 - (i % 6) * 0.12);
        if (grow <= 0) return;
        const n = Math.max(2, Math.round(pts.length * grow));
        ctx.globalAlpha = 0.55 + 0.35 * veins; ctx.lineWidth = 0.011 * w;
        ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]);
        for (let k = 1; k < n; k++) ctx.lineTo(pts[k][0], pts[k][1]);
        ctx.stroke();
      });
      ctx.globalAlpha = 1;
    }
    // iris
    const ig = ctx.createRadialGradient(ix, iy, ir * pupil, ix, iy, ir);
    ig.addColorStop(0, mix(mix(iris, '#D9B36A', 0.35), '#000000', 0.2 * (1 - lum)));
    ig.addColorStop(0.55, iris);
    ig.addColorStop(1, mix(iris, '#000000', 0.6));
    ctx.fillStyle = ig; ctx.beginPath(); ctx.arc(ix, iy, ir, 0, TAU); ctx.fill();
    ctx.lineWidth = 0.008;
    striOf(seed).forEach(([a, c, l]) => {
      ctx.strokeStyle = c > 0.5 ? 'rgba(255,230,190,0.22)' : 'rgba(0,0,0,0.3)';
      const r0 = ir * pupil * 1.05, r1 = ir * (0.6 + 0.35 * l);
      ctx.beginPath(); ctx.moveTo(ix + Math.cos(a) * r0, iy + Math.sin(a) * r0); ctx.lineTo(ix + Math.cos(a) * r1, iy + Math.sin(a) * r1); ctx.stroke();
    });
    ctx.strokeStyle = 'rgba(0,0,0,0.6)'; ctx.lineWidth = 0.045; ctx.beginPath(); ctx.arc(ix, iy, ir * 0.975, 0, TAU); ctx.stroke();
    ctx.fillStyle = '#050404'; ctx.beginPath(); ctx.arc(ix, iy, ir * pupil, 0, TAU); ctx.fill();
    // the screen, reflected on the cornea
    const rx = ix * 0.7 - 0.05, ry = iy * 0.7 - 0.06, rw = 0.42 * rscale, rh = 0.27 * rscale;
    ctx.save();
    ctx.beginPath(); ctx.arc(ix, iy, ir * 1.02, 0, TAU); ctx.clip();
    ctx.translate(rx, ry); ctx.rotate(-0.05);
    ctx.globalAlpha = 0.9;
    M.rrect(ctx, -rw / 2, -rh / 2, rw, rh, rh * 0.09); ctx.fillStyle = 'rgba(28,32,48,0.8)'; ctx.fill();
    if (reflect) { ctx.save(); M.rrect(ctx, -rw / 2, -rh / 2, rw, rh, rh * 0.09); ctx.clip(); ctx.translate(-rw / 2, -rh / 2); ctx.scale(rw / 320, rh / 200); reflect(ctx); ctx.restore(); }
    ctx.globalAlpha = 0.55; ctx.strokeStyle = '#DDE3FF'; ctx.lineWidth = rh * 0.025;
    M.rrect(ctx, -rw / 2, -rh / 2, rw, rh, rh * 0.09); ctx.stroke();
    const sh = ctx.createLinearGradient(-rw / 2, -rh / 2, rw / 2, rh / 2);
    sh.addColorStop(0, 'rgba(255,255,255,0.16)'); sh.addColorStop(0.45, 'rgba(255,255,255,0.02)'); sh.addColorStop(1, 'rgba(255,255,255,0)');
    ctx.globalAlpha = 1; ctx.fillStyle = sh; ctx.fillRect(-rw / 2, -rh / 2, rw, rh);
    ctx.restore();
    // catchlight
    ctx.fillStyle = 'rgba(255,255,255,0.92)';
    ctx.beginPath(); ctx.ellipse(rx - rw * 0.62, ry - rh * 0.55, 0.03, 0.022, -0.4, 0, TAU); ctx.fill();
    // lid shadow on the ball (roundness), then the red of the room
    const ls = ctx.createLinearGradient(0, -0.75, 0, 0.15);
    ls.addColorStop(0, 'rgba(25,6,8,0.6)'); ls.addColorStop(1, 'rgba(25,6,8,0)');
    ctx.fillStyle = ls; ctx.fillRect(-1.2, -1.2, 2.4, 1.4);
    if (red > 0) { ctx.globalCompositeOperation = 'multiply'; ctx.fillStyle = mix('#FFFFFF', '#FF6A70', red); ctx.fillRect(-1.2, -1.2, 2.4, 2.4); }
    ctx.restore();
    // lower waterline
    ctx.strokeStyle = mix('#C98078', '#1a0a0c', 1 - lum); ctx.lineWidth = 0.035;
    ctx.beginPath(); curve(ctx, L.lo); ctx.stroke();
    // the wet line: a thin specular along the lower lid (tear film), brightest under the iris
    if (open > 0.2) {
      const wl = ctx.createLinearGradient(-1, 0, 1, 0);
      wl.addColorStop(0, 'rgba(255,255,255,0)'); wl.addColorStop(0.5 + look[0] * 0.2, `rgba(255,255,255,${0.42 * lum})`); wl.addColorStop(1, 'rgba(255,255,255,0)');
      ctx.strokeStyle = wl; ctx.lineWidth = 0.014;
      ctx.beginPath(); curve(ctx, shifted(L.lo, -0.03, 0.96)); ctx.stroke();
    }
  }
  // upper lash line + lashes (they ride the lid, so a blink drags them down)
  ctx.strokeStyle = '#120908'; ctx.lineWidth = 0.055; ctx.lineJoin = 'round';
  ctx.beginPath(); curve(ctx, L.up); ctx.stroke();
  const NL = s > 420 ? 46 : 24;
  ctx.lineWidth = s > 420 ? 0.02 * 420 / s + 0.004 : 0.02;
  for (let i = 0; i < NL; i++) {
    const t = 0.1 + (i / (NL - 1)) * 0.86;
    const [px, py] = pt(L.up, t); const [tx, ty] = tan(L.up, t);
    const tl = Math.hypot(tx, ty) || 1;
    let nx = ty / tl, ny = -tx / tl; if (ny > 0) { nx = -nx; ny = -ny; }
    // open: lashes sweep up; closed: they hang down off the lid
    const dir = clamp(open / 0.4) * 2 - 1;
    ny *= dir; nx += (hash01(i, seed + 41) - 0.5) * 0.35;
    const len = (0.1 + 0.07 * hash01(i, seed + 40) + 0.05 * Math.sin(Math.PI * t)) * (s > 420 ? 0.8 : 1);
    const flick = side * (t - 0.3) * 0.12;
    ctx.beginPath(); ctx.moveTo(px, py);
    ctx.quadraticCurveTo(px + nx * len * 0.6, py + ny * len * 0.6, px + nx * len + flick, py + ny * len * 0.9 - 0.02 * dir);
    ctx.stroke();
  }
  if (open > 0.15) {   // a few short lower lashes
    ctx.lineWidth = 0.012; ctx.globalAlpha = 0.6;
    for (let i = 0; i < 9; i++) {
      const t = 0.2 + (i / 8) * 0.6; const [px, py] = pt(L.lo, t);
      ctx.beginPath(); ctx.moveTo(px, py); ctx.lineTo(px + side * (0.5 - t) * 0.03, py + 0.05); ctx.stroke();
    }
    ctx.globalAlpha = 1;
  }
  ctx.restore();
}

// The screen's own light on a face: cold, from the front and below, flickering with what it shows.
export function screenLight(ctx, u, x, y, r, amount = 0.16, flick = 0) {
  const a = amount * (0.88 + 0.12 * noise1(u * 9, 17)) + flick;
  ctx.save(); ctx.globalCompositeOperation = 'screen';
  const g = ctx.createRadialGradient(x, y, r * 0.05, x, y, r);
  g.addColorStop(0, `rgba(150,170,255,${clamp(a)})`); g.addColorStop(1, 'rgba(150,170,255,0)');
  ctx.fillStyle = g; ctx.fillRect(x - r, y - r, r * 2, r * 2); ctx.restore();
}

// A band of skin lit by a screen, the eyes' frame. `light` 0..1 is the screen glow on the face.
export function skinBand(ctx, x, y, w, h, skin, light = 1, red = 0) {
  const base = mix(skin, '#060508', 0.55);
  const g = ctx.createLinearGradient(0, y, 0, y + h);
  g.addColorStop(0, mix(base, '#000000', 0.45));
  g.addColorStop(0.5, mix(mix(base, '#8E9AC0', 0.12 * light), '#E5484D', red * 0.25));
  g.addColorStop(1, mix(base, '#000000', 0.5));
  ctx.fillStyle = g; ctx.fillRect(x, y, w, h);
}
