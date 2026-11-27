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

## Masque de lisibilité et performance (lot B2)

- `app/ui/src/ascii/mask.ts` : `AsciiBackground.tsx` envoie au Worker les rectangles du contenu (`MASKED` : barre latérale, panneaux, cartes, en-têtes, tableaux… ou `data-ascii-mask`). Facteur 0 dessous (case sautée), rampe de 36 px autour. Recalculé seulement quand la mise en page change.
- Worker : `params()` une fois par image (`cellP`), `fxAt` sans allocation et avec rejet précoce (boîte / distance² avant `sqrt` / `exp`), atlas de glyphes (`drawImage` au lieu de `fillText`), 15 fps champ seul / 30 fps avec effets / rien en pause sans effet, DPR plafonné à 1,5, intensité 0,8, effets ×0,7.
- Mesure : `await window.__vkAsciiStats()` (DevTools) → médiane / p95 du coût par image depuis la dernière lecture.

| Chrome headless 1440×900, DPR 1 | avant | après |
|---|---|---|
| Repos (médiane / p95) | 6,6 / 9,5 ms à 30 fps | 1,35 / 2,4 ms à 15 fps |
| Souris + ondes + balayage | 13,3 / 16,7 ms (~22 fps réels) | 2,5 / 3,2 ms |
| Calcul seul, node (activité) | 9,4 ms | 2,7 ms |
