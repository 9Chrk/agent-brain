# Audit UI 2026-11 — état d'avancement

Session « ui-audit-sections » (base : `9chrk/sweet-bohr-x45lc4` / PR #19).

| Étape | État | Où |
|---|---|---|
| 1. Inventaire des écrans et déclencheurs | fait | `data/inventaire.md` |
| 2. Backend de démo `VITE_VK_MOCK=1` (scénarios normal/empty/long/many/errors/avalanche) | fait | `app/ui/src/ipc/demo/` |
| 3. Parcours Playwright headless (5 parties, 14 écrans × scénarios, clics, clavier, onboarding, mesures) | fait (221 captures WebP) | `app/ui/audit/run-audit.mjs`, `screens/`, `data/parcours*.{json,md}` |
| 3b. Scénario `avalanche` (fil Activité saturé d'échecs récents) | fait | `screens/home__avalanche__*.webp`, `data/parcours-resume.md` |
| 4. Analyse UX par section | fait | `sections/01-*.md` à `sections/06-*.md` |
| 5. README (sommaire + top 10 + feuille de route) | fait | `README.md` |
| 6. PR vers `9chrk/sweet-bohr-x45lc4` | fait | PR ouverte sur `9Chrk/ui-audit-sections-d54d98` |

Notes :
- L'UI auditée (« Ton cortex », Activité, Déposer, Machine) vit sur la PR #19, pas sur `main`.
- Captures converties en WebP (q 82) : 50 Mo → 11 Mo.
- Relancer seulement certaines parties : `PARTS=4 SCREENS=home,queue node run-audit.mjs` (voir `app/ui/audit/README.md`).
