#!/bin/sh
# Vérification locale TypeScript/React : typecheck, lint, tests, build.
# Choisit pnpm si un pnpm-lock.yaml existe, npm sinon.
set -eu
pm=npm
[ -f pnpm-lock.yaml ] && pm=pnpm
# run_script NOM : lance le script npm NOM s'il est déclaré dans package.json.
run_script() {
  if grep -q "\"$1\"[[:space:]]*:" package.json; then
    echo "→ $pm run $1"
    "$pm" run "$1"
  else
    echo "✗ script \"$1\" absent de package.json" >&2
    exit 1
  fi
}
run_script typecheck
run_script lint
run_script test
run_script build
