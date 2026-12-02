# app/ui

**Rôle** : interface React + TypeScript (Vite) de **Synapse** (moteur Vault Keeper / CLI `vk`). Un dossier = un écran (`src/features/`), IPC typé (`src/ipc/api.ts`, types **générés** dans `src/ipc/generated` — ne pas éditer), backend simulé (`src/ipc/mock.ts`) pour développer sans Tauri, fond ASCII (`src/ascii/`, Web Worker + OffscreenCanvas), jetons de design (`src/design/tokens.css`), emblème vectoriel Synapse (`src/brand/Logo.tsx`). Accueil : cortex 3D en three.js (`features/dashboard/cortex/` — `anatomy.ts` et `graph.ts` purs et testés, `engine.ts` = scène WebGL, chargé en différé et gardé monté en pause hors Accueil pour zéro saut de caméra). Recherche : gravure pré-chauffée et gardée montée (`features/search/`). Fluidité : titres de sections en `Decode`, chargement non bloquant (`LoadingBlock` + cache `profile`/`presets` dans `store.tsx`), Aiguillage paginé par lots de 25 (`features/routing/Destinations.tsx`), retour contextuel vers « Comment ça marche » (`.howto-return`), projecteur de visite guidée à morphing continu (`features/tour/`). Déposer : `features/drop/`.

**Règles** : aucun HTML brut (`dangerouslySetInnerHTML`, `innerHTML`, `eval` interdits — vérifié par `scripts/check-boundaries.sh`) ; tout texte venant d'un document est affiché en texte (`<pre>`) ; aucune ressource distante (polices système) ; clés API en champ `password` écriture seule.

**Tests** : `npm test` (vitest : 63 fichiers de tests, dont fluidité navigation, moteur ASCII, Cortex, Tour, Destinations, QCM), `npm run typecheck`.

**Pannes de dev** : `npm run dev` puis `http://127.0.0.1:1420/?pannes=320` : backend simulé avec 320 échecs variés (fixture `src/ipc/fixtures/failures.ts`).
