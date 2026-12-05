# Vérification locale — projet Python (venv + pip, pas uv). À copier en ./Makefile (alternative au justfile).
# Placeholders :
#   {{PAQUET}}  Nom du paquet sous src/ (le moteur est src/{{PAQUET}}/modules, seuil 90 %)
# Usage : `make install` une fois, puis `make check` avant chaque commit ; la CI appelle la même cible.

PY := .venv/bin/python

.PHONY: install fmt lint typecheck test build check

install: ## Crée le venv et installe le projet avec ses outils
	python3 -m venv .venv
	$(PY) -m pip install --upgrade pip
	$(PY) -m pip install -e ".[dev]"

fmt: ## Vérifie le formatage
	$(PY) -m ruff format --check .

lint: ## Lint
	$(PY) -m ruff check .

typecheck: ## Types stricts
	$(PY) -m mypy --strict src

test: ## Tests, couverture du moteur ≥ 90 %
	$(PY) -m pytest --cov=src/{{PAQUET}}/modules --cov-fail-under=90

build: ## Distributions sdist + wheel
	$(PY) -m pip wheel --no-deps -w dist .

check: fmt lint typecheck test build ## Vérification complète
