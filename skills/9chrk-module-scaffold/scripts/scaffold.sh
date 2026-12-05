#!/bin/sh
# Crée un module vertical MVC conforme (model / controller / view / tests / index public).
# Langages : rust, ts (TypeScript + React), python. Idempotent : n'écrase jamais un fichier.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ASSETS="$(dirname "$SCRIPT_DIR")/assets"
LANG_ID="" NAME="" ROOT="" DRY_RUN=0

# usage : affiche l'aide.
usage() {
  cat <<'EOF'
Usage : scaffold.sh --lang rust|ts|python --name NOM [--root DOSSIER] [--dry-run]

  --name NOM     nom de la fonctionnalité, en anglais (ex. booking, time-slot)
  --root DIR     dossier des modules (défaut : src/modules ; Python : src/<paquet>/modules détecté ;
                 Tauri : src-tauri/src/modules pour rust)
  --dry-run      affiche les fichiers qui seraient créés
EOF
}

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# to_snake NOM : time-slot → time_slot.
to_snake() { printf '%s' "$1" | tr 'A-Z-' 'a-z_'; }
# to_kebab NOM : time_slot → time-slot.
to_kebab() { printf '%s' "$1" | tr 'A-Z_' 'a-z-'; }
# to_pascal NOM : time-slot → TimeSlot.
to_pascal() {
  printf '%s' "$1" | tr '_' '-' | awk -F- '{ for (i = 1; i <= NF; i++) printf "%s%s", toupper(substr($i,1,1)), substr($i,2) }'
}

# default_root : choisit le dossier des modules selon le langage et l'arborescence existante.
default_root() {
  case "$LANG_ID" in
    rust) if [ -d src-tauri/src ]; then echo src-tauri/src/modules; else echo src/modules; fi ;;
    ts) echo src/modules ;;
    python)
      found=$(ls -d src/*/modules 2>/dev/null | head -1 || true)
      [ -n "$found" ] || found=$(ls -d src/*/ 2>/dev/null | grep -v '__pycache__' | head -1 | sed 's#/$#/modules#' || true)
      echo "${found:-src/modules}" ;;
  esac
}

# substitute : remplace les marqueurs __SNAKE__, __KEBAB__, __PASCAL__ sur l'entrée standard.
substitute() { sed -e "s/__SNAKE__/$SNAKE/g" -e "s/__KEBAB__/$KEBAB/g" -e "s/__PASCAL__/$PASCAL/g"; }

# copy_tree : copie le squelette du langage dans ROOT, noms et contenus substitués.
copy_tree() {
  src="$ASSETS/$LANG_ID"
  created=0
  for f in $(cd "$src" && find . -type f | sort); do
    dest="$ROOT/$(printf '%s' "${f#./}" | substitute)"
    if [ -e "$dest" ]; then echo "= existe déjà : $dest"; continue; fi
    created=$((created + 1))
    if [ "$DRY_RUN" -eq 1 ]; then echo "+ créerait : $dest"; continue; fi
    mkdir -p "$(dirname "$dest")"
    substitute < "$src/$f" > "$dest"
    echo "+ créé : $dest"
  done
  [ "$created" -gt 0 ] || echo "Rien à créer : le module existe déjà."
}

# register_rust : déclare le module dans ROOT/mod.rs (créé si absent).
register_rust() {
  index="$ROOT/mod.rs"
  line="pub mod $SNAKE;"
  if [ -f "$index" ] && grep -qxF "$line" "$index"; then return 0; fi
  if [ "$DRY_RUN" -eq 1 ]; then echo "+ ajouterait « $line » à $index"; return 0; fi
  [ -f "$index" ] || printf '//! Modules fonctionnels (un module = une fonctionnalité).\n\n' > "$index"
  # Déclarations « pub mod » triées, comme le ferait rustfmt.
  { grep -v '^pub mod ' "$index" || true; { grep '^pub mod ' "$index" || true; echo "$line"; } | sort; } > "$index.tmp"
  mv "$index.tmp" "$index"
  echo "+ $index : $line"
  echo "  (vérifier que la racine de la crate déclare « mod modules; »)"
}

# register_python : crée les __init__.py manquants jusqu'au dossier des modules.
register_python() {
  [ "$DRY_RUN" -eq 1 ] && return 0
  [ -f "$ROOT/__init__.py" ] || { printf '"""Modules fonctionnels (un module = une fonctionnalité)."""\n' > "$ROOT/__init__.py"; echo "+ créé : $ROOT/__init__.py"; }
}

main() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --lang) LANG_ID="$2"; shift ;;
      --name) NAME="$2"; shift ;;
      --root) ROOT="$2"; shift ;;
      --dry-run) DRY_RUN=1 ;;
      -h|--help) usage; exit 0 ;;
      *) die "argument inconnu : $1 (voir --help)" ;;
    esac
    shift
  done
  case "$LANG_ID" in rust|ts|python) ;; *) die "--lang rust|ts|python requis" ;; esac
  printf '%s' "$NAME" | grep -Eq '^[A-Za-z][A-Za-z0-9_-]*$' || die "--name invalide (anglais, lettres/chiffres/-/_) : « $NAME »"
  [ -f .agent-brain/exempt ] && echo "• Projet exempté : architecture libre, rien n'est imposé." && exit 0
  SNAKE=$(to_snake "$NAME"); KEBAB=$(to_kebab "$NAME"); PASCAL=$(to_pascal "$NAME")
  [ -n "$ROOT" ] || ROOT=$(default_root)
  echo "Module « $NAME » ($LANG_ID) dans $ROOT/"
  copy_tree
  case "$LANG_ID" in rust) register_rust ;; python) register_python ;; esac
  echo "→ Ajouter « $PASCAL » au diagramme d'architecture du README (🧬, flowchart Mermaid)."
}

main "$@"
