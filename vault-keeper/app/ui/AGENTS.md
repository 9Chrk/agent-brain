# app/ui

**Rôle** : interface React + TypeScript (Vite). Un dossier = un écran (`src/features/`), IPC typé (`src/ipc/api.ts`, types **générés** dans `src/ipc/generated` — ne pas éditer), backend simulé (`src/ipc/mock.ts`) pour développer sans Tauri, fond ASCII (`src/ascii/`, Web Worker + OffscreenCanvas), jetons de design (`src/design/tokens.css`). Accueil : cortex 3D en three.js (`features/dashboard/cortex/` — `anatomy.ts` et `graph.ts` purs et testés, `engine.ts` = scène WebGL, chargé en différé ; données d'exemple dans `ipc/mock-cortex.ts`, données réelles dérivées de `status.vaults` + jobs). Déposer : `features/drop/`.

**Règles** : aucun HTML brut (`dangerouslySetInnerHTML`, `innerHTML`, `eval` interdits — vérifié par `scripts/check-boundaries.sh`) ; tout texte venant d'un document est affiché en texte (`<pre>`) ; aucune ressource distante (polices système) ; clés API en champ `password` écriture seule.

**Tests** : `npm test` (vitest : moteur ASCII, diff, branchements du QCM), `npm run typecheck`.

**Pannes de dev** : `npm run dev` puis `http://127.0.0.1:1420/?pannes=320` : backend simulé avec 320 échecs variés (fixture `src/ipc/fixtures/failures.ts`).
