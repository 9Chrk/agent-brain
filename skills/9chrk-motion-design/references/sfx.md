# Partition + SFX sur mesure, mix statique

Objectif de Jawad : aucun son générique, effets présents (pas étouffés). Claude ne peut pas écouter : tout est
vérifié par mesure, et Jawad valide à l'oreille.

## Une seule source de vérité
`audio/events.mjs` importe `timing.js` et les scènes, et exporte en beats tous les instants que le son doit
voir (tics d'horloge, heure H, chaque case qui bascule, la perte, `snoreAt(k)` du dormeur, `mineAt(i)` des
cases bleues, logo, phrases VO placées) → `audio/events.json`. `audio/score.py` (sur `dsp.py` de motion-reel)
ne lit que ce fichier : l'image et le son ne peuvent pas dériver.

## Palette qui a marché (LIC, ré mineur → ré majeur, 120 bpm)
- Tension : drone + battement de cœur qui se resserrent vers l'heure H ; tic d'horloge en bois accordé à
  chaque seconde ; essaim de clics de souris synthétisés (spatialisés, densité croissante).
- Silence net juste avant l'heure H, puis impact grave + crash ; pulsation sous la ruée.
- Inspiration (aspiration inversée) → choc sur le mot de la perte.
- Bascule : silence + ambiance de chambre ; **ronflements** synthétisés sur la respiration du personnage
  (±50 ms de `snoreAt`), à niveau fixe et audibles (-4 à -10 dB sous musique+voix dans leur fenêtre).
- Motif de marque en verre (A4 D5 F#5 A5 D6) : une note par case bleue (±4 ms de `mineAt`), résolution sur
  le logo.
- 4-8 accents par 30 s ; jamais un son par temps ; jamais un tic par caractère.

## Mix statique (`audio/mixdown.py`) — réglages validés (v3/v3.1)
- **Aucun ducking** (le v2 baissait musique -9 dB / SFX -7 dB sous la voix : effets étouffés, pompage → rejeté).
- Voix : passe-haut 90 Hz, compression 3:1, +2,5 dB à 3 kHz, gain fixe, ≈ +4 dB au-dessus de musique+SFX
  pendant la parole.
- Musique : creux fixe -3,5 dB à 2,5 kHz (place pour la voix).
- SFX : +8 dB par rapport à la musique ; acte d'ouverture musique+SFX +3 dB (`--act1`).
- Master : -14 LUFS intégrés, ≤ -1 dBTP. Toujours écrire `mix_nosfx.wav` (jumeau sans SFX).

## Placement fin
- Un impact sur une plosive masque le mot : clic/case 75 ms AVANT le mot, choc ~50 ms APRÈS (sur la voyelle).
- Une coupe peut être volontairement muette (ex. bascule vers le silence) : la noter comme exception dans
  `sync.py`.

## Mesures à rapporter
- `sync.py` : accents image ↔ attaques son (objectif ≤ 20 ms ; LIC : 17/20, médiane 4 ms).
- Niveaux par section et par stem ; LUFS/dBTP du master.
- Whisper sur le mix (`vo_check.py`).
- Dire explicitement : « vérifié par mesure, pas à l'oreille ».

## Sources de sons, par ordre de préférence
1. Synthèse sur mesure (`dsp.py`) : maîtrise totale de la sync.
2. Génération IA (ElevenLabs/Fish SFX, 3 variantes) si une synthèse sonne faux (ex. ronflement).
3. Bibliothèques libres de droits (vérifier la licence commerciale).
