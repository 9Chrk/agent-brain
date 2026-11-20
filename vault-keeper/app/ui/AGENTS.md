# app/ui

**Rôle** : interface React + TypeScript (Vite). Un dossier = un écran (`src/features/`), IPC typé (`src/ipc/api.ts`, types **générés** dans `src/ipc/generated` — ne pas éditer), backend simulé (`src/ipc/mock.ts`) pour développer sans Tauri, fond ASCII (`src/ascii/`, Web Worker + OffscreenCanvas), jetons de design (`src/design/tokens.css`).

**Règles** : aucun HTML brut (`dangerouslySetInnerHTML`, `innerHTML`, `eval` interdits — vérifié par `scripts/check-boundaries.sh`) ; tout texte venant d'un document est affiché en texte (`<pre>`) ; aucune ressource distante (polices système) ; clés API en champ `password` écriture seule.

**Tests** : `npm test` (vitest : moteur ASCII, diff, branchements du QCM), `npm run typecheck`.
