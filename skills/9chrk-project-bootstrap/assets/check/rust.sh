#!/bin/sh
# Vérification locale Rust : formatage, lint strict, tests.
# Lancé par scripts/check.sh ; s'arrête à la première erreur.
set -eu
manifest="${RUST_MANIFEST:-Cargo.toml}"
echo "→ cargo fmt"
cargo fmt --manifest-path "$manifest" --all -- --check
echo "→ cargo clippy"
cargo clippy --manifest-path "$manifest" --all-targets -- -D warnings
echo "→ cargo test"
cargo test --manifest-path "$manifest"
