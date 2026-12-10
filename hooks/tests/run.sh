#!/bin/sh
# Lanceur des tests des hooks agent-brain : sh hooks/tests/run.sh [motif-de-cas]
# Chaque cas (tests/cases/*.sh) appelle `t` avec une fixture JSON (tests/fixtures/).
# Les tests tournent dans un HOME jetable, pour chaque moteur JSON disponible (jq, node, sed).
set -u
TESTS_DIR=$(cd "$(dirname "$0")" && pwd)
HOOKS_DIR=$(dirname "$TESTS_DIR")
FILTER="${1:-}"
PASS=0
FAIL=0
FAILED=""

# scrub_path : retire du PATH les dossiers qui contiennent un `sy` réel de la machine, pour
# que les tests ne trouvent que les faux binaires du bac à sable (isolation vis-à-vis du poste).
scrub_path() {
  _sp_out=""
  _sp_ifs=$IFS
  IFS=:
  for _sp_dir in $PATH; do
    [ -n "$_sp_dir" ] || continue
    if [ -e "$_sp_dir/sy" ] || [ -e "$_sp_dir/sy.exe" ]; then continue; fi
    _sp_out="${_sp_out:+$_sp_out:}$_sp_dir"
  done
  IFS=$_sp_ifs
  PATH=$_sp_out
  export PATH
}

# setup_sandbox : prépare un HOME isolé, l'état et des dépôts git de test.
setup_sandbox() {
  scrub_path
  SANDBOX=$(mktemp -d "${TMPDIR:-/tmp}/ab-hooks.XXXXXX")
  export HOME="$SANDBOX/home" AGENTS_HOME="$SANDBOX/home/.agents" AB_STATE_DIR="$SANDBOX/state"
  export SY_BIN="$SANDBOX/no-sy" XDG_STATE_HOME="$SANDBOX/xdg" XDG_CONFIG_HOME="$SANDBOX/home/.config" AGENT_BRAIN_NOTIFY_DRY=1
  unset SY_CHILD KB_CAPTURE_CHILD AGENT_BRAIN_NTFY_TOPIC 2>/dev/null || true
  mkdir -p "$AGENTS_HOME/hooks" "$HOME/.claude" "$HOME/.codex" "$AB_STATE_DIR"
  REPO="$SANDBOX/repo"
  mkdir -p "$REPO"
  git -C "$REPO" init -q -b main 2>/dev/null || { git -C "$REPO" init -q && git -C "$REPO" checkout -q -b main; }
  git -C "$REPO" config user.email t@example.com
  git -C "$REPO" config user.name Test
  git -C "$REPO" commit -q --allow-empty -m init
}

# fake_secrets : construit les faux secrets à l'exécution (jamais en clair dans le dépôt).
fake_secrets() {
  AWS="AKIA""ABCDEFGHIJKLMNOP"
  GHT="ghp_""aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789"
  PK="-----BEGIN ""RSA PRIVATE KEY-----"
}

# json_escape : échappe une chaîne pour l'insérer dans un littéral JSON (sans guillemets).
json_escape() {
  printf '%s' "$1" | awk 'BEGIN { ORS = "" } { gsub(/\\/, "\\\\"); gsub(/"/, "\\\""); gsub(/\t/, "\\t");
    if (NR > 1) print "\\n"; print }'
}

# render : remplace les marqueurs @…@ d'une fixture par les valeurs du bac à sable ;
# @FILE@ reçoit FILE (relatif au dépôt) ; @CMD@ et @TEXT@ reçoivent les variables CMD et TEXT échappées pour JSON.
render() {
  _cmd=$(json_escape "${CMD:-}" | sed -e 's/[#&\\]/\\&/g')
  _txt=$(json_escape "${TEXT:-}" | sed -e 's/[#&\\]/\\&/g')
  sed -e "s#@FILE@#${FILE:-src/main.rs}#g" -e "s#@CMD@#$_cmd#g" -e "s#@TEXT@#$_txt#g" -e "s#@REPO@#$REPO#g" -e "s#@HOME@#$HOME#g" -e "s#@AGENTS@#$AGENTS_HOME#g" \
    -e "s#@AWS@#$AWS#g" -e "s#@GHT@#$GHT#g" -e "s#@PK@#$PK#g" "$TESTS_DIR/fixtures/$1"
}

# t : exécute un hook avec une fixture et vérifie le code de sortie et la sortie.
#   t <description> <hook> <fixture> <code-attendu> [motif-attendu|-] [args…]
t() {
  _d="$1" _h="$2" _f="$3" _code="$4" _pat="${5:--}"
  shift 5
  if [ "${NEEDS_JSON:-0}" = 1 ] && [ "$ENGINE" = sed ]; then return 0; fi
  _out=$(render "$_f" | (cd "$REPO" && sh "$HOOKS_DIR/$_h.sh" "$@") 2>&1)
  _rc=$?
  if [ "$_rc" = "$_code" ] && { [ "$_pat" = - ] || printf '%s' "$_out" | grep -Eq -- "$_pat"; }; then
    PASS=$((PASS + 1))
  else
    FAIL=$((FAIL + 1))
    FAILED="$FAILED
  ✗ [$ENGINE] $_h : $_d (code $_rc, attendu $_code ; motif « $_pat »)
$(printf '%s' "$_out" | head -n 5 | sed 's/^/      /')"
  fi
}

# t_not : comme t, mais vérifie en plus que le motif n'apparaît PAS dans la sortie.
t_not() {
  _d="$1" _h="$2" _f="$3" _pat="$4"
  shift 4
  _out=$(render "$_f" | (cd "$REPO" && sh "$HOOKS_DIR/$_h.sh" "$@") 2>&1)
  if printf '%s' "$_out" | grep -Eq -- "$_pat"; then
    FAIL=$((FAIL + 1))
    FAILED="$FAILED
  ✗ [$ENGINE] $_h : $_d (motif interdit « $_pat » présent)"
  else
    PASS=$((PASS + 1))
  fi
}

# assert : vérifie une condition quelconque (commande) et compte le résultat.
#   assert <description> <commande> [args…]
assert() {
  _ad="$1"
  shift
  if "$@"; then
    PASS=$((PASS + 1))
  else
    FAIL=$((FAIL + 1))
    FAILED="$FAILED
  ✗ [$ENGINE] $_ad"
  fi
}

# engines : moteurs JSON disponibles sur la machine.
engines() {
  command -v jq >/dev/null 2>&1 && echo jq
  command -v node >/dev/null 2>&1 && echo node
  echo sed
}

# lint_scripts : shellcheck sur les scripts des hooks, brain, ses modules et install.sh. Obligatoire : son
# absence est un échec (la CI, elle, le lance toujours), sauf dérogation ALLOW_NO_SHELLCHECK=1.
lint_scripts() {
  ENGINE=shellcheck
  if ! command -v shellcheck >/dev/null 2>&1; then
    if [ "${ALLOW_NO_SHELLCHECK:-0}" = 1 ]; then
      echo "⚠ shellcheck absent, analyse sautée (ALLOW_NO_SHELLCHECK=1) : la CI peut encore échouer."
      return 0
    fi
    assert "shellcheck installé (brew install shellcheck · apt-get install shellcheck · ou ALLOW_NO_SHELLCHECK=1 pour passer en connaissance de cause)" false
    return 0
  fi
  # brain est vérifié avec -x (il suit ses modules), puis chaque module de lib/brain à part.
  _ls_out=$(cd "$HOOKS_DIR/.." && {
    shellcheck hooks/*.sh hooks/lib/*.sh hooks/tests/*.sh hooks/tests/cases/*.sh install.sh lib/brain/*.sh scripts/ci-local.sh ci/*.sh
    shellcheck -x brain
  } 2>&1)
  assert "shellcheck sans avertissement
$(printf '%s' "$_ls_out" | head -n 20)" test -z "$_ls_out"
}

fake_secrets
[ -n "$FILTER" ] || lint_scripts
for ENGINE in $(engines); do
  export AB_JSON_ENGINE="$ENGINE"
  for case_file in "$TESTS_DIR"/cases/*.sh; do
    case "$case_file" in *"$FILTER"*) ;; *) continue ;; esac
    setup_sandbox
    NEEDS_JSON=0
    # shellcheck disable=SC1090
    . "$case_file"
    rm -rf "$SANDBOX"
  done
done

echo "Hooks agent-brain : $PASS réussis, $FAIL en échec."
[ "$FAIL" -eq 0 ] || { printf '%s\n' "$FAILED"; exit 1; }
