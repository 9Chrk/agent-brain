---
phase: 0
---
# Phases

Phase courante : 0 — Cadrage

| # | Phase | Critère de sortie |
|---|---|---|
| 0 | Cadrage | `docs/spec.md` avec `status: validée` |
| 1 | Moteur | tests verts, couverture du moteur ≥ 90 % |
| 2 | Back-end | tests verts, contrat d'API présent |
| 3 | Validation headless | démo bout en bout sans UI (`scripts/demo*`) |
| 4 | Direction artistique | `docs/design/DA.md` avec `status: validée` + `tokens.json` |
| 5 | Front-end | maquettes validées, captures dans `docs/screenshots/` |
| 6 | Finition | vérification complète verte |
| 7 | Livraison | README, LICENSE, CHANGELOG, CONTRIBUTING à jour |
