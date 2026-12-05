# Données par stack pour bootstrap.sh (POSIX sh, sourcé).
# Chaque stack définit les valeurs qui remplissent les placeholders {{...}}
# des gabarits (AGENTS.md, README, CONTRIBUTING).

# Liste des stacks connues (utilisée pour valider --stack).
KNOWN_STACKS="rust ts-react python tauri"

# stack_values STACK : définit les variables S_* pour la stack donnée.
# Retourne 1 si la stack est inconnue.
stack_values() {
  case "$1" in
    rust)
      S_LANG="Rust (édition 2021, toolchain stable)"
      S_INSTALL="cargo build"
      S_TEST="cargo test"
      S_BUILD="cargo build --release"
      S_LINT="cargo clippy --all-targets -- -D warnings"
      S_RULES="rustfmt + clippy en \`-D warnings\` ; aucun \`unwrap()\` hors tests"
      ;;
    ts-react)
      S_LANG="TypeScript (strict) + React + Tailwind CSS + shadcn/ui"
      S_INSTALL="npm install"
      S_TEST="npm test"
      S_BUILD="npm run build"
      S_LINT="npm run lint"
      S_RULES="TypeScript \`strict\`, ESLint sans avertissement, aucune valeur Tailwind arbitraire"
      ;;
    python)
      S_LANG="Python 3.11+"
      S_INSTALL="python -m pip install -e '.[dev]'"
      S_TEST="python -m pytest"
      S_BUILD="python -m build"
      S_LINT="python -m ruff check ."
      S_RULES="annotations de type partout, ruff sans avertissement"
      ;;
    tauri)
      S_LANG="Tauri 2 : back-end Rust (src-tauri/) + front React/TypeScript (src/)"
      S_INSTALL="npm install && cargo build --manifest-path src-tauri/Cargo.toml"
      S_TEST="npm test && cargo test --manifest-path src-tauri/Cargo.toml"
      S_BUILD="npm run tauri build"
      S_LINT="npm run lint && cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings"
      S_RULES="clippy en \`-D warnings\` côté Rust, TypeScript \`strict\` côté front"
      ;;
    *) return 1 ;;
  esac
  return 0
}
