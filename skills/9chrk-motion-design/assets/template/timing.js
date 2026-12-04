// Single source of timing. Units are beats (120 bpm: 1 beat = 0.5 s).
// TARGET: where the picture wants each VO line to start. audio/vo_place.py lands each phrase of the real
// take on its target (pushed later if the read is long) and writes timing_vo.js; VO below is the result:
// `at` = placed phrase onset, `w` = measured per-word onsets (kinetic type appears as each word is said).
import { PLACED } from './timing_vo.js';
export const TARGET = {
  clock: { at: 0.5, text: '7 h 59.' },
  tous: { at: 5.5, text: 'Ils sont tous là.' },
  yeux: { at: 9, text: 'Les yeux sur l’écran.' },
  doigt: { at: 13, text: 'Le doigt sur la souris.' },
  huit: { at: 17, text: '8 heures.' },
  clique: { at: 19.5, text: 'Ça clique.' },
  bloc: { at: 21.5, text: 'Bloc par bloc.' },
  rame: { at: 24.5, text: 'Ça rame.' },
  salle: { at: 27, text: 'Et la salle que tu voulais ?' },
  partie: { at: 31.5, text: 'Partie.' },
  pendant: { at: 35, text: 'Pendant ce temps…' },
  dors: { at: 39, text: 'toi, tu dors.' },
  veille: { at: 44, text: 'La veille, tu dis à LIC Booking ce que tu veux.' },
  usalle: { at: 51.5, text: 'Une salle.' },
  uheure: { at: 54, text: 'Une heure.' },
  tout: { at: 56, text: 'C’est tout.' },
  ouverture: { at: 58, text: 'À l’ouverture, il réserve pour toi.' },
  secondes: { at: 63.5, text: 'En quelques secondes.' },
  avant: { at: 67.5, text: 'Avant tout le monde.' },
  reveil: { at: 71, text: 'Tu te réveilles.' },
  confirme: { at: 74, text: 'C’est confirmé.' },
  brand: { at: 78, text: 'LIC Booking.' },
  tagline: { at: 80.5, text: 'Réserve pendant que tu dors.' },
};
export const VO = Object.fromEntries(Object.entries(TARGET).map(([k, v]) => [k, { ...v, ...(PLACED[k] || {}) }]));
// Beats per word, only used where a line has no measured `w` yet.
export const WB = 0.72;

// Scene boundaries (beats), laid on the Fish take (audio/vo_fish.wav): 08:00 lands on « 8 heures ».
export const S = {
  clock: [0, 17], huit: [17, 19], ruee: [19, 27], perte: [27, 34.5],
  dors: [34.5, 43.5], veille: [43.5, 57], ouverture: [57, 70.5], reveil: [70.5, 77], end: [77, 90],
};
