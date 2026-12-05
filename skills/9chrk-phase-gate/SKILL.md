---
name: 9chrk-phase-gate
description: À utiliser quand une étape importante d'un projet semble terminée (moteur codé, back-end fini, DA prête, écrans finis, prêt à livrer), avant de commencer le travail d'une phase suivante (ex. écrire du front alors que le moteur n'est pas validé), quand on demande « on peut passer à la suite ? », « où en est le projet ? », ou quand docs/plan/phases.md existe et qu'on ne sait pas si ses critères de sortie sont atteints.
---

# 9chrk-phase-gate

Un projet avance par phases verrouillées. On ne commence pas une phase tant que la précédente n'est pas
**verte** ; quand elle l'est, **tu passes seul** à la suivante et tu continues dans la direction donnée
(décision F9) — sans demander la permission, sans t'arrêter.

```sh
GATE="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-phase-gate/scripts/gate.py"
python3 "$GATE" check      # évalue la phase courante (code 0 = vert)
python3 "$GATE" advance    # évalue et, si vert, écrit la phase suivante + journal
```

## Phases et critères (vérifiés par le script)

| # | Phase | Critères de sortie |
|---|---|---|
| 0 | Cadrage | `docs/spec.md` en `status: validée` (validée par l'utilisateur, jamais par toi) |
| 1 | Moteur | vérification locale verte · couverture du moteur **≥ 90 %** |
| 2 | Back-end | vérification verte · contrat d'API présent (`openapi.*`, `docs/api/`, `*.proto`…) ou `api: aucune` |
| 3 | Validation headless | vérification verte · `scripts/demo*` exerce les cas d'usage sans UI et passe |
| 4 | Direction artistique | `docs/design/DA.md` en `status: validée` · `tokens.json` lisible · contrastes WCAG OK |
| 5 | Front-end | `docs/design/maquettes/README.md` en `status: validée` · captures dans `docs/screenshots/` · vérification verte |
| 6 | Finition | vérification verte · ⚠️ a11y et performance à confirmer (non bloquant, à signaler) |
| 7 | Livraison | README (sans `{{…}}`), LICENSE, CHANGELOG, CONTRIBUTING · vérification verte |

Projet sans front : après la phase 3, sauter 4 et 5 en le consignant (ADR courte) puis
`python3 "$GATE" advance` depuis la 6 une fois ses critères verts. Projet exempté : le script ne fait rien.

## Configuration (front matter de `docs/plan/phases.md`)

```yaml
---
phase: 1
check: sh scripts/check.sh
coverage_cmd: cargo llvm-cov --lcov --output-path coverage/lcov.info
coverage_report: coverage/lcov.info
engine: "*/src/core/*,*/src/modules/*/model*"
api: aucune          # seulement si le projet n'expose réellement aucune API
---
```
Commandes de couverture par stack : `references/couverture.md`.

## Procédure
1. `check` sur la phase courante. Rouge → corriger les ❌ un par un (ce sont des tâches : `9chrk-plan add`).
2. Vert → `advance`, commit (« Passe en phase 2 : moteur couvert à 93 % »), push, puis enchaîner sur la phase
   suivante : prendre ses tâches dans `docs/plan/`.
3. Les ⚠️ ne bloquent pas mais se mentionnent dans le bilan à l'utilisateur.
4. Les validations humaines (`status: validée` de la spec, de la DA, des maquettes) : tu prépares le
   document, tu demandes la validation, et c'est **l'utilisateur** qui la donne. Tu écris `status: validée`
   uniquement après son accord explicite dans la conversation.

## Interdits
- Baisser le seuil de 90 %, élargir `engine:` pour y noyer du code bien couvert, ou exclure des fichiers du
  moteur pour faire monter le chiffre.
- Écrire `api: aucune` pour sauter un contrat alors que front et back communiquent.
- Commencer du front (phase 5) sans DA ni maquettes validées.
- Modifier `phase:` à la main pour avancer.

## Exemples
✅ Moteur codé, `check` → 84 % ❌ → tests ajoutés sur les règles d'annulation → 92 % ✅ → `advance` → phase 2.
❌ « Les tests passent, je considère la phase 1 terminée » sans mesurer la couverture.
❌ Demander « Je peux passer à la phase suivante ? » alors que tout est vert : avancer et le dire.
