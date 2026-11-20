# Modifier l'animation ASCII

- `app/ui/src/ascii/engine.ts` : fonctions **pures** — `params(state)` (vitesse, densité, convergence, flux, glitch par mode) et `cell()` (valeur 0..1 d'une case). La rampe de glyphes est `RAMP`.
- `app/ui/src/ascii/worker.ts` : rendu dans un `OffscreenCanvas` (30 fps max, 12 sur batterie, 0 en pause ou « réduire les animations »).
- `app/ui/src/store.tsx` : calcule l'état de scène depuis l'état réel (`idle`, `hover`, `ingest`, `llm`, `pause`, `error`, jobs actifs, tokens/s, onde à chaque nouveau job).

Ajouter un mode : l'ajouter à `Mode`, à `params()`, à la dérivation dans `store.tsx`, et un test dans `engine.test.ts`.
**Vérifier** : `npm --prefix app/ui test` puis `just ui`.
