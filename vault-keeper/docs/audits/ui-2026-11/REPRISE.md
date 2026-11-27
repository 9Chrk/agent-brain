# Audit UI 2026-11 — doc de reprise

État d'avancement de l'audit (session « ui-audit-sections »). À relire avant de reprendre.

| Étape | État | Où |
|---|---|---|
| 1. Inventaire des écrans et déclencheurs | fait | `data/inventaire.md` |
| 2. Backend de démo `VITE_VK_MOCK=1` (scénarios normal/empty/long/many/errors) | fait, commité | `app/ui/src/ipc/demo/` |
| 3. Parcours Playwright headless (5 parties, 14 écrans × 4 scénarios, clics, clavier, onboarding, mesures) | fait (200 captures WebP) | `app/ui/audit/run-audit.mjs`, `screens/`, `data/parcours*.{json,md}` |
| 3b. Scénario `avalanche` (fil Activité saturé d'échecs récents) | en cours | — |
| 4. Analyse UX par section (opus) | à faire | `sections/*.md` |
| 5. README (sommaire + top 10), page Artifact privée | à faire | `README.md` |
| 6. PR | à faire | base : `9chrk/sweet-bohr-x45lc4` (PR #19), l'UI auditée n'étant pas sur `main` |

Notes :
- L'UI auditée (« Ton cortex », Activité, Déposer, Machine) vit sur la PR #19, pas sur `main`.
- Captures converties en WebP (q 82) : 50 Mo → 11 Mo.
- Relancer seulement certaines parties : `PARTS=4 SCREENS=home,queue node run-audit.mjs` (voir `app/ui/audit/README.md`).
- Constat déjà visible : en scénario `normal`, le fil Activité de l'Accueil ne montre que des jobs « en cours » ; les 70 échecs n'y apparaissent pas (`activityOrder(jobs.slice(0, 8))` dans `Dashboard.tsx:36` ne regarde que les 8 premiers jobs).
