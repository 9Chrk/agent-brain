#!/bin/sh
# Tient docs/plan/ à jour pour le travail multi-agents (voir SKILL.md de 9chrk-plan).
# Formats : a-faire.md  « - [ ] T-001 · Titre »  /  en cours « - [~] T-001 · Titre — branche `b` · date »
#           fait.md     « - [x] T-001 · Titre — branche `b` · date[ · note] »
set -eu

PLAN_DIR="${PLAN_DIR:-docs/plan}"
BRANCH="" NOTE="" COMMIT=0

# usage : affiche l'aide.
usage() {
  cat <<'EOF'
Usage : plan.sh [--dir docs/plan] COMMANDE [arguments] [--branch B] [--note TEXTE] [--commit]

  status                 phase courante, compteurs, tâches en cours, dernières entrées du journal
  list                   tâches à faire et en cours
  add "Titre"            ajoute une tâche (identifiant T-NNN attribué automatiquement)
  claim ID|texte         prend une tâche : la marque en cours avec la branche (défaut : branche git courante)
  release ID|texte       rend une tâche prise (retour à « à faire »)
  done ID|texte          termine une tâche : la déplace dans fait.md et journalise
  log "message"          ajoute une entrée datée à progression.md
  note "constat"         ajoute un constat daté à constats.md

--commit : commite immédiatement docs/plan/ (à pousser ensuite) pour que les autres agents le voient.
EOF
}

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# now : date et heure locales au format AAAA-MM-JJ HH:MM.
now() { date '+%Y-%m-%d %H:%M'; }

# ensure_files : crée les fichiers du plan absents (titre seul) pour ne jamais échouer sur un plan neuf.
ensure_files() {
  mkdir -p "$PLAN_DIR"
  for pair in "a-faire:À faire" "fait:Fait" "progression:Progression" "constats:Constats"; do
    f="$PLAN_DIR/${pair%%:*}.md"
    [ -f "$f" ] || printf '# %s\n\n' "${pair#*:}" > "$f"
  done
}

# task_lines FICHIER : imprime les lignes de tâche (cases - [ ], - [~], - [x]).
task_lines() { grep -E '^[[:space:]]*- \[[ ~xX]\] ' "$1" 2>/dev/null || true; }

# next_id : calcule le prochain identifiant T-NNN libre (à faire + fait).
next_id() {
  max=$( { task_lines "$PLAN_DIR/a-faire.md"; task_lines "$PLAN_DIR/fait.md"; } \
    | grep -oE 'T-[0-9]+' | sed 's/T-0*//' | sort -n | tail -1)
  printf 'T-%03d' $(( ${max:-0} + 1 ))
}

# find_task MOTIF : renvoie le numéro de ligne unique de la tâche (ID exact ou texte) dans a-faire.md.
find_task() {
  matches=$(awk -v q="$1" '
    /^[[:space:]]*- \[[ ~]\] / {
      id = ""; if (match($0, /T-[0-9]+/)) id = substr($0, RSTART, RLENGTH)
      if (id == q || (q !~ /^T-[0-9]+$/ && index(tolower($0), tolower(q)) > 0)) print NR
    }' "$PLAN_DIR/a-faire.md")
  count=$(printf '%s\n' "$matches" | grep -c . || true)
  [ "$count" -eq 1 ] || die "« $1 » correspond à $count tâche(s) dans a-faire.md : préciser l'identifiant"
  echo "$matches"
}

# line_at N : imprime la ligne N de a-faire.md.
line_at() { sed -n "${1}p" "$PLAN_DIR/a-faire.md"; }

# replace_line N TEXTE : remplace (ou supprime si TEXTE vide) la ligne N de a-faire.md.
replace_line() {
  tmp="$PLAN_DIR/.a-faire.tmp"
  awk -v n="$1" -v t="$2" 'NR == n { if (t != "") print t; next } { print }' "$PLAN_DIR/a-faire.md" > "$tmp"
  mv "$tmp" "$PLAN_DIR/a-faire.md"
}

# base_title LIGNE : extrait « ID · Titre » sans la case ni le suffixe « — branche … ».
base_title() { printf '%s\n' "$1" | sed -E 's/^[[:space:]]*- \[[ ~xX]\] //; s/ — branche .*$//'; }

# current_branch : branche git courante (vide hors dépôt).
# (symbolic-ref fonctionne aussi sur un dépôt sans commit ; vide si HEAD est détachée).
current_branch() { git symbolic-ref --short -q HEAD 2>/dev/null || true; }

# log_entry MESSAGE : ajoute une ligne datée à progression.md.
log_entry() { printf -- '- %s · %s\n' "$(now)" "$1" >> "$PLAN_DIR/progression.md"; }

# git_commit MESSAGE : commite docs/plan/ si --commit a été demandé.
git_commit() {
  [ "$COMMIT" -eq 1 ] || return 0
  git add -- "$PLAN_DIR" && git commit -q -m "$1" -- "$PLAN_DIR" && echo "• commité : $1 (penser à pousser)"
}

# cmd_add TITRE : ajoute une tâche à faire.
cmd_add() {
  [ -n "${1:-}" ] || die "titre manquant"
  id=$(next_id)
  printf -- '- [ ] %s · %s\n' "$id" "$1" >> "$PLAN_DIR/a-faire.md"
  echo "+ $id · $1"
  git_commit "Plan : ajoute la tâche $id ($1)."
}

# cmd_claim MOTIF : marque une tâche en cours pour la branche courante ; refuse si déjà prise.
cmd_claim() {
  n=$(find_task "$1"); line=$(line_at "$n")
  case "$line" in *"- [~] "*) die "déjà en cours : $line" ;; esac
  b="${BRANCH:-$(current_branch)}"
  [ -n "$b" ] || die "branche inconnue : passer --branch"
  [ "$b" = "main" ] || [ "$b" = "master" ] && die "on ne travaille jamais sur $b : créer une branche d'abord"
  title=$(base_title "$line")
  replace_line "$n" "- [~] $title — branche \`$b\` · depuis $(now)"
  log_entry "prise : $title (branche \`$b\`)"
  echo "~ en cours : $title (branche $b)"
  git_commit "Plan : prend ${title%% ·*} sur la branche $b."
}

# cmd_release MOTIF : rend une tâche prise.
cmd_release() {
  n=$(find_task "$1"); line=$(line_at "$n"); title=$(base_title "$line")
  case "$line" in *"- [~] "*) ;; *) die "pas en cours : $line" ;; esac
  replace_line "$n" "- [ ] $title"
  log_entry "rendue : $title${NOTE:+ — $NOTE}"
  echo "↺ rendue : $title"
  git_commit "Plan : rend ${title%% ·*}."
}

# cmd_done MOTIF : termine une tâche, la déplace dans fait.md et journalise.
cmd_done() {
  n=$(find_task "$1"); line=$(line_at "$n"); title=$(base_title "$line")
  b=$(printf '%s\n' "$line" | sed -nE 's/.*branche `([^`]*)`.*/\1/p')
  b="${b:-${BRANCH:-$(current_branch)}}"
  replace_line "$n" ""
  printf -- '- [x] %s — branche `%s` · %s%s\n' "$title" "$b" "$(now)" "${NOTE:+ · $NOTE}" >> "$PLAN_DIR/fait.md"
  log_entry "terminée : $title${NOTE:+ — $NOTE}"
  echo "✓ terminée : $title"
  git_commit "Plan : termine ${title%% ·*}."
}

# indent_or_none TEXTE : imprime TEXTE indenté, ou « (aucune) » s'il est vide.
indent_or_none() {
  if [ -n "$1" ]; then printf '%s\n' "$1" | sed 's/^/  /'; else echo "  (aucune)"; fi
}

# cmd_list : imprime les tâches en cours puis à faire.
cmd_list() {
  echo "En cours :"; indent_or_none "$(task_lines "$PLAN_DIR/a-faire.md" | grep -F -- '- [~]' || true)"
  echo "À faire :"; indent_or_none "$(task_lines "$PLAN_DIR/a-faire.md" | grep -F -- '- [ ]' || true)"
}

# cmd_status : vue d'ensemble pour un agent qui arrive sur le projet.
cmd_status() {
  phase=$(grep -m1 -E '^(phase:|Phase courante)' "$PLAN_DIR/phases.md" 2>/dev/null || echo "phase : inconnue (phases.md absent)")
  todo=$(task_lines "$PLAN_DIR/a-faire.md" | grep -cF -- '- [ ]' || true)
  doing=$(task_lines "$PLAN_DIR/a-faire.md" | grep -cF -- '- [~]' || true)
  done_n=$(task_lines "$PLAN_DIR/fait.md" | grep -c . || true)
  echo "$phase"
  echo "Tâches : $todo à faire · $doing en cours · $done_n faites"
  cmd_list
  echo "Journal (5 dernières entrées) :"
  indent_or_none "$(grep -E '^- ' "$PLAN_DIR/progression.md" | tail -5 || true)"
}

main() {
  args=""; cmd=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --dir) PLAN_DIR="$2"; shift ;;
      --branch) BRANCH="$2"; shift ;;
      --note) NOTE="$2"; shift ;;
      --commit) COMMIT=1 ;;
      -h|--help) usage; exit 0 ;;
      *) if [ -z "$cmd" ]; then cmd="$1"; else args="$1"; fi ;;
    esac
    shift
  done
  ensure_files
  case "$cmd" in
    status|"") cmd_status ;;
    list) cmd_list ;;
    add) cmd_add "$args" ;;
    claim) cmd_claim "$args" ;;
    release) cmd_release "$args" ;;
    done) cmd_done "$args" ;;
    log) [ -n "$args" ] || die "message manquant"; log_entry "$args"; echo "+ journal : $args"; git_commit "Plan : journal mis à jour." ;;
    note) [ -n "$args" ] || die "constat manquant"; printf -- '- %s · %s\n' "$(now)" "$args" >> "$PLAN_DIR/constats.md"; echo "+ constat : $args"; git_commit "Plan : nouveau constat." ;;
    *) usage; exit 1 ;;
  esac
}

main "$@"
