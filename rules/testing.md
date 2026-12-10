# Tests et définition de « terminé »

## 1. TDD sur le moteur

- Le moteur (règles et logique métier, `model/`) se construit en **TDD** : test rouge → code minimal → vert → refactor (skill `test-driven-development`).
- **Couverture du moteur ≥ 90 %**, mesurée (`cargo llvm-cov`, `vitest --coverage`, `pytest --cov`…).
- Un bug corrigé = un test qui le reproduit, écrit **avant** le correctif.
- Tests déterministes : pas d'horloge réelle, pas de réseau, pas d'ordre implicite.

✅ `#[test] fn night_hours_cross_midnight()` écrit avant `compute_night_hours`.
❌ Écrire le moteur entier puis « ajouter des tests » à la fin pour la couverture.

## 2. Vérifier en local d'abord

- Chaque projet expose des commandes **locales** (`test`, `lint`, `typecheck`, `build`, regroupées dans une commande `check` : `just check`, `make check`, `pnpm check`…), notées dans son `AGENTS.md` (gabarits `templates/check/`).
- **C'est là que je vérifie**, à chaque sous-partie, avant chaque commit significatif.
- GitHub Actions existe et n'est pas vide (`templates/ci/`), mais ce **n'est pas mon outil de vérification** : lent, coûteux, soumis à un quota, et je n'attends pas la CI pour savoir si mon code marche.
- **Avant de merger une PR**, je lance la **CI locale** (`sh scripts/ci-local.sh --report`, gabarits `templates/ci-local/`) : la même batterie sur le poste et dans un conteneur Linux, publiée comme statut `local-ci/*` sur le commit. Elle remplace les workflows GitHub, gardés en déclenchement manuel.
- Je lance d'abord le test ciblé, puis la suite complète ; je tronque les sorties longues.

✅ `just check` vert avant `git push`.
❌ Pousser puis attendre que la CI dise si ça compile.

## 3. Validation de l'interface

- Fonctionnalités : validées sans UI en phase 3 (CLI, scripts).
- Écrans : rendus et inspectés en headless (`agent-browser`, `playwright-cli` en secours), captures dans `docs/screenshots/` (`art-direction.md`).

## 4. Définition de « terminé »

Une tâche n'est terminée que si **tout** est vrai (le hook `done-gate` le vérifie) :

1. `check` local vert (tests, lint, typecheck, build) ;
2. tests ajoutés ou mis à jour pour ce qui a changé ; couverture moteur ≥ 90 % ;
3. checklist d'impact passée (`impact.md`) ;
4. docstrings et commentaires présents (`code-quality.md`) ;
5. `docs/plan/` à jour ; ADR écrit ou mis à jour si une décision a changé ;
6. si le front a changé : captures `docs/screenshots/` régénérées ;
7. si le comportement visible a changé : README et CHANGELOG à jour ;
8. commits poussés sur la branche, PR ouverte ou mise à jour.

« Ça compile » ou « le test passe » ne suffit pas. Si je ne peux pas vérifier un point, je le dis explicitement au lieu de déclarer la tâche finie.
