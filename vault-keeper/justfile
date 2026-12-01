# Vault Keeper — tâches. `just --list` pour tout voir.
set shell := ["bash", "-euo", "pipefail", "-c"]

ui := "app/ui"

# Vérifie toolchain + dépendances système, installe les dépendances UI.
setup:
    ./scripts/check-toolchain.sh
    rustup show active-toolchain
    npm --prefix {{ui}} ci --include=dev --prefer-offline
    @if [[ "$(uname -s)" == Linux ]]; then echo "Linux : sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev (voir INSTALL.md)"; fi

# App en mode développement (fenêtre Tauri + rechargement à chaud).
dev:
    cd app/src-tauri && ../ui/node_modules/.bin/tauri dev

# UI seule dans un navigateur, avec backend simulé (aucune donnée réelle).
ui:
    npm --prefix {{ui}} run dev

# Toute la batterie : Rust (unitaires, sécurité, bout en bout, zéro réseau) + UI.
test:
    mkdir -p {{ui}}/dist
    cargo test --workspace
    npm --prefix {{ui}} test
    npm --prefix {{ui}} run typecheck

# Lints + garde-fous de frontières.
lint:
    mkdir -p {{ui}}/dist
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    ./scripts/check-boundaries.sh

# Audit supply-chain (nécessite le réseau pour la base d'avis).
audit:
    cargo deny check
    cargo audit
    npm --prefix {{ui}} audit --audit-level=low

# Régénère les types TypeScript depuis Rust (ts-rs). Ne jamais éditer app/ui/src/ipc/generated à la main.
gen-bindings:
    rm -rf {{ui}}/src/ipc/generated
    cargo test -q -p vk-types -p vk-engine --features ts export_bindings
    perl -pi -e 's/\bbigint\b/number/g' {{ui}}/src/ipc/generated/*.ts

# Archive les symboles (.dSYM / .dwp / .pdb) et écrit l'identité du build (target/release/build-id.txt).
build-id:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    mkdir -p target/release/symbols
    version=$(awk '/^\[workspace\.package\]/{s=1;next} /^\[/{s=0} s && /^[[:space:]]*version[[:space:]]*=/{sub(/#.*/,""); sub(/.*=[[:space:]]*"/,""); sub(/".*/,""); print; exit}' Cargo.toml)
    git_rev=$(git rev-parse HEAD 2>/dev/null || echo "unknown")
    host_target=$(rustc -vV | awk '/^host:/ { print $2 }')
    built_at=$(date -u +"%Y-%m-%dT%H:%M:%SZ")
    out="target/release/build-id.txt"
    {
      echo "version=${version:-unknown}"
      echo "git_rev=${git_rev}"
      echo "target=${host_target:-unknown}"
      echo "built_at=${built_at}"
    } > "$out"
    for sym in target/release/*.dSYM target/*/release/*.dSYM target/release/*.dwp target/release/*.pdb; do
      [ -e "$sym" ] || continue
      name=$(basename "$sym")
      rm -rf "target/release/symbols/$name"
      cp -R "$sym" "target/release/symbols/$name"
      echo "symbol_archived=target/release/symbols/$name" >> "$out"
    done
    if command -v dwarfdump >/dev/null 2>&1; then
      for item in target/release/vk target/release/vault-keeper target/release/symbols/*.dSYM target/release/bundle/macos/*.app/Contents/MacOS/*; do
        [ -e "$item" ] || continue
        dwarfdump --uuid "$item" 2>/dev/null >> "$out" || true
      done
    elif command -v readelf >/dev/null 2>&1; then
      for bin in target/release/vk target/release/vault-keeper; do
        [ -f "$bin" ] || continue
        bid=$(readelf -n "$bin" 2>/dev/null | awk '/Build ID:/ { print $3; exit }' || true)
        [ -n "$bid" ] && echo "build_id(${bin})=${bid}" >> "$out"
      done
    fi
    echo "identité de build : $out"

# Installeur pour l'OS courant (.dmg/.app, .msi, .AppImage/.deb/.rpm).
build: setup
    cd app/src-tauri && ../ui/node_modules/.bin/tauri build
    {{just_executable()}} build-id

# CLI headless `vk` en release.
cli:
    cargo build --release -p vk-cli
    {{just_executable()}} build-id
    @echo "binaire : target/release/vk"

# Diagnostic de l'installation (profil, coffres, trousseau, fournisseurs, outils).
doctor:
    cargo run -q -p vk-cli -- doctor

# CI locale complète.
ci: lint test gen-bindings
    test -z "$(git status --porcelain -- {{ui}}/src/ipc/generated)"
    cargo deny check bans licenses sources

