#!/bin/sh
# shellcheck disable=SC2317,SC2329,SC2086 # run_<cible> appelée indirectement ; listes de jobs découpées exprès.
# CI locale : rejoue la CI du dépôt sans GitHub Actions, sur l'hôte et dans un conteneur
# Linux (Docker, via Colima sur macOS). Teste un clone propre du commit HEAD (comme une CI),
# garde les journaux et peut publier le résultat comme statut de commit GitHub (--report).
# Recette propre au dépôt : ci/local.conf (nom, jobs par cible) et ci/steps.sh (les jobs).
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
TARGET=all REPORT=0 WORKTREE=0 REBUILD=0 KEEP=0

# usage : affiche l'aide de la commande.
usage() {
  cat <<'USAGE'
Usage : scripts/ci-local.sh [host|linux|all] [options]

  host       jobs natifs sur cette machine (macOS, Linux ou Windows/Git Bash)
  linux      jobs dans le conteneur Linux (ci/Dockerfile), via Docker ou Colima
  all        les deux en parallèle (défaut)

  --report   publie le résultat comme statut de commit GitHub (local-ci/<cible>)
  --worktree teste aussi les modifications suivies non commitées (sans --report)
  --rebuild  reconstruit l'image Docker
  --keep     garde le clone de travail après l'exécution (débogage)
USAGE
}

# die : affiche un message d'erreur et quitte.
die() { printf 'ci-local : %s\n' "$*" >&2; exit 2; }

for _a in "$@"; do
  case "$_a" in
    host | linux | all) TARGET=$_a ;;
    --report) REPORT=1 ;;
    --worktree) WORKTREE=1 ;;
    --rebuild) REBUILD=1 ;;
    --keep) KEEP=1 ;;
    -h | --help) usage; exit 0 ;;
    *) usage >&2; die "argument inconnu : $_a" ;;
  esac
done
[ "$REPORT" = 0 ] || [ "$WORKTREE" = 0 ] || die "--report publie l'état d'un commit : incompatible avec --worktree"
[ -f "$ROOT/ci/local.conf" ] || die "ci/local.conf introuvable"
# shellcheck source=/dev/null
. "$ROOT/ci/local.conf"
: "${CI_NAME:?CI_NAME manquant dans ci/local.conf}" "${CI_HOST_JOBS:=}" "${CI_LINUX_JOBS:=}"

CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/ci-local/$CI_NAME"
LOGS="$CACHE/logs"
mkdir -p "$LOGS"
SHA=$(git -C "$ROOT" rev-parse HEAD)
SHORT=$(printf '%s' "$SHA" | cut -c1-7)
TESTED=$SHA

# prepare_source DEST : clone local propre du commit testé (et des modifications suivies si --worktree).
prepare_source() {
  rm -rf "$1"
  git clone -q --no-hardlinks "$ROOT" "$1"
  # Même origin qu'un checkout de CI : certains comportements dépendent de l'URL du dépôt.
  _ps_url=$(git -C "$ROOT" remote get-url origin 2>/dev/null || true)
  [ -z "$_ps_url" ] || git -C "$1" remote set-url origin "$_ps_url"
  if [ "$WORKTREE" = 1 ]; then
    _ps_w=$(git -C "$ROOT" stash create || true)
    if [ -n "$_ps_w" ]; then
      git -C "$ROOT" push -q "$1" "$_ps_w:refs/ci-local/worktree"
      TESTED=$_ps_w
    fi
  fi
  git -C "$1" checkout -q --detach "$TESTED"
}

# report STATE CIBLE DESCRIPTION : publie un statut de commit GitHub si --report.
report() {
  [ "$REPORT" = 1 ] || return 0
  command -v gh >/dev/null 2>&1 || { printf 'ci-local : gh absent, statut non publié\n' >&2; return 0; }
  _rp_slug=$(cd "$ROOT" && gh repo view --json nameWithOwner -q .nameWithOwner 2>/dev/null) || return 0
  gh api -X POST "repos/$_rp_slug/statuses/$SHA" -f state="$1" -f context="local-ci/$2" \
    -f description="$3" >/dev/null 2>&1 || printf 'ci-local : échec de publication du statut %s\n' "$2" >&2
}

# docker_ready : vérifie que le moteur Docker répond, démarre Colima si besoin.
docker_ready() {
  command -v docker >/dev/null 2>&1 || return 1
  docker info >/dev/null 2>&1 && return 0
  command -v colima >/dev/null 2>&1 || return 1
  printf 'ci-local : démarrage de Colima…\n'
  colima start >/dev/null 2>&1 && docker info >/dev/null 2>&1
}

# image_tag : nom de l'image, suffixé par l'empreinte du Dockerfile (reconstruite s'il change).
image_tag() {
  _it_sum=$( (shasum -a 256 "$ROOT/ci/Dockerfile" 2>/dev/null || sha256sum "$ROOT/ci/Dockerfile") | cut -c1-12)
  printf 'ci-local-%s:%s' "$CI_NAME" "$_it_sum"
}

# run_host LOG : exécute les jobs hôte dans un clone propre.
run_host() {
  _rh_src="$CACHE/src-host"
  prepare_source "$_rh_src"
  mkdir -p "$CACHE/host"
  (cd "$_rh_src" && CI_LOCAL=host CI_CACHE="$CACHE/host" sh ci/steps.sh $CI_HOST_JOBS) >"$1" 2>&1
  _rh_rc=$?
  [ "$KEEP" = 1 ] || rm -rf "$_rh_src"
  return "$_rh_rc"
}

# run_linux LOG : exécute les jobs Linux dans le conteneur, caches dans un volume nommé.
run_linux() {
  docker_ready || { printf 'Docker indisponible (installe Colima : brew install colima docker)\n' >"$1"; return 1; }
  _rl_img=$(image_tag)
  if [ "$REBUILD" = 1 ] || ! docker image inspect "$_rl_img" >/dev/null 2>&1; then
    printf "▶ construction de l'image %s\n" "$_rl_img" >"$1"
    docker build -q -t "$_rl_img" -f "$ROOT/ci/Dockerfile" "$ROOT/ci" >>"$1" 2>&1 || return 1
  fi
  _rl_src="$CACHE/src-linux"
  prepare_source "$_rl_src"
  docker run --rm -v "$_rl_src:/src" -v "ci-local-$CI_NAME-cache:/cache" -w /src \
    -e CI_LOCAL=linux -e CI_CACHE=/cache "$_rl_img" sh ci/steps.sh $CI_LINUX_JOBS >>"$1" 2>&1
  _rl_rc=$?
  [ "$KEEP" = 1 ] || rm -rf "$_rl_src"
  return "$_rl_rc"
}

# launch CIBLE : lance une cible en arrière-plan, écrit son code de sortie dans un fichier.
launch() {
  _la_log="$LOGS/$SHORT-$1.log"
  report pending "$1" "en cours sur $(hostname -s 2>/dev/null || echo local)"
  (
    _la_t0=$(date +%s)
    if "run_$1" "$_la_log"; then _la_rc=0; else _la_rc=$?; fi
    printf '%s %s\n' "$_la_rc" "$(($(date +%s) - _la_t0))" >"$LOGS/$SHORT-$1.rc"
  ) &
}

case "$TARGET" in
  all) TARGETS="host linux" ;;
  *) TARGETS=$TARGET ;;
esac
printf 'CI locale %s @ %s : %s\n' "$CI_NAME" "$SHORT" "$TARGETS"
for _t in $TARGETS; do launch "$_t"; done
wait

FAILED=0
for _t in $TARGETS; do
  read -r _rc _dur <"$LOGS/$SHORT-$_t.rc"
  _log="$LOGS/$SHORT-$_t.log"
  if [ "$_rc" = 0 ]; then
    printf '✓ %s (%ss) — %s\n' "$_t" "$_dur" "$_log"
    report success "$_t" "vert en ${_dur}s"
  else
    FAILED=1
    printf '✗ %s (%ss) — %s\n' "$_t" "$_dur" "$_log"
    tail -n 25 "$_log" | sed 's/^/    /'
    report failure "$_t" "rouge en ${_dur}s (journal local)"
  fi
done
exit "$FAILED"
