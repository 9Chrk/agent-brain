#!/bin/sh
# Jobs de CI d'agent-brain : mêmes commandes que les workflows GitHub, lancées par
# scripts/ci-local.sh sur l'hôte ou dans le conteneur Linux (sh ci/steps.sh job…).
set -u

# job_syntax : syntaxe POSIX de tous les scripts shell.
job_syntax() {
  for f in brain lib/brain/*.sh install.sh hooks/*.sh hooks/lib/*.sh tests/*.sh scripts/*.sh; do sh -n "$f"; done
}

# job_json : fichiers JSON valides.
job_json() {
  for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done
}

# job_legacy : aucun chemin obsolète dans la configuration.
job_legacy() {
  if grep -rnE 'agent-config/|legacy/|lifecycle\.sh|python3 -m kb|install-vk-hooks' charter hooks templates rules brain lib install.sh; then
    echo "chemin obsolète trouvé" >&2
    return 1
  fi
}

# job_hooks : shellcheck et fixtures des hooks (moteurs jq / node / sed).
job_hooks() { sh hooks/tests/run.sh; }

# job_smoke : installation de bout en bout dans un HOME jetable.
job_smoke() { sh tests/smoke.sh; }

# job_skills : audit des skills hors réseau.
job_skills() { sh scripts/skills-audit.sh; }

# shellcheck source=ci/steps-lib.sh
. ci/steps-lib.sh
