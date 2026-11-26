# Modifier l'animation ASCII

Trois couches, toutes en fonctions **pures** testées, rendues dans un Worker (`OffscreenCanvas`) :

- `app/ui/src/ascii/engine.ts` : le **champ de base** — `params(state)` (vitesse, densité, convergence, flux, glitch par mode) et `cell()` (valeur 0..1 d'une case). Rampe braille fine `RAMP`.
- `app/ui/src/ascii/fx.ts` : les **effets réactifs**, en pixels — `fxAt()` additionne sillage sous la souris (V qui s'élargit), ondes (`click`, `drop` qui se referme, `bloom` en losange quand un job est appliqué, `error`), aura du bouton survolé, balayage de navigation, comètes de données pendant que le LLM écrit, scintillements « alien » rares (`ALIEN`).
- `app/ui/src/ascii/worker.ts` : combine les deux, 3 niveaux de couleur (`--glyph`, `--glyph-hot`, `--accent-2`), 30 fps max, 12 sur batterie, 0 fenêtre masquée ; en pause le champ se fige mais les effets de souris restent vivants ; « réduire les animations » = image fixe sans effets.

Déclencher un effet depuis n'importe quel écran : `fxRipple("bloom" | "drop" | "click" | "error", x?, y?)` ou `fxSweep()` (`app/ui/src/ascii/bus.ts`). `AsciiBackground.tsx` relaie pointeur, clics et survols (sélecteur `REACTIVE`, ou attribut `data-glyph` sur un élément) — au plus un message par image.

Le diamant du logo en ASCII (splash, QCM) : `app/ui/src/brand/diamond.ts` (`diamondFrame`), même géométrie que `Logo.tsx`.

Ajouter un mode : `Mode`, `params()`, dérivation dans `store.tsx`, test dans `engine.test.ts`. Ajouter un effet : un cas dans `fxAt` + son test dans `fx.test.ts` + un message dans `worker.ts`.
**Budget** : `fxAt` est appelée pour chaque case (~9 000 par image) ; sortir tôt (tests de distance) avant tout `exp`.
**Vérifier** : `npm --prefix app/ui test` puis `just ui`.
