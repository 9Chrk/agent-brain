#!/bin/sh
# Compte les problèmes récurrents pour savoir quand proposer une skill (règle des ≈ 3 fois, décision B12).
# Stockage local à la machine : ${XDG_STATE_HOME:-~/.local/state}/agent-brain/recurrences.tsv
# Usage : recur.sh note CLÉ "contexte"  |  recur.sh list  |  recur.sh forget CLÉ
set -eu

STATE="${XDG_STATE_HOME:-$HOME/.local/state}/agent-brain"
FILE="$STATE/recurrences.tsv"
THRESHOLD="${RECUR_THRESHOLD:-3}"

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# count KEY : nombre d'occurrences enregistrées pour la clé.
count() { awk -F'\t' -v k="$1" '$2 == k { n++ } END { print n + 0 }' "$FILE" 2>/dev/null || echo 0; }

# cmd_note KEY CONTEXTE : enregistre une occurrence et signale quand le seuil est atteint.
cmd_note() {
  printf '%s' "$1" | grep -Eq '^[a-z0-9]+(-[a-z0-9]+)*$' || die "clé en kebab-case attendue (ex. video-presentation)"
  mkdir -p "$STATE"
  ctx=$(printf '%s' "${2:-}" | tr '\t\n' '  ')
  printf '%s\t%s\t%s\t%s\n' "$(date +%Y-%m-%d)" "$1" "$(basename "$(pwd)")" "$ctx" >> "$FILE"
  n=$(count "$1")
  echo "• « $1 » : $n occurrence(s)"
  if [ "$n" -ge "$THRESHOLD" ] && [ ! -d "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-$1" ]; then
    echo "→ Seuil atteint : PROPOSER à l'utilisateur une skill 9chrk-$1 (contextes : recur.sh list)."
  fi
}

# cmd_list : résumé par clé (nombre, dernière date, projets), puis le détail.
cmd_list() {
  [ -s "$FILE" ] || { echo "(aucune récurrence enregistrée)"; return 0; }
  awk -F'\t' '{ n[$2]++; last[$2] = $1; if (index(p[$2], $3) == 0) p[$2] = p[$2] " " $3 }
    END { for (k in n) printf "%3d  %-32s dernière : %s  projets :%s\n", n[k], k, last[k], p[k] }' "$FILE" | sort -rn
  echo; echo "Détail :"; awk -F'\t' '{ print "  " $1 " · " $2 " · " $3 " · " $4 }' "$FILE"
}

# cmd_forget KEY : retire une clé (skill créée ou faux positif).
cmd_forget() {
  [ -f "$FILE" ] || return 0
  awk -F'\t' -v k="$1" '$2 != k' "$FILE" > "$FILE.tmp" && mv "$FILE.tmp" "$FILE"
  echo "• « $1 » oubliée"
}

case "${1:-}" in
  note) [ $# -ge 2 ] || die "usage : recur.sh note CLÉ \"contexte\""; cmd_note "$2" "${3:-}" ;;
  list) cmd_list ;;
  forget) [ $# -ge 2 ] || die "usage : recur.sh forget CLÉ"; cmd_forget "$2" ;;
  *) sed -n '2,4p' "$0"; exit 1 ;;
esac
