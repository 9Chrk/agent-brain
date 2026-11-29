#!/usr/bin/env bash
# Vérifie la toolchain requise par `just setup` et signale TOUT ce qui manque d'un coup.
# Surcharge de test : VK_CHECK_UNAME=Darwin simule macOS.
set -euo pipefail

missing=0
os="${VK_CHECK_UNAME:-$(uname -s)}"

err() {
  printf '✗ %s\n' "$1" >&2
  shift
  for line in "$@"; do printf '    %s\n' "$line" >&2; done
  missing=1
}

rust_hint=(
  'Corrigez le PATH : export PATH="$HOME/.cargo/bin:$PATH"'
  'macOS (rustup via Homebrew) : export PATH="/opt/homebrew/opt/rustup/bin:$PATH"'
  'Ou installez Rust via https://rustup.rs'
)

if command -v just >/dev/null 2>&1; then
  printf '✓ just : %s\n' "$(just --version)"
else
  printf '✓ just : (version indisponible)\n'
fi

for tool in cargo rustup; do
  if command -v "$tool" >/dev/null 2>&1; then
    printf '✓ %s : %s\n' "$tool" "$("$tool" --version | head -n 1)"
  else
    err "$tool introuvable dans le PATH." "${rust_hint[@]}"
  fi
done

for tool in node npm; do
  if command -v "$tool" >/dev/null 2>&1; then
    printf '✓ %s : %s\n' "$tool" "$("$tool" --version | head -n 1)"
  else
    err "$tool introuvable dans le PATH." "Installez Node 24 LTS (https://nodejs.org ou nvm/fnm) puis rouvrez le terminal."
  fi
done

if command -v node >/dev/null 2>&1 && ! node -e '
  const [major, minor, patch] = process.versions.node.split(".").map(Number);
  const supported = (major === 22 && (minor > 22 || (minor === 22 && patch >= 2)))
    || (major === 24 && minor >= 15) || major >= 26;
  if (!supported) process.exit(1);
'; then
  err "Version de Node incompatible avec les dépendances verrouillées." "Installez Node 24 LTS (24.15.0 minimum)."
fi

if [ "$os" = "Darwin" ]; then
  if xcode-select -p >/dev/null 2>&1; then
    printf '✓ Xcode Command Line Tools : %s\n' "$(xcode-select -p)"
  else
    err "Xcode Command Line Tools absents." "Installez-les : xcode-select --install"
  fi
fi

if [ "$missing" -ne 0 ]; then
  printf '\nToolchain incomplète : corrigez les points ci-dessus puis relancez `just setup`.\n' >&2
  printf '(just lui-même : cargo install just, ou brew install just)\n' >&2
  exit 1
fi
