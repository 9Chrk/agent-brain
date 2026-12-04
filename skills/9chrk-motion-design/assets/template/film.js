// LIC Booking — Pendant que tu dors. Pure function of time: window.seek(t) paints frame t.
// Plan: docs/shotlist.md. Timing: timing.js (beats, 120 bpm). One file per scene in scenes/.
import * as M from './lib/motion.js';
import { DISPLAY, SERIF, hash01 } from './lib/kit.js';
import { S, VO } from './timing.js';
import { sClock, sWall, sPair, sHuit, sRush, LOSS, tickAt } from './scenes/act1.js';
import { sSleep, sVeille, sOpen, sWake, sEnd, mineAt, CARD_AT, LOGO_AT } from './scenes/act2.js';
const { W, H, font, prog, E } = M;

// Visual accents for the picture-side hit list (render --hits). The bespoke score (audio/score.py)
// voices the film's own events from the same timing, so these labels are for checking sync.
const HITS = [
  ...[8, 7, 6, 5, 4, 3, 2, 1].map((k) => [tickAt(k), `tick 07:59:${60 - k}`, 'tick']),
  [VO.tous.at, 'wall of eyes', 'whoosh'], [VO.yeux.at, 'cut to the pair', 'thud'],
  [S.huit[0], '08:00 slams', 'impact'], [S.ruee[0], 'grid lands', 'thud'],
  [VO.rame.at, 'cut: spinner in the eyes', 'click'], [S.perte[0], 'back to the grid', 'whoosh'],
  [LOSS, 'your room is gone', 'thud'], [S.dors[0], 'cut to the sleeper', 'sub'],
  [S.veille[0], 'the day before', 'whoosh'], [mineAt(0), 'first tile is yours', 'bell'],
  [CARD_AT, 'confirmed card', 'pop'], [LOGO_AT, 'logo', 'impact'],
];

// ---------------------------------------------------------------- lens & light (post, once per frame)
// Focus pulls: each cut lands soft and snaps sharp in ~0.1 s (a camera finding focus, not a fade).
const CUTS = [VO.tous.at, VO.yeux.at, S.huit[0], S.ruee[0], VO.rame.at, S.perte[0], VO.partie.at + 1.1,
  S.veille[0], S.end[0]];
// Impacts: chromatic aberration that decays (the lens shaken by the hit).
const IMPACTS = [[S.huit[0], 1], [LOSS, 0.5], [VO.partie.at + 0.1, 0.35], [LOGO_AT, 0.3]];
const decay = (u, list, tau) => list.reduce((m, [c, a]) => (u >= c ? Math.max(m, a * Math.exp(-(u - c) / tau)) : m), 0);
const focusBlur = (u) => 11 * decay(u, CUTS.map((c) => [c, 1]), 0.11);
const aberr = (u) => 9 * decay(u, IMPACTS, 0.3);
// Bloom only where light is the subject (the clock in the eye, the 08:00 slam, the eyes): never on the UI.
const bloom = (u) => (u < S.ruee[0] ? 0.42 : (u >= VO.rame.at && u < S.perte[0]) || (u >= VO.partie.at + 1.1 && u < S.dors[0]) ? 0.34 : 0);

let GRAIN = [], TMP, TCTX, SMALL, SCTX, CH, CHX;
M.film({
  fonts: [font(100, 700, DISPLAY), font(100, 400, SERIF)],
  images: {
    bookings: 'assets/shots/bookings.png',
    pill: 'assets/shots/pill_armed.png',
    lisbon: 'assets/shots/card_lisbon.png',
  },
  hits: HITS,
  init() {
    // four seeded grain tiles, cycled per frame (never Math.random)
    GRAIN = [0, 1, 2, 3].map((k) => {
      const c = document.createElement('canvas'); c.width = c.height = 256;
      const g = c.getContext('2d'); const im = g.createImageData(256, 256);
      for (let i = 0; i < 256 * 256; i++) { const v = hash01(i + k * 70001, 99) * 255; im.data.set([v, v, v, 255], i * 4); }
      g.putImageData(im, 0, 0); return c;
    });
    const mk = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d')]; };
    [TMP, TCTX] = mk(W, H); [SMALL, SCTX] = mk(W / 4, H / 4); [CH, CHX] = mk(W, H);
  },
  draw(ctx, u, t, IMG) {
    if (u < VO.tous.at) sClock(ctx, u);
    else if (u < VO.yeux.at) sWall(ctx, u);
    else if (u < S.huit[0]) sPair(ctx, u);
    else if (u < S.ruee[0]) sHuit(ctx, u);
    else if (u < S.dors[0]) sRush(ctx, u);
    else if (u < S.veille[0]) {
      sSleep(ctx, u);
      const x = prog(u, S.dors[0], S.dors[0] + 0.45);   // dissolve: their closed lid melts into yours
      if (x < 1) { ctx.save(); ctx.globalAlpha = 1 - E.inOutSine(x); sRush(ctx, u); ctx.restore(); }
    }
    else if (u < S.ouverture[0]) sVeille(ctx, u, IMG);
    else if (u < S.reveil[0]) sOpen(ctx, u, IMG);
    else if (u < S.end[0]) sWake(ctx, u, IMG);
    else sEnd(ctx, u);
  },
  post(ctx, u, t) {
    const src = ctx.canvas;
    // 1. bloom: highlights only (contrast pushes the mids to black), blurred at quarter size, screened back
    const bl = bloom(u) + 0.25 * decay(u, [[S.huit[0], 1]], 0.4);
    if (bl > 0.01) {
      SCTX.save(); SCTX.clearRect(0, 0, W / 4, H / 4);
      SCTX.filter = 'brightness(0.85) contrast(2.6) blur(5px)'; SCTX.drawImage(src, 0, 0, W / 4, H / 4); SCTX.restore();
      ctx.save(); ctx.globalCompositeOperation = 'screen'; ctx.globalAlpha = bl; ctx.drawImage(SMALL, 0, 0, W, H); ctx.restore();
    }
    // 2. chromatic aberration on impacts: red and cyan planes pulled apart, then added back together
    const d = aberr(u);
    if (d > 0.4) {
      TCTX.save(); TCTX.globalCompositeOperation = 'copy'; TCTX.drawImage(src, 0, 0);
      TCTX.globalCompositeOperation = 'multiply'; TCTX.fillStyle = '#00FFFF'; TCTX.fillRect(0, 0, W, H); TCTX.restore();
      CHX.save(); CHX.globalCompositeOperation = 'copy'; CHX.drawImage(src, 0, 0);
      CHX.globalCompositeOperation = 'multiply'; CHX.fillStyle = '#FF0000'; CHX.fillRect(0, 0, W, H); CHX.restore();
      ctx.save(); ctx.fillStyle = '#000'; ctx.fillRect(0, 0, W, H);
      ctx.globalCompositeOperation = 'lighter';
      ctx.drawImage(TMP, -d * 0.5, 0); ctx.drawImage(CH, d * 0.5, d * 0.15); ctx.restore();
    }
    // 3. focus pull after each cut
    const fb = focusBlur(u);
    if (fb > 0.35) {
      TCTX.save(); TCTX.globalCompositeOperation = 'copy'; TCTX.drawImage(src, 0, 0); TCTX.restore();
      ctx.save(); ctx.filter = `blur(${fb.toFixed(2)}px)`; ctx.drawImage(TMP, 0, 0); ctx.restore();
    }
    // 4. film grain
    const f = Math.floor(t * 60) % 4;
    ctx.save(); ctx.globalAlpha = 0.045; ctx.globalCompositeOperation = 'overlay';
    ctx.fillStyle = ctx.createPattern(GRAIN[f], 'repeat'); ctx.fillRect(0, 0, W, H);
    ctx.restore();
  },
});
