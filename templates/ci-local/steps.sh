#!/bin/sh
# Jobs de CI du projet, lancés par scripts/ci-local.sh (sh ci/steps.sh job…) sur l'hôte
# ou dans le conteneur Linux. Une fonction job_<nom> par job ; CI_CACHE pointe vers un
# dossier de cache persistant (cibles de build, caches de paquets).
# Placeholder : {{CMD_CHECK}} (just check | make check | pnpm check | sh scripts/check.sh).
set -u

# job_check : vérification complète du projet (tests, lint, typecheck, build).
job_check() { {{CMD_CHECK}}; }

# shellcheck source=ci/steps-lib.sh
. ci/steps-lib.sh
