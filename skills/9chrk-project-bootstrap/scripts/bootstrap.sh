#!/bin/sh
# Démarre un projet selon le cadre agent-brain v2, ou audite un projet existant.
# Idempotent : ne réécrit jamais un fichier existant. Voir --help.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SKILL_DIR=$(dirname "$SCRIPT_DIR")
AGENTS_HOME="${AGENTS_HOME:-$HOME/.agents}"
TEMPLATES="$AGENTS_HOME/templates"
. "$SCRIPT_DIR/lib/stacks.sh"

NAME="" STACK="" LICENSE_ID="MIT" LICENSE_FILE="" AUTHOR="" GITHUB_USER="" DESCRIPTION=""
DIR="." DRY_RUN=0 MODE="auto" CREATED=0 SKIPPED=0 MISSING=0

# read_conf FICHIER CLE : lit une clé KEY=value (sans exécuter le fichier).
read_conf() {
  [ -f "$1" ] || return 1
  _rc=$(grep -E "^[[:space:]]*$2[[:space:]]*=" "$1" 2>/dev/null | tail -n 1 || true)
  [ -n "$_rc" ] || return 1
  printf '%s' "${_rc#*=}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'$/\1/"
}

# usage : affiche l'aide.
usage() {
  cat <<'EOF'
Usage : bootstrap.sh --stack STACK [options] [DOSSIER]

  --stack STACK        rust | ts-react | python | tauri (obligatoire sauf --migrate)
  --name NOM           nom du projet (défaut : nom du dossier)
  --description TEXTE  pitch en une phrase (README)
  --author NOM         titulaire du copyright (défaut : git config user.name ou brain.conf)
  --github-user NOM    identifiant GitHub pour les liens (défaut : profile.conf / brain.conf)
  --license ID         MIT par défaut ; autre ID : fournir --license-file
  --license-file F     texte de licence à utiliser (placeholders {{ANNEE}}, {{AUTEUR}} ou {{TITULAIRE}})
  --migrate            audit seul : liste les écarts d'un projet existant, n'écrit rien
  --apply              applique sur un projet existant (après accord explicite)
  --dry-run            montre ce qui serait créé, sans rien écrire

Codes de sortie : 0 ok · 1 erreur · 3 projet exempté ou existant sans --apply.
EOF
}

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# parse_args ARGS... : remplit les variables globales depuis la ligne de commande.
parse_args() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --stack) STACK="$2"; shift ;;
      --name) NAME="$2"; shift ;;
      --description) DESCRIPTION="$2"; shift ;;
      --author) AUTHOR="$2"; shift ;;
      --github-user) GITHUB_USER="$2"; shift ;;
      --license) LICENSE_ID="$2"; shift ;;
      --license-file) LICENSE_FILE="$2"; shift ;;
      --migrate) MODE="migrate" ;;
      --apply) MODE="apply" ;;
      --dry-run) DRY_RUN=1 ;;
      -h|--help) usage; exit 0 ;;
      -*) die "option inconnue : $1 (voir --help)" ;;
      *) DIR="$1" ;;
    esac
    shift
  done
}

# template_path CHEMIN : renvoie le gabarit canonique s'il existe, sinon celui de secours.
template_path() {
  if [ -e "$TEMPLATES/$1" ]; then echo "$TEMPLATES/$1"
  elif [ -e "$SKILL_DIR/assets/$1" ]; then echo "$SKILL_DIR/assets/$1"
  else echo ""; fi
}

# write_map : écrit la table placeholder → valeur (une paire « CLÉ<TAB>valeur » par ligne).
write_map() {
  pkg=$(echo "$NAME" | tr 'A-Z-' 'a-z_' | tr -cd 'a-z0-9_')
  {
    printf 'NOM_DU_PROJET\t%s\nNOM_REPO\t%s\nNOM_PROJET\t%s\n' "$NAME" "$NAME" "$NAME"
    printf 'NOM_PAQUET\t%s\nANNEE\t%s\nDATE\t%s\n' "$pkg" "$(date +%Y)" "$(date +%Y-%m-%d)"
    printf 'AUTEUR\t%s\nLICENCE\t%s\nSTACK\t%s\n' "$AUTHOR" "$LICENSE_ID" "$STACK"
    # Noms utilisés par les gabarits de templates/ (LICENSE.MIT, CHANGELOG, CONTRIBUTING, AGENTS.md).
    printf 'TITULAIRE\t%s\nSLUG_DEPOT\t%s\nVERSION\t%s\n' "$AUTHOR" "$NAME" "0.1.0"
    printf 'GITHUB_USER\t%s\n' "$GITHUB_USER"
    printf 'PHASE_COURANTE\t%s\nSTATUT_CADRE\t%s\n' "0 · Cadrage" "cadre complet (non exempté)"
    [ -n "$DESCRIPTION" ] && printf 'PITCH_EN_UNE_PHRASE\t%s\nDESCRIPTION\t%s\n' "$DESCRIPTION" "$DESCRIPTION"
    printf 'LANGAGE_ET_VERSION\t%s\nCMD_INSTALL\t%s\nCMD_TEST\t%s\n' "$S_LANG" "$S_INSTALL" "$S_TEST"
    printf 'CMD_BUILD\t%s\nCMD_LINT\t%s\nCMD_CHECK\t%s\n' "$S_BUILD" "$S_LINT" "sh scripts/check.sh"
    printf 'REGLES_TYPAGE_OU_LINT\t%s\n' "$S_RULES"
  } > "$MAP"
}

# fill SOURCE : imprime SOURCE avec les placeholders connus remplacés (sans regex, donc sans échappement).
fill() {
  awk -F'\t' '
    function repl(s, k, v,   out, i) {
      out = ""
      while ((i = index(s, k)) > 0) { out = out substr(s, 1, i - 1) v; s = substr(s, i + length(k)) }
      return out s
    }
    NR == FNR { key[++n] = "{{" $1 "}}"; val[n] = substr($0, length($1) + 2); next }
    { for (j = 1; j <= n; j++) $0 = repl($0, key[j], val[j]); print }
  ' "$MAP" "$1"
}

# emit SOURCE DEST : crée DEST depuis SOURCE (placeholders remplis) s'il n'existe pas.
emit() {
  if [ -e "$DIR/$2" ] || [ -L "$DIR/$2" ]; then
    echo "= existe déjà : $2"; SKIPPED=$((SKIPPED + 1)); return 0
  fi
  [ -n "$1" ] || { echo "! aucun gabarit pour $2 (ignoré)"; return 0; }
  if [ "$DRY_RUN" -eq 1 ]; then echo "+ créerait : $2"; CREATED=$((CREATED + 1)); return 0; fi
  mkdir -p "$(dirname "$DIR/$2")"
  fill "$1" > "$DIR/$2"
  case "$2" in *.sh) chmod +x "$DIR/$2" ;; esac
  echo "+ créé : $2"; CREATED=$((CREATED + 1))
}

# make_dir CHEMIN : crée un dossier vide versionnable (.gitkeep) s'il n'existe pas.
make_dir() {
  if [ -d "$DIR/$1" ]; then SKIPPED=$((SKIPPED + 1)); return 0; fi
  if [ "$DRY_RUN" -eq 1 ]; then echo "+ créerait : $1/"; CREATED=$((CREATED + 1)); return 0; fi
  mkdir -p "$DIR/$1" && : > "$DIR/$1/.gitkeep"
  echo "+ créé : $1/"; CREATED=$((CREATED + 1))
}

# check_exempt : quitte (code 3) si le projet est exempté du cadre (décision A2).
check_exempt() {
  if [ -f "$DIR/.agent-brain/exempt" ]; then
    echo "• Projet exempté (.agent-brain/exempt) : rien à faire."; exit 3
  fi
  abs=$(cd "$DIR" 2>/dev/null && pwd || echo "$DIR")
  case "$abs" in
    *[Uu][Ll][Bb]*|*/cours/*|*/tp/*|*/scratch/*|*/tmp-*)
      echo "• Chemin typique d'un projet exempté (cours, script jetable) : $abs"
      echo "  Demander à l'utilisateur ; s'il confirme l'exemption : mkdir -p .agent-brain && touch .agent-brain/exempt"
      [ "$MODE" = "apply" ] || exit 3 ;;
  esac
}

# is_existing_project : vrai si le dossier contient autre chose que .git / .agent-brain.
is_existing_project() {
  [ -d "$DIR" ] || return 1
  [ -n "$(ls -A "$DIR" 2>/dev/null | grep -v -e '^\.git$' -e '^\.agent-brain$' || true)" ]
}

# expect CHEMIN LIBELLÉ : en mode audit, signale si CHEMIN manque.
expect() {
  if [ -e "$DIR/$1" ]; then echo "- [x] $2 (\`$1\`)"
  else echo "- [ ] $2 (\`$1\` manquant)"; MISSING=$((MISSING + 1)); fi
}

# audit : liste les écarts d'un projet existant avec le cadre, sans rien écrire (décision A1).
audit() {
  echo "## Migration proposée : $(basename "$(cd "$DIR" && pwd)")"
  echo
  expect AGENTS.md "Charte projet"; expect CLAUDE.md "Lien CLAUDE.md → AGENTS.md"
  expect README.md "README"; expect LICENSE "Licence"; expect CHANGELOG.md "CHANGELOG"
  expect CONTRIBUTING.md "CONTRIBUTING"; expect docs/plan/a-faire.md "Plan multi-agents"
  expect docs/plan/phases.md "Phases"; expect docs/adr "Dossier d'ADR"
  expect scripts/check.sh "Commande de vérification locale"; expect .github/workflows "CI minimale"
  expect src/modules "Découpage en modules verticaux"
  for f in task_plan.md findings.md progress.md; do
    [ -e "$DIR/$f" ] && echo "- [ ] \`$f\` à la racine : migrer vers \`docs/plan/\` (décision B4)"
  done
  echo
  echo "Écarts : $MISSING. Rien n'a été modifié. Après accord : relancer avec --apply --stack <stack>."
}

# install_check : installe le point d'entrée de vérification et le script propre à la stack.
install_check() {
  emit "$(template_path check/check.sh)" scripts/check.sh
  case "$STACK" in
    tauri) for s in rust ts-react tauri; do emit "$(template_path "check/$s.sh")" "scripts/check-$s.sh"; done ;;
    *) emit "$(template_path "check/$STACK.sh")" "scripts/check-$STACK.sh" ;;
  esac
}

# install_tree : crée l'arborescence modules/MVC (fichier .txt de chemins ou dossier à copier).
install_tree() {
  src=$(template_path "arborescence/$STACK")
  [ -z "$src" ] && src=$(template_path "arborescence/$STACK.txt")
  if [ -d "$src" ]; then
    (cd "$src" && find . -type f) | while IFS= read -r f; do emit "$src/$f" "${f#./}"; done
  elif [ -f "$src" ]; then
    # Fichier temporaire plutôt qu'un tube : les compteurs restent dans le shell courant.
    fill "$src" | grep -v -e '^#' -e '^[[:space:]]*$' > "$MAP.tree" || true
    while IFS= read -r p; do
      case "$p" in */) make_dir "${p%/}" ;; *) make_dir "$(dirname "$p")" ;; esac
    done < "$MAP.tree"
  fi
}

# install_license : choisit le texte de licence (MIT par défaut, sinon --license-file).
install_license() {
  if [ -n "$LICENSE_FILE" ]; then emit "$LICENSE_FILE" LICENSE
  elif [ "$LICENSE_ID" = "MIT" ]; then emit "$(template_path LICENSE.MIT)" LICENSE
  fi
}

# validate_license : refuse avant toute écriture une licence non-MIT sans texte fourni.
validate_license() {
  [ "$LICENSE_ID" = "MIT" ] || [ -n "$LICENSE_FILE" ] && return 0
  die "licence $LICENSE_ID : fournir le texte officiel via --license-file (ex. gh api licenses/apache-2.0 --jq .body > licence.txt)"
}

# link_claude : crée le lien CLAUDE.md → AGENTS.md (copie si les liens symboliques sont indisponibles).
link_claude() {
  if [ -e "$DIR/CLAUDE.md" ] || [ -L "$DIR/CLAUDE.md" ]; then echo "= existe déjà : CLAUDE.md"; return 0; fi
  if [ "$DRY_RUN" -eq 1 ]; then echo "+ créerait : CLAUDE.md -> AGENTS.md"; return 0; fi
  (cd "$DIR" && ln -s AGENTS.md CLAUDE.md 2>/dev/null) || cp "$DIR/AGENTS.md" "$DIR/CLAUDE.md"
  echo "+ créé : CLAUDE.md -> AGENTS.md"
}

# bootstrap : crée tout ce qui manque pour un projet conforme.
bootstrap() {
  [ "$DRY_RUN" -eq 1 ] || mkdir -p "$DIR"
  emit "$(template_path AGENTS.md.template)" AGENTS.md
  link_claude
  emit "$(template_path README.md.template)" README.md
  install_license
  emit "$(template_path CHANGELOG.md.template)" CHANGELOG.md
  emit "$(template_path CONTRIBUTING.md.template)" CONTRIBUTING.md
  emit "$(template_path editorconfig)" .editorconfig
  emit "$(template_path env.example)" .env.example
  emit "$(template_path github/pull_request_template.md)" .github/pull_request_template.md
  emit "$(template_path github/SECURITY.md)" SECURITY.md
  for f in README.md a-faire.md fait.md progression.md constats.md phases.md; do
    emit "$(template_path "plan/$f")" "docs/plan/$f"
  done
  make_dir docs/adr
  install_check
  emit "$(template_path "ci/$STACK.yml")" ".github/workflows/ci-$STACK.yml"
  install_tree
  if [ "$DRY_RUN" -eq 0 ] && [ ! -d "$DIR/.git" ]; then git -C "$DIR" init -q && echo "+ dépôt git initialisé"; fi
}

# report_placeholders : liste les placeholders {{...}} restant à remplir à la main.
report_placeholders() {
  [ "$DRY_RUN" -eq 1 ] && return 0
  left=$(cd "$DIR" && grep -rlE '\{\{[A-Z_0-9]+\}\}' --exclude-dir=.git . 2>/dev/null || true)
  [ -z "$left" ] && return 0
  echo "À compléter (placeholders restants) :"
  for f in $left; do echo "  ${f#./} : $(grep -oE '\{\{[A-Z_0-9]+\}\}' "$DIR/$f" | sort -u | tr '\n' ' ')"; done
}

main() {
  parse_args "$@"
  check_exempt
  if [ "$MODE" = "migrate" ] || { [ "$MODE" = "auto" ] && is_existing_project; }; then
    audit; [ "$MODE" = "migrate" ] && exit 0; exit 3
  fi
  [ -n "$STACK" ] || die "--stack requis ($KNOWN_STACKS)"
  stack_values "$STACK" || die "stack inconnue : $STACK ($KNOWN_STACKS)"
  validate_license
  [ -n "$NAME" ] || NAME=$(basename "$(cd "$DIR" 2>/dev/null && pwd || echo "$DIR")")
  _profile="${BRAIN_PROFILE:-${XDG_CONFIG_HOME:-$HOME/.config}/agent-brain/profile.conf}"
  _bconf="$AGENTS_HOME/brain.conf"
  [ -n "$AUTHOR" ] || AUTHOR=$(git config user.name 2>/dev/null || read_conf "$_bconf" AUTHOR_NAME || echo "{{AUTEUR}}")
  [ -n "$GITHUB_USER" ] || GITHUB_USER=$(read_conf "$_profile" GITHUB_USER || read_conf "$_bconf" GITHUB_USER || echo "{{GITHUB_USER}}")
  # Jamais d'attribution à une IA (décision H3) : un auteur « agent » reste à compléter.
  case "$AUTHOR" in *[Cc]laude*|*[Cc]odex*|*[Aa]nthropic*|*[Oo]pen[Aa][Ii]*|*[Bb]ot*)
    echo "! auteur git « $AUTHOR » refusé pour le copyright : passer --author"; AUTHOR="{{AUTEUR}}" ;;
  esac
  MAP=$(mktemp); trap 'rm -f "$MAP" "$MAP.tree"' EXIT
  write_map
  bootstrap
  echo "Bilan : $CREATED créé(s), $SKIPPED déjà présent(s)."
  report_placeholders
}

main "$@"
