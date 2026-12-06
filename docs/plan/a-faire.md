# À faire — agent-brain

## En cours

### T-001 · Découper brain en modules
- statut : en revue
- propriétaire : Jawad @ refactor/brain-modules
- dépend de : —
- phase : 6
- critère de fin : brain et lib/brain/*.sh sous 300 lignes, aucune fonction de plus de 50 lignes, `sh tests/smoke.sh` vert
- notes : —

### T-002 · Corriger les faux positifs des gardes
- statut : en revue
- propriétaire : Jawad @ fix/guards-false-positives, 9Chrk/workflow-agents-ia-review-a2600e
- dépend de : —
- phase : 6
- critère de fin : PR #42 et #48 mergées, `sh hooks/tests/run.sh` vert
- notes : sy guard (.key) corrigé à part dans le dépôt Synapse (PR #2)

### T-003 · Rendre shellcheck obligatoire en local
- statut : en revue
- propriétaire : Jawad @ test/shellcheck-required
- dépend de : —
- phase : 6
- critère de fin : PR #46 mergée ; shellcheck installé sur chaque machine
- notes : brain et lib/brain ne sont pas encore passés par shellcheck (C-001)

## À faire

### T-004 · Passer brain et lib/brain au crible de shellcheck
- statut : à faire
- propriétaire : —
- dépend de : T-001, T-003
- phase : 6
- critère de fin : brain et lib/brain/*.sh ajoutés à la liste de lint_scripts, CI verte
- notes : C-001
