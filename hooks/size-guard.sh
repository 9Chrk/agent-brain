#!/bin/sh
# Hook PostToolUse (Write/Edit/MultiEdit/apply_patch) — AVERTISSEMENT. Signale un fichier
# trop long (MAX_FILE_LINES), une fonction trop longue (MAX_FUNC_LINES), une fonction sans
# docstring / commentaire d'en-tête et des identifiants en français (code toujours en anglais).
. "$(dirname "$0")/lib/common.sh"
ab_init size-guard "$@"
ab_guard_start workflow

MAX_FILE=$(ab_conf MAX_FILE_LINES 300)
MAX_FUNC=$(ab_conf MAX_FUNC_LINES 50)

# lang_of : famille de syntaxe du fichier pour l'analyse des fonctions (vide = ignoré).
lang_of() {
  case "$(ab_ext "$1")" in
    py) echo py ;;
    sh | bash) echo sh ;;
    rs | ts | tsx | js | jsx | mjs | cjs | go | java | kt | swift | c | h | cpp | hpp | cs | php) echo brace ;;
  esac
}

# generated CHEMIN : vrai si le fichier est dans un dossier généré (GENERATED_DIRS) : pas de signal.
generated() {
  for _gd in $(ab_conf GENERATED_DIRS 'dist build target node_modules out coverage .next vendor'); do
    case "/$1" in */"$_gd"/*) return 0 ;; esac
  done
  return 1
}

# check_file : affiche les dépassements et manques d'un fichier.
check_file() {
  [ -f "$1" ] || return 0
  ab_in_list "$(ab_ext "$1")" "$(ab_conf CODE_EXTENSIONS 'rs ts tsx js jsx py go sh')" || return 0
  _cf_name=${1#"$AB_PROJECT"/}
  generated "$_cf_name" && return 0
  _cf_lines=$(wc -l <"$1" | tr -d ' ')
  [ "$_cf_lines" -gt "$MAX_FILE" ] &&
    echo "- $_cf_name : $_cf_lines lignes (max $MAX_FILE) → découpe-le par responsabilité."
  _cf_lang=$(lang_of "$1")
  [ -n "$_cf_lang" ] || return 0
  awk -v lang="$_cf_lang" -v words="$(ab_conf FRENCH_WORDS '')" -f "$AB_LIB/functions.awk" "$1" 2>/dev/null |
    while read -r _cf_kind _cf_id _cf_line _cf_len _cf_doc; do
      if [ "$_cf_kind" = fr ]; then
        echo "- $_cf_name:$_cf_line : identifiant « $_cf_id » en français → le code s'écrit en anglais (commentaires en français)."
        continue
      fi
      [ "$_cf_len" -gt "$MAX_FUNC" ] &&
        echo "- $_cf_name:$_cf_line : fonction $_cf_id de $_cf_len lignes (max $MAX_FUNC) → extrais des sous-fonctions."
      [ "$_cf_doc" = 1 ] ||
        echo "- $_cf_name:$_cf_line : fonction $_cf_id sans docstring ni commentaire d'en-tête (obligatoire, en français)."
    done
}

ISSUES=$(ab_tool_files | while IFS= read -r f; do [ -n "$f" ] && check_file "$f"; done)
[ -n "$ISSUES" ] || exit 0
COUNT=$(printf '%s\n' "$ISSUES" | wc -l | tr -d ' ')
ab_warn "qualité du fichier ($COUNT point(s)) :
$(printf '%s\n' "$ISSUES" | head -n 12)$([ "$COUNT" -gt 12 ] && printf '\n- … et %s autre(s).' $((COUNT - 12)))"
exit 0
