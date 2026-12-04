// The sleeper: a flat illustration drawn in code, in a 1920x1080 reference space.
// bedroom(ctx, u, o): o.day 0..1 (night -> morning), o.awake 0..1, o.phoneLit (beat it lights, or Infinity),
// o.zUntil (no new Zz bubbles after this beat), o.clock (string on the bedside clock).
import * as M from '../lib/motion.js';
import { C, DISPLAY, font, rrect, clamp, prog, E, springU, SPRING, check } from '../lib/kit.js';
import { VO } from '../timing.js';
const { mix, TAU, hash01 } = M;

export const BREATH = 4;          // beats per breath (2 s)
// phase origin: a snore peaks 1.1 beats before « toi, tu dors » (in the pause after « Pendant ce temps… »)
export const BREATH0 = VO.dors.at - 1.1 - 0.6 - BREATH;
export const breath = (u) => 0.5 - 0.5 * Math.cos((TAU * (u - BREATH0)) / BREATH);
export const snoreAt = (k) => BREATH0 + k * BREATH + 0.6;   // snore peak, mid-inhale (used by the score)

function zBubble(ctx, x, y, s, a, str) {
  ctx.save(); ctx.globalAlpha *= a; ctx.translate(x, y); ctx.scale(s, s);
  ctx.font = font(44, 750, DISPLAY);
  const w = ctx.measureText(str).width + 40, h = 66;
  ctx.shadowColor = 'rgba(30,40,80,0.18)'; ctx.shadowBlur = 24; ctx.shadowOffsetY = 10;
  rrect(ctx, -w / 2, -h / 2, w, h, 33); ctx.fillStyle = '#FFFFFF'; ctx.fill();
  ctx.shadowColor = 'transparent';
  // tail toward the sleeper (down-left)
  ctx.beginPath(); ctx.moveTo(-w / 2 + 18, h / 2 - 8); ctx.lineTo(-w / 2 - 4, h / 2 + 16); ctx.lineTo(-w / 2 + 36, h / 2 - 2); ctx.closePath(); ctx.fill();
  ctx.fillStyle = C.blue; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  ctx.fillText(str, 0, 3);
  ctx.restore();
}

export function bedroom(ctx, u, o = {}) {
  const { day = 0, awake = 0, phoneLit = Infinity, zUntil = Infinity, clock = '02:14' } = o;
  const b = awake > 0.5 ? 0.35 : breath(u);
  // ---- wall + floor
  const wallT = mix('#E4E9F3', '#F6F1E8', day), wallB = mix('#D3DAE8', '#EDE5D8', day);
  const g = ctx.createLinearGradient(0, 0, 0, 1080); g.addColorStop(0, wallT); g.addColorStop(1, wallB);
  ctx.fillStyle = g; ctx.fillRect(-400, -200, 2720, 1480);
  ctx.fillStyle = mix('#C3CBDB', '#DCCFBC', day); ctx.fillRect(-400, 880, 2720, 600);
  // ---- window: night sky -> morning
  const wx = 1150, wy = 120, ww = 420, wh = 340;
  rrect(ctx, wx, wy, ww, wh, 22); ctx.fillStyle = '#FFFFFF'; ctx.fill();
  ctx.save(); rrect(ctx, wx + 14, wy + 14, ww - 28, wh - 28, 12); ctx.clip();
  const sg = ctx.createLinearGradient(0, wy, 0, wy + wh);
  sg.addColorStop(0, mix('#141B36', '#8CC4F2', day)); sg.addColorStop(1, mix('#2E3A66', '#DDEEFB', day));
  ctx.fillStyle = sg; ctx.fillRect(wx, wy, ww, wh);
  for (let i = 0; i < 14; i++) {   // stars twinkle at night
    const sx = wx + 30 + hash01(i, 3) * (ww - 60), sy = wy + 26 + hash01(i, 5) * (wh - 120);
    const tw = 0.5 + 0.5 * Math.sin(u * 1.3 + i * 2.1);
    ctx.globalAlpha = (1 - day) * (0.35 + 0.65 * tw); ctx.fillStyle = '#FFFFFF';
    ctx.beginPath(); ctx.arc(sx, sy, 1.6 + hash01(i, 9) * 1.6, 0, TAU); ctx.fill();
  }
  ctx.globalAlpha = 1;
  // moon sets, sun rises
  const mx = wx + 300, my = wy + 90 + day * 260;
  ctx.fillStyle = '#F6EFD6'; ctx.beginPath(); ctx.arc(mx, my, 36, 0, TAU); ctx.fill();
  ctx.fillStyle = mix('#141B36', '#8CC4F2', day); ctx.beginPath(); ctx.arc(mx + 14, my - 10, 32, 0, TAU); ctx.fill();
  const sy = wy + wh + 40 - day * 210;
  ctx.fillStyle = '#FFD37A'; ctx.globalAlpha = day; ctx.beginPath(); ctx.arc(wx + 120, sy, 46, 0, TAU); ctx.fill(); ctx.globalAlpha = 1;
  ctx.restore();
  ctx.fillStyle = '#FFFFFF'; ctx.fillRect(wx + ww / 2 - 6, wy + 14, 12, wh - 28);   // mullion
  // ---- bed
  ctx.fillStyle = '#3A4766'; rrect(ctx, 600, 470, 70, 420, 26); ctx.fill();               // headboard
  ctx.fillStyle = '#2E3956'; rrect(ctx, 620, 780, 1040, 90, 22); ctx.fill();              // base
  ctx.fillRect(650, 860, 26, 40); ctx.fillRect(1610, 860, 26, 40);                        // legs
  ctx.fillStyle = '#FFFFFF'; rrect(ctx, 650, 700, 1000, 100, 30); ctx.fill();             // mattress
  // pillow
  ctx.save(); ctx.shadowColor = 'rgba(30,40,80,0.12)'; ctx.shadowBlur = 20; ctx.shadowOffsetY = 6;
  ctx.fillStyle = '#FFFFFF'; rrect(ctx, 680, 618, 250, 100, 46); ctx.fill(); ctx.restore();
  ctx.fillStyle = '#EDF0F6'; rrect(ctx, 692, 676, 226, 30, 15); ctx.fill();
  // ---- head (lying, face to camera, tilted)
  const hx = 812, hy = 628 - b * 3;
  ctx.save(); ctx.translate(hx, hy); ctx.rotate(-0.28 + awake * 0.12);
  ctx.fillStyle = '#E8B48E'; ctx.beginPath(); ctx.arc(0, 0, 62, 0, TAU); ctx.fill();          // face
  ctx.fillStyle = '#2A211C'; ctx.beginPath(); ctx.arc(0, -8, 66, Math.PI * 0.98, Math.PI * 2.02); // hair
  ctx.quadraticCurveTo(40, -30, 0, -34); ctx.quadraticCurveTo(-40, -28, -66, -6); ctx.fill();
  ctx.fillStyle = '#E8B48E'; ctx.beginPath(); ctx.arc(-62, 8, 12, 0, TAU); ctx.fill();         // ear
  ctx.strokeStyle = '#2A211C'; ctx.lineWidth = 4.5; ctx.lineCap = 'round';
  if (awake < 0.5) {   // closed eyes: soft arcs
    for (const ex of [-22, 22]) { ctx.beginPath(); ctx.arc(ex, 4, 11, 0.15 * Math.PI, 0.85 * Math.PI); ctx.stroke(); }
  } else {
    ctx.fillStyle = '#2A211C';
    for (const ex of [-22, 22]) { ctx.beginPath(); ctx.ellipse(ex, 6, 6, 7.5 * clamp((awake - 0.5) * 2 + 0.2), 0, 0, TAU); ctx.fill(); }
  }
  ctx.fillStyle = 'rgba(232,110,110,0.28)';
  ctx.beginPath(); ctx.arc(-34, 26, 11, 0, TAU); ctx.arc(34, 26, 11, 0, TAU); ctx.fill();         // blush
  if (awake < 0.5) {   // snoring mouth opens with the inhale
    ctx.fillStyle = '#7A3B36'; ctx.beginPath(); ctx.ellipse(2, 36, 7 + b * 3, 3 + b * 9, 0, 0, TAU); ctx.fill();
  } else {
    ctx.strokeStyle = '#7A3B36'; ctx.lineWidth = 4; ctx.beginPath(); ctx.arc(2, 28, 13, 0.2 * Math.PI, 0.8 * Math.PI); ctx.stroke();
  }
  ctx.restore();
  // ---- blanket rises with each breath
  const lift = b * 12;
  ctx.save();
  ctx.shadowColor = 'rgba(30,40,80,0.16)'; ctx.shadowBlur = 26; ctx.shadowOffsetY = 8;
  ctx.beginPath();
  ctx.moveTo(860, 800);
  ctx.lineTo(862, 700);
  ctx.bezierCurveTo(880, 650 - lift * 0.5, 960, 628 - lift, 1060, 626 - lift);
  ctx.bezierCurveTo(1180, 624 - lift, 1260, 640 - lift * 0.6, 1360, 650);
  ctx.bezierCurveTo(1460, 640, 1540, 652, 1600, 690);
  ctx.quadraticCurveTo(1650, 720, 1650, 800);
  ctx.closePath();
  const bg = ctx.createLinearGradient(0, 620, 0, 800); bg.addColorStop(0, '#5E8FE6'); bg.addColorStop(1, '#2F64C8');
  ctx.fillStyle = bg; ctx.fill();
  ctx.restore();
  // folded sheet band + arm on top
  ctx.fillStyle = '#FFFFFF';
  ctx.beginPath(); ctx.moveTo(862, 704); ctx.bezierCurveTo(880, 664 - lift * 0.5, 920, 646 - lift, 960, 640 - lift);
  ctx.lineTo(968, 676 - lift * 0.7); ctx.bezierCurveTo(930, 682, 900, 696, 870, 730); ctx.closePath(); ctx.fill();
  ctx.strokeStyle = '#E8B48E'; ctx.lineWidth = 30; ctx.lineCap = 'round';
  ctx.beginPath(); ctx.moveTo(930, 668 - lift * 0.8); ctx.quadraticCurveTo(1000, 690 - lift * 0.6, 1070, 668 - lift * 0.9); ctx.stroke();
  // ---- nightstand, clock, phone
  ctx.fillStyle = '#C8B597'; rrect(ctx, 1690, 690, 180, 190, 14); ctx.fill();
  ctx.fillStyle = '#B5A180'; ctx.fillRect(1700, 760, 160, 4);
  ctx.fillStyle = '#1F2433'; rrect(ctx, 1712, 630, 120, 58, 12); ctx.fill();               // bedside clock
  ctx.fillStyle = '#FF8A65'; ctx.font = font(30, 700, DISPLAY); ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  ctx.fillText(clock, 1772, 661); ctx.textAlign = 'left'; ctx.textBaseline = 'alphabetic';
  // phone on a little stand, screen to camera
  const lit = clamp(springU(u, phoneLit, SPRING.snappy));
  ctx.save(); ctx.translate(1806, 560); ctx.rotate(0.12);
  if (lit > 0) { ctx.shadowColor = `rgba(0,113,227,${0.55 * lit})`; ctx.shadowBlur = 50; }
  ctx.fillStyle = '#111318'; rrect(ctx, -36, -66, 72, 132, 14); ctx.fill(); ctx.shadowColor = 'transparent';
  ctx.fillStyle = mix('#1A1D26', '#F5F7FB', lit); rrect(ctx, -31, -60, 62, 120, 10); ctx.fill();
  if (lit > 0) {
    ctx.globalAlpha = lit;
    ctx.fillStyle = '#FFFFFF'; rrect(ctx, -27, -34, 54, 30, 7); ctx.fill();
    ctx.fillStyle = C.free[0]; ctx.beginPath(); ctx.arc(-15, -19, 8, 0, TAU); ctx.fill();
    check(ctx, -15, -19, 0.7, C.free[1], 2.2);
    ctx.fillStyle = '#C9CED8'; ctx.fillRect(-3, -25, 22, 4); ctx.fillRect(-3, -16, 15, 4);
    ctx.globalAlpha = 1;
  }
  ctx.restore();
  ctx.fillStyle = '#9C8866'; ctx.fillRect(1780, 626, 46, 6);
  // ---- light through the window: cold moonlight at night, a warm sunbeam in the morning.
  // Two panes (the mullion leaves a dark bar in the beam), projected down-left onto the bed and floor.
  {
    const wx = 1150, wy = 120, ww = 420, wh = 340, dx = -470, fy = 1010;
    const beam = (col, a) => {
      if (a <= 0.003) return;
      ctx.save(); ctx.globalCompositeOperation = 'screen';
      for (const [x0, x1] of [[wx + 14, wx + ww / 2 - 6], [wx + ww / 2 + 6, wx + ww - 14]]) {
        const g = ctx.createLinearGradient(0, wy + wh, 0, fy);
        g.addColorStop(0, `rgba(${col},${a})`); g.addColorStop(1, `rgba(${col},0)`);
        ctx.fillStyle = g; ctx.beginPath();
        ctx.moveTo(x0, wy + wh - 14); ctx.lineTo(x1, wy + wh - 14);
        ctx.lineTo(x1 + dx * 1.25, fy); ctx.lineTo(x0 + dx * 1.25 - 40, fy); ctx.closePath(); ctx.fill();
      }
      ctx.restore();
    };
    if (day < 1) {   // night: the room sinks into a cool dusk except where the moon falls
      ctx.save(); ctx.globalCompositeOperation = 'multiply';
      const n = ctx.createRadialGradient(1000, 700, 200, 1000, 600, 1300);
      n.addColorStop(0, mix('#FFFFFF', '#C9D2EE', 1 - day)); n.addColorStop(1, mix('#FFFFFF', '#8E9AC4', 1 - day));
      ctx.fillStyle = n; ctx.fillRect(-400, -200, 2720, 1480); ctx.restore();
    }
    beam('170,190,255', 0.36 * (1 - day));
    beam('255,200,130', 0.34 * day);
    if (day > 0) {   // the morning floods the room from the window
      ctx.save(); ctx.globalCompositeOperation = 'screen';
      const g = ctx.createRadialGradient(wx + ww / 2, wy + wh / 2, 40, wx + ww / 2, wy + wh / 2, 1300);
      g.addColorStop(0, `rgba(255,214,160,${0.4 * day})`); g.addColorStop(1, 'rgba(255,214,160,0)');
      ctx.fillStyle = g; ctx.fillRect(-400, -200, 2720, 1480); ctx.restore();
    }
  }
  // ---- Zz bubbles: one per breath, born at the exhale, drifting up and out
  if (awake < 0.5) {
    const k0 = Math.floor((u - BREATH0 - 2) / BREATH);
    for (let k = k0 - 2; k <= k0; k++) {
      const born = BREATH0 + 2 + k * BREATH;
      if (born < BREATH0 || born > zUntil) continue;
      const p = (u - born) / 6;   // 6-beat life
      if (p < 0 || p > 1) continue;
      const a = E.outCubic(clamp(p * 5)) * (1 - E.inCubic(clamp((p - 0.6) / 0.4)));
      const s = 0.55 + 0.6 * E.outCubic(p) * (0.9 + 0.2 * springU(u, born, SPRING.bouncy));
      const str = ['z', 'Zz', 'Zzz'][((k % 3) + 3) % 3];
      zBubble(ctx, 900 + p * 120 + Math.sin(p * 5 + k) * 18, 540 - p * 330, s, a, str);
    }
  }
}
