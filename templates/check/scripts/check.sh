#!/bin/sh
# Vérification locale unique, sans just ni make → à copier en scripts/check.sh (chmod +x).
# Détecte les stacks présentes à la racine et dans back/, front/, src-tauri/, puis enchaîne
# format, lint, typecheck, tests (couverture) et build. S’arrête à la première erreur.
#
# Placeholders :
#   {{CRATE_MOTEUR}}  Crate du moteur Rust (couverture ≥ 90 %), laisser vide pour ignorer
#   {{PAQUET}}        Paquet Python sous src/ (couverture de src/{{PAQUET}}/modules ≥ 90 %)
#
# Usage : sh scripts/check.sh            # tout
#         sh scripts/check.sh --fast     # sans couverture ni build (boucle de dev)

set -eu

FAST=0
[ "${1:-}" = "--fast" ] && FAST=1
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
RUST_ENGINE_CRATE="{{CRATE_MOTEUR}}"
PY_PACKAGE="{{PAQUET}}"

# Affiche une étape puis l’exécute ; `set -e` interrompt le script en cas d’échec.
step() {
  printf '\n▶ %s\n' "$*"
  "$@"
}

# Vérifie un projet Rust situé dans le dossier $1.
check_rust() {
  cd "$1"
  step cargo fmt --all -- --check
  step cargo clippy --workspace --all-targets --all-features -- -D warnings
  step cargo test --workspace --all-features
  if [ "$FAST" -eq 0 ]; then
    if [ -n "$RUST_ENGINE_CRATE" ] && command -v cargo-llvm-cov >/dev/null 2>&1; then
      step cargo llvm-cov --package "$RUST_ENGINE_CRATE" --fail-under-lines 90
    fi
    step cargo build --workspace --release
  fi
}

# Vérifie un projet TypeScript / React (pnpm) situé dans le dossier $1.
check_ts() {
  cd "$1"
  step pnpm install --frozen-lockfile
  step pnpm exec prettier --check .
  step pnpm exec eslint . --max-warnings 0
  step pnpm exec tsc --noEmit
  if [ "$FAST" -eq 0 ]; then
    step pnpm exec vitest run --coverage
    step pnpm run build
  else
    step pnpm exec vitest run
  fi
}

# Vérifie un projet Python (venv + pip) situé dans le dossier $1.
check_python() {
  cd "$1"
  py=.venv/bin/python
  if [ ! -x "$py" ]; then
    step python3 -m venv .venv
    step "$py" -m pip install -e ".[dev]"
  fi
  step "$py" -m ruff format --check .
  step "$py" -m ruff check .
  step "$py" -m mypy --strict src
  if [ "$FAST" -eq 0 ]; then
    step "$py" -m pytest --cov="src/$PY_PACKAGE/modules" --cov-fail-under=90
  else
    step "$py" -m pytest -q
  fi
}

found=0
for dir in "$ROOT" "$ROOT/back" "$ROOT/front" "$ROOT/src-tauri"; do
  [ -d "$dir" ] || continue
  if [ -f "$dir/Cargo.toml" ]; then found=1; (check_rust "$dir"); fi
  if [ -f "$dir/package.json" ]; then found=1; (check_ts "$dir"); fi
  if [ -f "$dir/pyproject.toml" ]; then found=1; (check_python "$dir"); fi
done

if [ "$found" -eq 0 ]; then
  echo "check.sh : aucune stack détectée (Cargo.toml, package.json, pyproject.toml)." >&2
  exit 1
fi
printf '\n✔ Vérification complète réussie.\n'
