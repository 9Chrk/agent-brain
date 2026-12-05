# Produire un rapport de couverture lisible par gate.py

`gate.py` ne mesure rien lui-même : il lit un rapport (lcov, Cobertura XML ou `coverage-summary.json`
d'Istanbul) et ne compte que les fichiers du **moteur** (motifs `engine:`). Les fichiers de test sont
toujours exclus. Déclarer la commande dans le front matter de `docs/plan/phases.md` pour que le rapport soit
régénéré à chaque évaluation.

| Stack | `coverage_cmd:` | `coverage_report:` | `engine:` (exemple) |
|---|---|---|---|
| Rust | `cargo llvm-cov --lcov --output-path coverage/lcov.info` (installer `cargo-llvm-cov`) | `coverage/lcov.info` | `*/src/core/*,*/src/modules/*/model*` |
| Rust (alternative) | `cargo tarpaulin --out Xml --output-dir coverage` | `coverage/cobertura.xml` | idem |
| TS (Vitest) | `npx vitest run --coverage --coverage.reporter=lcov` | `coverage/lcov.info` | `*/src/core/*,*/src/modules/*/model/*` |
| TS (Jest) | `npx jest --coverage --coverageReporters=json-summary` | `coverage/coverage-summary.json` | idem |
| Node pur | `node --test --experimental-test-coverage --test-reporter=lcov --test-reporter-destination=coverage/lcov.info 'src/**/*.test.mjs'` | `coverage/lcov.info` | idem |
| Python | `python -m pytest --cov=src --cov-report=xml:coverage.xml` (pytest-cov) | `coverage.xml` | `src/*/core/*,src/*/modules/*/model*` |

Le moteur (décision F2) = règles et logique métier pures : `core/` et les `model/` des modules. Pas les vues,
pas l'infra, pas la composition. Si un fichier métier vit ailleurs, élargir `engine:` plutôt que de le
déplacer en douce.

Vérifier un rapport à la main :
```sh
python3 "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-phase-gate/scripts/engine_coverage.py" coverage/lcov.info --engine '*/src/core/*'
```
