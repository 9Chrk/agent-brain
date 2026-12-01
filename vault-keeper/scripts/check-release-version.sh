#!/usr/bin/env bash
# VK-63 : vérifie que le tag de release (`vk-vX.Y.Z`) correspond exactement aux
# versions déclarées dans `vault-keeper/Cargo.toml` et `vault-keeper/app/src-tauri/tauri.conf.json`.
set -euo pipefail

tag="${1:-}"
if [ -z "$tag" ]; then
  echo "✗ usage : $0 <tag>  (attendu : vk-vX.Y.Z)" >&2
  exit 1
fi

if [[ ! "$tag" =~ ^vk-v([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
  echo "✗ tag invalide : '$tag' (format attendu : vk-vX.Y.Z)" >&2
  exit 1
fi
tag_version="${BASH_REMATCH[1]}"

vk_root="$(cd "$(dirname "$0")/.." && pwd)"
cargo_toml="$vk_root/Cargo.toml"
tauri_conf="$vk_root/app/src-tauri/tauri.conf.json"

if [ ! -f "$cargo_toml" ]; then
  echo "✗ fichier introuvable : $cargo_toml" >&2
  exit 1
fi
if [ ! -f "$tauri_conf" ]; then
  echo "✗ fichier introuvable : $tauri_conf" >&2
  exit 1
fi

cargo_version=$(awk '
  /^\[workspace\.package\][[:space:]]*(#.*)?$/ { in_pkg=1; next }
  /^\[/ { in_pkg=0 }
  in_pkg {
    sub(/#.*/, "")
    if ($0 ~ /^[[:space:]]*version[[:space:]]*=/) {
      sub(/^[[:space:]]*version[[:space:]]*=[[:space:]]*"/, "")
      sub(/".*$/, "")
      print
      exit
    }
  }
' "$cargo_toml")

if [ -z "$cargo_version" ]; then
  echo "✗ impossible d'extraire [workspace.package].version depuis $cargo_toml" >&2
  exit 1
fi

if command -v jq >/dev/null 2>&1; then
  tauri_version=$(jq -r '.version // empty' "$tauri_conf")
elif command -v python3 >/dev/null 2>&1; then
  tauri_version=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1])).get("version", ""))' "$tauri_conf")
else
  tauri_version=$(awk '
    /"version"[[:space:]]*:/ {
      sub(/^.*"version"[[:space:]]*:[[:space:]]*"/, "")
      sub(/".*$/, "")
      print
      exit
    }
  ' "$tauri_conf")
fi

if [ -z "$tauri_version" ]; then
  echo "✗ impossible d'extraire .version depuis $tauri_conf" >&2
  exit 1
fi

if [ "$tag_version" != "$cargo_version" ] || [ "$tag_version" != "$tauri_version" ] || [ "$cargo_version" != "$tauri_version" ]; then
  echo "✗ incohérence de version :" >&2
  echo "    tag             : $tag (version $tag_version)" >&2
  echo "    Cargo.toml      : $cargo_version" >&2
  echo "    tauri.conf.json : $tauri_version" >&2
  exit 1
fi

echo "✓ versions alignées : tag=$tag Cargo.toml=$cargo_version tauri.conf.json=$tauri_version"
