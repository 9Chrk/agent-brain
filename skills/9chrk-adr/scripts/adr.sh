#!/bin/sh
# Gère les ADR d'un projet (docs/adr/NNNN-titre.md) et leur index (docs/adr/README.md).
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
AGENTS_HOME="${AGENTS_HOME:-$HOME/.agents}"
ADR_DIR="${ADR_DIR:-docs/adr}"

# usage : affiche l'aide.
usage() {
  cat <<'EOF'
Usage : adr.sh COMMANDE [arguments]

  new "Titre" [--status proposée]   crée docs/adr/NNNN-titre.md (statut par défaut : proposée)
  status N STATUT                   change le statut (proposée, acceptée, dépréciée, remplacée)
  supersede ANCIENNE NOUVELLE       marque ANCIENNE « remplacée » par NOUVELLE (liens croisés)
  list                              numéro, statut et titre de chaque ADR
  index                             régénère docs/adr/README.md
  obsidian N [projet]               imprime une note Obsidian liée (à écrire APRÈS l'avoir annoncée)
EOF
}

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# slugify TEXTE : minuscules ASCII, accents français retirés, séparateurs en tirets.
# (une substitution par lettre : fiable quelle que soit la locale, contrairement à [éè…]).
slugify() {
  printf '%s' "$1" | sed -e 's/à/a/g; s/â/a/g; s/ä/a/g; s/À/a/g; s/Â/a/g; s/é/e/g; s/è/e/g; s/ê/e/g; s/ë/e/g; s/É/e/g; s/È/e/g; s/Ê/e/g; s/î/i/g; s/ï/i/g; s/Î/i/g; s/ô/o/g; s/ö/o/g; s/Ô/o/g; s/ù/u/g; s/û/u/g; s/ü/u/g; s/Û/u/g; s/ç/c/g; s/Ç/c/g; s/œ/oe/g; s/Œ/oe/g; s/æ/ae/g' \
    | tr 'A-Z' 'a-z' | sed -e 's/[^a-z0-9][^a-z0-9]*/-/g; s/^-//; s/-$//' | cut -c1-60
}

# adr_files : liste les fichiers d'ADR triés par numéro.
adr_files() { ls "$ADR_DIR" 2>/dev/null | grep -E '^[0-9]{4}-.*\.md$' | sort | sed "s#^#$ADR_DIR/#" || true; }

# find_adr N : chemin de l'ADR numéro N (accepte 3 ou 0003).
find_adr() {
  num=$(printf '%04d' "$(echo "$1" | sed 's/^0*//; s/^$/0/')")
  f=$(ls "$ADR_DIR"/"$num"-*.md 2>/dev/null | head -1 || true)
  [ -n "$f" ] || die "ADR $num introuvable dans $ADR_DIR"
  echo "$f"
}

# field FICHIER CLÉ : valeur d'un champ du front matter (ou d'une ligne « Statut : x »).
field() {
  awk -v k="$2" '
    NR == 1 && /^---$/ { fm = 1; next }
    fm && /^---$/ { fm = 0; next }
    fm && index($0, k ":") == 1 { sub("^" k ":[ \t]*", ""); print; exit }
    !fm && k == "statut" && tolower($0) ~ /^\**statut\**[ \t]*:/ { sub(/^[^:]*:[ \t]*/, ""); print; exit }
  ' "$1"
}

# title_of FICHIER : titre de l'ADR (front matter, sinon premier H1 sans le numéro).
title_of() {
  t=$(field "$1" titre)
  [ -n "$t" ] || t=$(grep -m1 '^# ' "$1" | sed -E 's/^# ([0-9]{4} — )?//')
  echo "$t"
}

# set_field FICHIER CLÉ VALEUR : écrit un champ du front matter (et une éventuelle ligne « Statut : »).
set_field() {
  tmp="$1.tmp"
  awk -v k="$2" -v v="$3" '
    NR == 1 && /^---$/ { fm = 1; print; next }
    fm && /^---$/ { fm = 0; print; next }
    fm && index($0, k ":") == 1 { print k ": " v; next }
    !fm && k == "statut" && tolower($0) ~ /^\**statut\**[ \t]*:/ { sub(/:.*/, ": " v); print; next }
    { print }
  ' "$1" > "$tmp" && mv "$tmp" "$1"
}

# template : gabarit canonique s'il existe, sinon celui de la skill.
template() {
  if [ -f "$AGENTS_HOME/templates/adr.md.template" ]; then echo "$AGENTS_HOME/templates/adr.md.template"
  else echo "$(dirname "$SCRIPT_DIR")/assets/adr.md"; fi
}

# cmd_new TITRE STATUT : crée la prochaine ADR numérotée depuis le gabarit.
cmd_new() {
  [ -n "$1" ] || die "titre manquant"
  mkdir -p "$ADR_DIR"
  last=$(adr_files | tail -1 | sed -E 's#.*/([0-9]{4})-.*#\1#' | sed 's/^0*//')
  num=$(printf '%04d' $(( ${last:-0} + 1 )))
  file="$ADR_DIR/$num-$(slugify "$1").md"
  awk -v n="$num" -v t="$1" -v s="$2" -v d="$(date +%Y-%m-%d)" '
    { gsub(/\{\{NUMERO\}\}/, n); gsub(/\{\{DATE\}\}/, d); gsub(/\{\{STATUT\}\}/, s)
      while ((i = index($0, "{{TITRE}}")) > 0) $0 = substr($0, 1, i - 1) t substr($0, i + 9)
      print }' "$(template)" > "$file"
  echo "+ $file"
  cmd_index >/dev/null
}

# cmd_supersede ANCIENNE NOUVELLE : relie deux ADR et passe l'ancienne en « remplacée ».
cmd_supersede() {
  old=$(find_adr "$1"); new=$(find_adr "$2")
  set_field "$old" statut "remplacée"
  set_field "$old" remplacee_par "$(basename "$new" .md)"
  set_field "$new" remplace "$(basename "$old" .md)"
  echo "↪ $(basename "$old" .md) remplacée par $(basename "$new" .md)"
  cmd_index >/dev/null
}

# cmd_list : imprime « numéro · statut · titre » pour chaque ADR.
cmd_list() {
  for f in $(adr_files); do
    printf '%s · %s · %s\n' "$(basename "$f" | cut -c1-4)" "$(field "$f" statut)" "$(title_of "$f")"
  done
}

# cmd_index : régénère docs/adr/README.md (tableau des ADR, généré, ne pas éditer).
cmd_index() {
  mkdir -p "$ADR_DIR"
  {
    echo "# Décisions d'architecture (ADR)"
    echo
    echo "> Index généré par \`9chrk-adr/scripts/adr.sh index\` — ne pas éditer à la main."
    echo
    echo "| N° | Décision | Statut | Date |"
    echo "|---|---|---|---|"
    for f in $(adr_files); do
      printf '| %s | [%s](%s) | %s | %s |\n' "$(basename "$f" | cut -c1-4)" "$(title_of "$f")" \
        "$(basename "$f")" "$(field "$f" statut)" "$(field "$f" date)"
    done
  } > "$ADR_DIR/README.md"
  echo "✓ $ADR_DIR/README.md ($(adr_files | grep -c . || true) ADR)"
}

# cmd_obsidian N PROJET : imprime une note Obsidian concise et maillée pour l'ADR N.
cmd_obsidian() {
  f=$(find_adr "$1"); project="${2:-$(basename "$(pwd)")}"
  decision=$(awk '/^## Décision/ { on = 1; next } /^## / { on = 0 } on && NF { print; exit }' "$f")
  cat <<EOF
---
tags: [architecture, adr, $project]
source: $project/$f
date: $(field "$f" date)
---
# $project — ADR $(basename "$f" | cut -c1-4) : $(title_of "$f")

**Décision** : ${decision:-voir l'ADR}
**Statut** : $(field "$f" statut)

Liens : [[00-Index/MEMORY]] · [[01-Projets/$project]] · [[02-Architecture/$project-adr]]
EOF
}

main() {
  cmd="${1:-}"; [ $# -gt 0 ] && shift
  case "$cmd" in
    new)
      title="${1:-}"; status="proposée"
      [ "${2:-}" = "--status" ] && status="${3:-proposée}"
      cmd_new "$title" "$status" ;;
    status)
      [ $# -eq 2 ] || die "usage : status N STATUT"
      f=$(find_adr "$1")  # affectation seule : un échec arrête le script (set -e)
      set_field "$f" statut "$2"; echo "✓ statut : $2"; cmd_index >/dev/null ;;
    supersede) [ $# -eq 2 ] || die "usage : supersede ANCIENNE NOUVELLE"; cmd_supersede "$1" "$2" ;;
    list) cmd_list ;;
    index) cmd_index ;;
    obsidian) [ $# -ge 1 ] || die "usage : obsidian N [projet]"; cmd_obsidian "$1" "${2:-}" ;;
    -h|--help|"") usage ;;
    *) usage; exit 1 ;;
  esac
}

main "$@"
