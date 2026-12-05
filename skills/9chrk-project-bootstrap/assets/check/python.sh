#!/bin/sh
# Vérification locale Python : lint (ruff), types (mypy), tests (pytest).
set -eu
py="${PYTHON:-python3}"
command -v "$py" >/dev/null 2>&1 || py=python
echo "→ ruff"
"$py" -m ruff check .
echo "→ mypy"
"$py" -m mypy src
echo "→ pytest"
"$py" -m pytest -q
