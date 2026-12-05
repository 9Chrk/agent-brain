#!/bin/sh
# Hook Stop — BLOQUANT (empêche l'arrêt). Si des fichiers de code ont changé pendant le
# tour et que la commande de vérification du projet échoue, l'agent doit continuer.
#   done-gate.sh --baseline  (UserPromptSubmit) : mémorise l'état du code au début du tour.
#   done-gate.sh             (Stop)             : compare, lance CMD_CHECK, bloque si rouge.
# Garde anti-boucle : stop_hook_active + DONE_GATE_MAX_BLOCKS tentatives au plus par tour.
. "$(dirname "$0")/lib/common.sh"
ab_init done-gate "$@"
ab_guard_start workflow
[ -n "${SY_CHILD:-}" ] && exit 0
git -C "$AB_PROJECT" rev-parse --git-dir >/dev/null 2>&1 || exit 0

SESSION=$(ab_json .session_id)
STATE_DIR="$AB_STATE/done-gate"
BASE="$STATE_DIR/$(ab_key "$SESSION|$AB_PROJECT")"
mkdir -p "$STATE_DIR" 2>/dev/null

# is_code : vrai si le chemin a une extension de code (CODE_EXTENSIONS).
is_code() {
  ab_in_list "$(ab_ext "$1")" "$(ab_conf CODE_EXTENSIONS 'rs ts tsx js jsx py go sh')"
}

# fingerprint : empreinte du code non commité (chemin + somme de contrôle par fichier).
fingerprint() {
  git -C "$AB_PROJECT" status --porcelain -uall 2>/dev/null | cut -c4- | sed 's/.* -> //' | sort |
    while IFS= read -r _fp; do
      is_code "$_fp" || continue
      if [ -f "$AB_PROJECT/$_fp" ]; then printf '%s %s\n' "$_fp" "$(cksum <"$AB_PROJECT/$_fp")"; else echo "$_fp deleted"; fi
    done | cksum
}

# save_baseline : enregistre HEAD et l'empreinte actuelle, remet le compteur à zéro.
save_baseline() {
  printf '%s\n%s\n' "$(git -C "$AB_PROJECT" rev-parse HEAD 2>/dev/null)" "$(fingerprint)" >"$BASE.base"
  rm -f "$BASE.count"
}

# code_changed : vrai si du code a changé depuis la ligne de base (ou, sans ligne de
# base, s'il reste du code non commité).
code_changed() {
  if [ ! -f "$BASE.base" ]; then
    [ -n "$(git -C "$AB_PROJECT" status --porcelain -uall 2>/dev/null | cut -c4- | while IFS= read -r _cc; do is_code "$_cc" && echo x; done)" ]
    return
  fi
  _cc_head=$(sed -n 1p "$BASE.base")
  [ "$(sed -n 2p "$BASE.base")" != "$(fingerprint)" ] && return 0
  [ "$_cc_head" = "$(git -C "$AB_PROJECT" rev-parse HEAD 2>/dev/null)" ] && return 1
  git -C "$AB_PROJECT" diff --name-only "$_cc_head" HEAD 2>/dev/null | while IFS= read -r _cc; do is_code "$_cc" && echo x; done | grep -q x
}

# agents_check_cmd : commande lue dans l'AGENTS.md du projet (ligne CMD_CHECK, ou ligne
# « Vérification complète » / « Lint / Build / Typecheck » avec une commande entre backticks).
agents_check_cmd() {
  _acc_f="$AB_PROJECT/AGENTS.md"
  [ -f "$_acc_f" ] || return 1
  _acc=$(grep -E 'CMD_CHECK[[:space:]]*[:=]' "$_acc_f" | grep -v '{{' | head -n 1)
  if [ -n "$_acc" ]; then
    case "$_acc" in
      *'`'*) printf '%s' "$_acc" | sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p' ;;
      *) printf '%s' "$_acc" | sed -E 's/.*CMD_CHECK[[:space:]]*[:=][[:space:]]*//' ;;
    esac
    return 0
  fi
  grep -Ei '(vérification complète|verification complete|lint / build / typecheck)[^`]*`[^`{]+`' "$_acc_f" |
    head -n 1 | sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p' | grep .
}

# check_cmd : commande de vérification du projet (AGENTS.md, puis just/make/scripts/npm).
check_cmd() {
  agents_check_cmd && return 0
  for _ck_j in justfile Justfile .justfile; do
    grep -Eq '^check:' "$AB_PROJECT/$_ck_j" 2>/dev/null && command -v just >/dev/null 2>&1 && { echo "just check"; return 0; }
  done
  grep -Eq '^check:' "$AB_PROJECT/Makefile" 2>/dev/null && { echo "make check"; return 0; }
  [ -f "$AB_PROJECT/scripts/check.sh" ] && { echo "sh scripts/check.sh"; return 0; }
  grep -Eq '"check"[[:space:]]*:' "$AB_PROJECT/package.json" 2>/dev/null && { echo "npm run -s check"; return 0; }
  return 1
}

# signal_no_check : prévient l'humain, une seule fois par projet, qu'aucun check n'existe.
signal_no_check() {
  _snc="$STATE_DIR/nocheck-$(ab_key "$AB_PROJECT")"
  [ -f "$_snc" ] && return 0
  : >"$_snc"
  printf '{"systemMessage":%s}\n' "$(ab_json_str "agent-brain/done-gate : aucune commande de vérification trouvée pour $(basename "$AB_PROJECT") (CMD_CHECK dans AGENTS.md, just/make check ou scripts/check.sh). done-gate est inactif ici.")"
}

if [ "$AB_MODE" = --baseline ]; then
  save_baseline
  exit 0
fi

code_changed || exit 0
CMD=$(check_cmd) || {
  signal_no_check
  exit 0
}
COUNT=$(cat "$BASE.count" 2>/dev/null || echo 0)
MAX=$(ab_conf DONE_GATE_MAX_BLOCKS 3)
if [ "$(ab_json .stop_hook_active)" = true ] && [ "$COUNT" -ge "$MAX" ]; then
  save_baseline
  printf '{"systemMessage":%s}\n' "$(ab_json_str "agent-brain/done-gate : « $CMD » échoue encore après $MAX tentatives ; arrêt autorisé pour éviter une boucle. À reprendre.")"
  exit 0
fi
OUT=$(cd "$AB_PROJECT" && ab_timeout "$(ab_conf DONE_GATE_TIMEOUT 300)" sh -c "$CMD" 2>&1)
RC=$?
if [ "$RC" -eq 0 ]; then
  save_baseline
  exit 0
fi
echo $((COUNT + 1)) >"$BASE.count"
[ "$RC" -eq 124 ] && OUT="(délai dépassé)
$OUT"
ab_stop_block "du code a changé et « $CMD » échoue (code $RC, tentative $((COUNT + 1))/$MAX). Corrige avant de terminer :
$(printf '%s\n' "$OUT" | tail -n "$(ab_conf DONE_GATE_OUTPUT_LINES 40)")"
exit 0
