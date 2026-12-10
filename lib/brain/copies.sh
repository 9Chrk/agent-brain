# shellcheck shell=sh disable=SC2034
# Copies gérées : repli quand les liens symboliques sont impossibles (Windows / Git Bash sans
# droit de créer des liens NTFS). Chaque copie posée par brain est inscrite dans un manifeste
# (chemin, source, empreinte) : brain ne remplace ou ne retire une copie que si elle n'a pas
# été modifiée depuis, sinon il la laisse telle quelle. BRAIN_LINK_MODE=copy force ce mode.
# Module de brain : sourcé par le script brain, pas exécuté seul.

COPIES_MANIFEST="${AB_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/agent-brain}/managed-copies"
LINK_MODE=""

# link_mode : « symlink » si le système crée de vrais liens, sinon « copy » (résultat mémorisé).
link_mode() {
  if [ -z "$LINK_MODE" ]; then
    case "${BRAIN_LINK_MODE:-}" in
      copy | symlink) LINK_MODE=$BRAIN_LINK_MODE ;;
      *)
        _lm=$(mktemp -d "${TMPDIR:-/tmp}/brain-ln.XXXXXX")
        if ln -s "$_lm" "$_lm/l" 2>/dev/null && [ -L "$_lm/l" ]; then LINK_MODE=symlink; else LINK_MODE=copy; fi
        rm -rf "$_lm"
        ;;
    esac
  fi
  printf '%s' "$LINK_MODE"
}

# tree_hash CHEMIN : empreinte stable d'un fichier ou d'un dossier (noms et contenus).
tree_hash() {
  if [ -d "$1" ]; then
    (cd "$1" && find . -type f | LC_ALL=C sort | while IFS= read -r _th; do
      printf '%s ' "$_th"
      cksum <"$_th"
    done) | cksum | cut -d ' ' -f 1
  else
    cksum <"$1" | cut -d ' ' -f 1
  fi
}

# copy_entry CHEMIN : ligne « chemin<TAB>source<TAB>empreinte » du manifeste, vide si absente.
copy_entry() {
  [ -f "$COPIES_MANIFEST" ] || return 0
  awk -F '\t' -v p="$1" '$1 == p { line = $0 } END { if (line != "") print line }' "$COPIES_MANIFEST"
}

# copy_source CHEMIN : source d'une copie gérée (vide si le chemin n'en est pas une).
copy_source() { copy_entry "$1" | cut -f 2; }

# copy_owned CHEMIN : vrai si CHEMIN est une copie posée par brain et non modifiée depuis.
copy_owned() {
  [ -e "$1" ] && [ ! -L "$1" ] || return 1
  _co=$(copy_entry "$1")
  [ -n "$_co" ] || return 1
  # Empreinte vide (cksum indisponible) : dans le doute, la copie n'est pas réputée intacte.
  _co_h=$(tree_hash "$1")
  [ -n "$_co_h" ] && [ "$_co_h" = "$(printf '%s' "$_co" | cut -f 3)" ]
}

# copy_forget CHEMIN : retire CHEMIN du manifeste.
copy_forget() {
  [ "$DRY" = 1 ] || [ ! -f "$COPIES_MANIFEST" ] && return 0
  awk -F '\t' -v p="$1" '$1 != p' "$COPIES_MANIFEST" >"$COPIES_MANIFEST.tmp" && mv "$COPIES_MANIFEST.tmp" "$COPIES_MANIFEST"
}

# copy_place SOURCE CHEMIN : copie SOURCE vers CHEMIN et l'inscrit au manifeste.
copy_place() {
  run cp -R "$1" "$2" || return 1
  [ "$DRY" = 1 ] && return 0
  copy_forget "$2"
  mkdir -p "$(dirname "$COPIES_MANIFEST")"
  printf '%s\t%s\t%s\n' "$2" "$1" "$(tree_hash "$2")" >>"$COPIES_MANIFEST"
}

# place_link SOURCE CHEMIN : crée le lien, ou la copie gérée si les liens sont impossibles.
place_link() {
  if [ "$(link_mode)" = symlink ]; then run ln -s "$1" "$2"; else copy_place "$1" "$2"; fi
}

# replace_owned SOURCE CHEMIN : met à jour un lien ou une copie déjà gérés par brain.
replace_owned() {
  if [ -L "$2" ]; then run ln -sfn "$1" "$2"; else run rm -rf "$2" && copy_place "$1" "$2"; fi
}

# remove_owned CHEMIN : retire un lien ou une copie gérés par brain.
remove_owned() {
  if [ -L "$1" ]; then run rm "$1"; else run rm -rf "$1" && copy_forget "$1"; fi
}

# link_target CHEMIN : cible d'un lien, ou source d'une copie gérée.
link_target() { readlink "$1" 2>/dev/null || copy_source "$1"; }

# copy_current SOURCE CHEMIN : vrai si CHEMIN est une copie gérée, intacte et à jour de SOURCE.
copy_current() {
  copy_owned "$2" && [ "$(copy_source "$2")" = "$1" ] && [ "$(tree_hash "$1")" = "$(tree_hash "$2")" ]
}
