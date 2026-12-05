#!/bin/sh
# Hook PostToolUse (Write/Edit/MultiEdit/apply_patch) — AVERTISSEMENT. Vérifie le sens
# des imports du fichier touché : model/ et core/ n'importent ni view, ni controller, ni
# infra ; un module n'en importe un autre que via son point d'entrée public (index / mod).
. "$(dirname "$0")/lib/common.sh"
ab_init layer-guard "$@"
ab_guard_start workflow

# import_specs : chemins importés par le fichier, normalisés avec « / » (TS/JS, Python,
# Rust, Go). Les imports relatifs conservent leur préfixe ./ ou ../.
import_specs() {
  case "$(ab_ext "$1")" in
    ts | tsx | js | jsx | mjs | cjs | vue | svelte)
      grep -Eo "(from|import|require\\(|import\\()[[:space:]]*['\"][^'\"]+['\"]" "$1" | sed -E "s/.*['\"]([^'\"]+)['\"]/\\1/" ;;
    py)
      sed -n -E 's/^[[:space:]]*(from[[:space:]]+([.A-Za-z0-9_]+)[[:space:]]+import|import[[:space:]]+([A-Za-z0-9_.]+)).*/\2\3/p' "$1" |
        awk '{ n = match($0, /^\.+/) ? RLENGTH : 0; rest = substr($0, n + 1); gsub(/\./, "/", rest)
               p = ""; if (n == 1) p = "./"; for (i = 2; i <= n; i++) p = p "../"; print p rest }' ;;
    rs)
      sed -n -E 's/^[[:space:]]*(pub[[:space:]]+)?use[[:space:]]+([A-Za-z0-9_:]+).*/\2/p' "$1" | sed 's#::#/#g' ;;
    go)
      sed -n -E 's/^[[:space:]]*(import[[:space:]]+)?([A-Za-z_.]+[[:space:]]+)?"([^"]+)"[[:space:]]*$/\3/p' "$1" ;;
  esac
}

# resolve : rend un import relatif absolu par rapport au dossier du fichier (sans « .. »).
resolve() {
  case "$2" in
    ./* | ../*) printf '%s/%s\n' "$(dirname "$1")" "$2" |
      awk -F/ '{ n = 0; for (i = 1; i <= NF; i++) { if ($i == "" || $i == ".") continue
                 if ($i == "..") { if (n > 0) n--; continue } s[++n] = $i }
                 out = ""; for (i = 1; i <= n; i++) out = out "/" s[i]; print out }' ;;
    *) printf '%s\n' "$2" ;;
  esac
}

# file_layer : couche du fichier (model, core ou autre) et module propriétaire.
file_layer() {
  case "$1" in
    */modules/*/model/* | */modules/*/models/* | */modules/*/domain/*) echo model ;;
    */src/core/*) echo core ;;
    *) echo other ;;
  esac
}

# check_file : affiche les imports interdits du fichier.
check_file() {
  [ -f "$1" ] || return 0
  _cf_layer=$(file_layer "$1")
  _cf_mod=$(printf '%s' "$1" | sed -n 's#.*/modules/\([^/]*\)/.*#\1#p')
  import_specs "$1" | while IFS= read -r _cf_spec; do
    [ -n "$_cf_spec" ] || continue
    _cf_abs=$(resolve "$1" "$_cf_spec")
    if [ "$_cf_layer" != other ] &&
      printf '%s' "$_cf_abs" | grep -Eq '(^|/)(view|views|controller|controllers|infra|ui|components)(/|$)'; then
      echo "- $_cf_layer → « $_cf_spec » : la couche $_cf_layer n'importe ni view, ni controller, ni infra (inverse la dépendance via une interface)."
      continue
    fi
    [ "$_cf_layer" = core ] && printf '%s' "$_cf_abs" | grep -Eq '(^|/)modules(/|$)' &&
      echo "- core → « $_cf_spec » : le noyau ne dépend d'aucun module." && continue
    _cf_other=$(printf '%s' "$_cf_abs" | sed -n -E 's#.*(^|/)modules/([^/]+)/([^/]+).*#\2 \3#p')
    [ -n "$_cf_other" ] || continue
    _cf_target=${_cf_other%% *}
    _cf_sub=${_cf_other#* }
    case "$_cf_sub" in index | index.* | mod | mod.rs | lib) continue ;; esac
    [ "$_cf_target" != "$_cf_mod" ] &&
      echo "- import profond « $_cf_spec » : passe par l'API publique du module $_cf_target (son index), pas par ses fichiers internes."
  done
}

ISSUES=$(ab_tool_files | while IFS= read -r f; do [ -n "$f" ] && check_file "$f"; done | head -n 10)
[ -n "$ISSUES" ] || exit 0
ab_warn "imports qui violent les couches :
$ISSUES"
exit 0
