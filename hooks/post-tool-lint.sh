#!/bin/sh
# Hook PostToolUse (Write/Edit/MultiEdit/apply_patch) — AVERTISSEMENT. Lint / typecheck
# rapide du seul fichier touché (ruff, shellcheck, eslint local, cargo check, go vet)
# et renvoi des erreurs à l'agent pour qu'il corrige tout de suite. Outil absent = ignoré.
. "$(dirname "$0")/lib/common.sh"
ab_init post-tool-lint "$@"
ab_guard_start workflow

TIMEOUT=$(ab_conf LINT_TIMEOUT 60)

# nearest : dossier le plus proche (en remontant) qui contient le fichier $2.
nearest() {
  _n_d=$(dirname "$1")
  while [ "$_n_d" != / ] && [ "$_n_d" != . ]; do
    [ -e "$_n_d/$2" ] && { echo "$_n_d"; return 0; }
    [ "$_n_d" = "$AB_PROJECT" ] && return 1
    _n_d=$(dirname "$_n_d")
  done
  return 1
}

# lint_file : lance l'outil du langage et affiche ses erreurs (sortie vide = propre).
lint_file() {
  case "$(ab_ext "$1")" in
    py)
      command -v ruff >/dev/null 2>&1 && ab_timeout "$TIMEOUT" ruff check --quiet --output-format concise "$1" ;;
    sh | bash)
      command -v shellcheck >/dev/null 2>&1 && ab_timeout "$TIMEOUT" shellcheck -f gcc -S warning "$1" ;;
    js | jsx | ts | tsx | mjs | cjs | vue | svelte)
      [ -x "$AB_PROJECT/node_modules/.bin/eslint" ] &&
        (cd "$AB_PROJECT" && ab_timeout "$TIMEOUT" ./node_modules/.bin/eslint --format unix "$1") ;;
    rs)
      [ "$(ab_conf LINT_CARGO_CHECK 1)" = 1 ] && command -v cargo >/dev/null 2>&1 &&
        _lf_d=$(nearest "$1" Cargo.toml) &&
        (cd "$_lf_d" && ab_timeout "$TIMEOUT" cargo check --quiet --message-format short 2>&1 | grep -E '^(error|warning)|: (error|warning)') ;;
    go)
      command -v go >/dev/null 2>&1 && (cd "$(dirname "$1")" && ab_timeout "$TIMEOUT" go vet . 2>&1) ;;
  esac
}

REPORT=$(ab_tool_files | while IFS= read -r f; do
  [ -f "$f" ] || continue
  _out=$(lint_file "$f" 2>&1)
  [ -z "$_out" ] || printf '%s\n' "$_out"
done | head -n "$(ab_conf LINT_OUTPUT_LINES 30)")
[ -n "$REPORT" ] || exit 0
ab_warn "le lint / typecheck du fichier signale des problèmes, corrige-les maintenant :
$REPORT"
exit 0
