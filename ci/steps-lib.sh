# shellcheck shell=sh
# --- socle commun des jobs (lancé par scripts/ci-local.sh) ---
FAILED_JOBS=""

# run_job NOM : exécute la fonction job_NOM et note son résultat.
run_job() {
  printf '\n▶ %s\n' "$1"
  # Sous-shell hors de tout « if » : sinon set -e est ignoré et une étape en échec
  # au milieu du job passerait inaperçue.
  ( set -e; "job_$1" )
  _rj_rc=$?
  if [ "$_rj_rc" = 0 ]; then
    printf '✓ %s\n' "$1"
  else
    printf '✗ %s\n' "$1"
    FAILED_JOBS="$FAILED_JOBS $1"
  fi
}

for _job in "$@"; do run_job "$_job"; done
if [ -n "$FAILED_JOBS" ]; then
  printf '\nJobs en échec :%s\n' "$FAILED_JOBS"
  exit 1
fi
printf '\nTous les jobs sont verts.\n'
