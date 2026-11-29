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

# Installeur pour l'OS courant (.dmg/.app, .msi, .AppImage/.deb/.rpm).
build: setup
    cd app/src-tauri && ../ui/node_modules/.bin/tauri build

# CLI headless `vk` en release.
cli:
    cargo build --release -p vk-cli
    @echo "binaire : target/release/vk"

# Diagnostic de l'installation (profil, coffres, trousseau, fournisseurs, outils).
doctor:
    cargo run -q -p vk-cli -- doctor

# CI locale complète.
ci: lint test gen-bindings
    test -z "$(git status --porcelain -- {{ui}}/src/ipc/generated)"
    cargo deny check bans licenses sources

