#!/bin/sh
# Vérification locale Tauri : back-end Rust (src-tauri/) puis front TypeScript.
set -eu
here=$(dirname "$0")
RUST_MANIFEST=src-tauri/Cargo.toml sh "$here/check-rust.sh"
sh "$here/check-ts-react.sh"
