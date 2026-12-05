#!/bin/sh
# Crée le squelette d'une skill maison skills/9chrk-<nom>/ (SKILL.md, scripts/, references/).
# Usage : new-skill.sh NOM "À utiliser quand …" [--dir DOSSIER_SKILLS] [--dry-run]
set -eu

SKILLS_DIR="${AGENTS_HOME:-$HOME/.agents}/skills"
NAME="" DESC="" DRY_RUN=0

# die MESSAGE : affiche une erreur et quitte.
die() { echo "✗ $*" >&2; exit 1; }

# parse_args ARGS... : lit le nom, la description et les options.
parse_args() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --dir) SKILLS_DIR="$2"; shift ;;
      --dry-run) DRY_RUN=1 ;;
      -h|--help) sed -n '2,3p' "$0"; exit 0 ;;
      *) if [ -z "$NAME" ]; then NAME="$1"; else DESC="$1"; fi ;;
    esac
    shift
  done
}

# validate : nom en kebab-case (préfixe 9chrk- ajouté), description qui dit QUAND déclencher.
validate() {
  NAME=${NAME#9chrk-}
  printf '%s' "$NAME" | grep -Eq '^[a-z0-9]+(-[a-z0-9]+)*$' || die "nom invalide « $NAME » (kebab-case, minuscules)"
  case "$DESC" in "À utiliser quand"*|"À utiliser dès que"*|"À utiliser avant"*|"À utiliser après"*) ;;
    *) die "la description doit commencer par « À utiliser quand… » et décrire les déclencheurs, pas la procédure" ;;
  esac
  [ "$(printf '%s' "$DESC" | wc -c)" -le 1024 ] || die "description > 1024 caractères"
  [ ! -e "$SKILLS_DIR/9chrk-$NAME" ] || die "skills/9chrk-$NAME existe déjà : l'améliorer plutôt qu'en créer une autre"
}

# write_skill : crée les fichiers du squelette.
write_skill() {
  dir="$SKILLS_DIR/9chrk-$NAME"
  if [ "$DRY_RUN" -eq 1 ]; then echo "+ créerait : $dir/{SKILL.md,scripts/,references/}"; return 0; fi
  mkdir -p "$dir/scripts" "$dir/references"
  cat > "$dir/SKILL.md" <<SKILL
---
name: 9chrk-$NAME
description: $DESC
---

# 9chrk-$NAME

Une phrase : le problème récurrent que cette skill règle et le résultat attendu.

## Procédure
1. …
2. Étape mécanique → script : \`sh "\${AGENTS_HOME:-\$HOME/.agents}/skills/9chrk-$NAME/scripts/…"\`
3. …

## Règles
- …

## Critères de sortie
- [ ] …

## Exemples
✅ …
❌ …
SKILL
  : > "$dir/scripts/.gitkeep"
  : > "$dir/references/.gitkeep"
  echo "+ créé : $dir/SKILL.md (+ scripts/, references/)"
}

parse_args "$@"
[ -n "$NAME" ] && [ -n "$DESC" ] || die "usage : new-skill.sh NOM \"À utiliser quand …\""
validate
write_skill
