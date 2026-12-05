#!/bin/sh
# Hook PostToolUse (Write/Edit/MultiEdit/apply_patch) — AVERTISSEMENT. Vérifie que le
# fichier touché respecte l'arborescence canonique (src/{core,modules,infra,app}/ et,
# dans un module, model/ controller/ view/…). Inactif tant que le projet n'a pas src/modules/.
. "$(dirname "$0")/lib/common.sh"
ab_init arch-guard "$@"
ab_guard_start workflow
[ -d "$AB_PROJECT/src/modules" ] || exit 0

ROOTS=$(ab_conf ARCH_ROOTS 'core modules infra app')
LAYERS=$(ab_conf ARCH_MODULE_LAYERS 'model controller view')
ROOT_FILES=$(ab_conf ARCH_SRC_ROOT_FILES 'main.rs lib.rs main.ts index.ts')

# module_root_file_ok : vrai si un fichier posé à la racine d'un module est admis
# (point d'entrée public, déclaration de module, tests, README).
module_root_file_ok() {
  case "$2" in
    index.* | mod.rs | lib.rs | __init__.py | README.md | "$1".* | *.test.* | *.spec.* | *_test.* | test_*) return 0 ;;
  esac
  return 1
}

# check_file : affiche le problème d'arborescence du fichier, s'il y en a un.
check_file() {
  case "$1" in "$AB_PROJECT"/src/*) ;; *) return 0 ;; esac
  _cf_rel=${1#"$AB_PROJECT"/src/}
  case "$_cf_rel" in
    */*) ;;
    *)
      ab_in_list "$_cf_rel" "$ROOT_FILES" ||
        echo "- src/$_cf_rel : fichier à la racine de src/ (attendu dans $(echo "$ROOTS" | sed 's/ /, /g'))."
      return 0
      ;;
  esac
  _cf_top=${_cf_rel%%/*}
  if ! ab_in_list "$_cf_top" "$ROOTS"; then
    echo "- src/$_cf_rel : dossier « $_cf_top » hors arborescence (src/{$(echo "$ROOTS" | tr ' ' ',')})."
    return 0
  fi
  [ "$_cf_top" = modules ] || return 0
  _cf_rest=${_cf_rel#modules/}
  _cf_mod=${_cf_rest%%/*}
  _cf_in=${_cf_rest#*/}
  [ "$_cf_in" != "$_cf_rest" ] || return 0
  case "$_cf_in" in
    */*)
      ab_in_list "${_cf_in%%/*}" "$LAYERS" ||
        echo "- src/$_cf_rel : couche « ${_cf_in%%/*} » inconnue dans le module $_cf_mod (attendu : $LAYERS)."
      ;;
    *)
      module_root_file_ok "$_cf_mod" "$_cf_in" ||
        echo "- src/$_cf_rel : à la racine du module, seuls index/mod, tests et README sont admis ; range-le dans une couche."
      ;;
  esac
}

ISSUES=$(ab_tool_files | while IFS= read -r f; do [ -n "$f" ] && check_file "$f"; done)
[ -n "$ISSUES" ] || exit 0
ab_warn "fichier hors de l'arborescence modules/MVC :
$ISSUES
Déplace-le au bon endroit (un module = une fonctionnalité, une couche = une responsabilité) ou, si c'est voulu, ajuste .agent-brain/hooks.conf avec l'utilisateur."
exit 0
