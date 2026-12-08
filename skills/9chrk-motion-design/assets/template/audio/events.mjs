// Picture events for the score, read from the film's own modules (one source of truth):
//   node demo-launch/audio/events.mjs   -> demo-launch/audio/events.json (all times in beats)
globalThis.location = { search: '' };
const { VO, S } = await import('../timing.js');
const A1 = await import('../scenes/act1.js');
const A2 = await import('../scenes/act2.js');
const BR = await import('../scenes/bedroom.js');
import fs from 'node:fs';

const snores = [];
// the sleeper is on screen in "dors" and (as a card) during the opening; the score picks the gains
for (let k = 0; BR.snoreAt(k) < S.reveil[0]; k++) {
  const b = BR.snoreAt(k);
  if ((b >= S.dors[0] && b < S.veille[0] - 0.5) || (b >= S.ouverture[0] && b < S.reveil[0] - 0.5)) snores.push(b);
}
const ev = {
  S, VO: Object.fromEntries(Object.entries(VO).map(([k, v]) => [k, { at: v.at, end: v.end ?? null, w: v.w ?? null, text: v.text }])),
  ticks: [8, 7, 6, 5, 4, 3, 2, 1].map(A1.tickAt), T08: A1.T08, freeze: A1.T08 - 0.9,
  postTicks: [1, 2, 3, 4, 5].map((k) => A1.T08 + 2 * k),            // 08:00:01.. the small clock keeps counting
  flips: A1.rushFlips().map(([b]) => b), loss: A1.LOSS,
  snores, mine: [0, 1, 2, 3, 4].map(A2.mineAt), logo: A2.LOGO_AT, card: A2.CARD_AT,
};
fs.writeFileSync(new URL('./events.json', import.meta.url), JSON.stringify(ev, null, 1));
console.log(`events: ${ev.ticks.length} ticks, ${ev.flips.length} flips, loss ${ev.loss}, ${snores.length} snores [${snores.join(', ')}], mine [${ev.mine.join(', ')}]`);
