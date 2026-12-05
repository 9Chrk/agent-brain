#!/bin/sh
# Hook PostToolUse (Write/Edit/MultiEdit/apply_patch) — confort, jamais bloquant.
# Formate le fichier touché avec l'outil du langage s'il est installé : ruff (Python),
# rustfmt (Rust, édition lue dans Cargo.toml), gofmt (Go), shfmt (sh) et prettier
# (JS/TS, JSON, CSS, Markdown, YAML, HTML, Vue, Svelte).
. "$(dirname "$0")/lib/common.sh"
ab_init post-tool-format "$@"
ab_guard_start workflow

# rust_edition : édition Rust du Cargo.toml le plus proche (2021 par défaut).
rust_edition() {
  _re_d=$(dirname "$1")
  while [ "$_re_d" != / ] && [ "$_re_d" != . ]; do
    if [ -f "$_re_d/Cargo.toml" ]; then
      _re=$(sed -n -E 's/^[[:space:]]*edition[[:space:]]*=[[:space:]]*"([0-9]+)".*/\1/p' "$_re_d/Cargo.toml" | head -n 1)
      [ -n "$_re" ] && { echo "$_re"; return; }
    fi
    _re_d=$(dirname "$_re_d")
  done
  echo 2021
}

# prettier_bin : prettier local au projet en priorité, sinon global.
prettier_bin() {
  [ -x "$AB_PROJECT/node_modules/.bin/prettier" ] && { echo "$AB_PROJECT/node_modules/.bin/prettier"; return; }
  command -v prettier 2>/dev/null
}

# format_file : applique le formateur adapté à l'extension du fichier.
format_file() {
  case "$(ab_ext "$1")" in
    py)
      command -v ruff >/dev/null 2>&1 && ruff check --fix --quiet "$1" && ruff format --quiet "$1" ;;
    rs)
      command -v rustfmt >/dev/null 2>&1 && rustfmt --edition "$(rust_edition "$1")" "$1" ;;
    go)
      command -v gofmt >/dev/null 2>&1 && gofmt -w "$1" ;;
    sh | bash)
      if command -v shfmt >/dev/null 2>&1; then
        # Sans .editorconfig, on garde le style du dépôt : deux espaces, case indenté.
        if [ -f "$AB_PROJECT/.editorconfig" ]; then shfmt -w "$1"; else shfmt -i 2 -ci -w "$1"; fi
      fi ;;
    js | jsx | ts | tsx | mjs | cjs | json | css | scss | less | md | yaml | yml | html | vue | svelte)
      _ff_p=$(prettier_bin)
      [ -n "$_ff_p" ] && "$_ff_p" --write --log-level silent "$1" ;;
  esac
}

ab_tool_files | while IFS= read -r f; do
  [ -f "$f" ] && format_file "$f" >/dev/null 2>&1
done
exit 0
