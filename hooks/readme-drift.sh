#!/bin/sh
# Hook Stop — AVERTISSEMENT. Compare la section « Structure du dépôt » du README à
# l'arborescence réelle (entrées de premier niveau) et vérifie les compteurs du type
# « 37 skills ». Signale chaque dérive une seule fois par session (une relance au plus).
. "$(dirname "$0")/lib/common.sh"
ab_init readme-drift "$@"
ab_guard_start workflow
README="$AB_PROJECT/README.md"
[ -f "$README" ] || exit 0
[ "$(ab_json .stop_hook_active)" = true ] && exit 0
git -C "$AB_PROJECT" rev-parse --git-dir >/dev/null 2>&1 || exit 0

# documented : entrées de premier niveau listées dans le bloc de code de la section structure
# (un chemin imbriqué comme « .github/workflows/ » compte pour son premier segment).
documented() {
  awk '
    /^#+ / { insec = ($0 ~ /[Ss]tructure/); next }
    insec && /^```/ { if (inblock) exit; inblock = 1; next }
    inblock && /^(├──|└──|\|--|`--)/ {
      sub(/^(├──|└──|\|--|`--)[ \t]*/, ""); sub(/[ \t]+(#|←|<-|—|-).*$/, ""); sub(/\/.*$/, ""); print
    }' "$README" | grep -v '^$' | sort -u
}

# actual : entrées de premier niveau du dépôt (suivies ou non ignorées).
actual() {
  git -C "$AB_PROJECT" ls-files -co --exclude-standard 2>/dev/null | cut -d/ -f1 | sort -u
}

# tree_drift : entrées listées mais absentes, et dossiers présents mais non listés.
tree_drift() {
  _td_doc=$(documented)
  [ -n "$_td_doc" ] || return 0
  _td_act=$(actual)
  printf '%s\n' "$_td_doc" | while IFS= read -r _td; do
    printf '%s\n' "$_td_act" | grep -qxF "$_td" || echo "- « $_td » est listé dans la structure du README mais n'existe pas."
  done
  printf '%s\n' "$_td_act" | while IFS= read -r _td; do
    case "$_td" in .* | "") continue ;; esac
    [ -d "$AB_PROJECT/$_td" ] || continue
    printf '%s\n' "$_td_doc" | grep -qxF "$_td" || echo "- le dossier « $_td/ » n'apparaît pas dans la structure du README."
  done
}

# counter_drift : compteurs « N <dossier> » du README qui ne correspondent plus.
counter_drift() {
  for _cd in "$AB_PROJECT"/*/; do
    _cd_name=$(basename "$_cd")
    _cd_said=$(grep -Eio "[0-9]+ $_cd_name([^A-Za-z]|$)" "$README" | grep -Eo '^[0-9]+' | head -n 1)
    [ -n "$_cd_said" ] || continue
    _cd_real=$(find "$_cd" -mindepth 1 -maxdepth 1 ! -name '.*' | wc -l | tr -d ' ')
    [ "$_cd_said" = "$_cd_real" ] || echo "- le README annonce $_cd_said $_cd_name, il y en a $_cd_real."
  done
}

DRIFT=$({
  tree_drift
  counter_drift
} | head -n 10)
[ -n "$DRIFT" ] || exit 0
MARK="$AB_STATE/readme-drift/$(ab_key "$(ab_json .session_id)|$AB_PROJECT|$DRIFT")"
[ -f "$MARK" ] && exit 0
mkdir -p "$(dirname "$MARK")" 2>/dev/null && : >"$MARK"
ab_stop_block "avertissement (non bloquant, signalé une seule fois) : le README ne reflète plus le dépôt :
$DRIFT
Mets à jour la section « Structure du dépôt » / les compteurs, ou ignore si c'est voulu."
exit 0
