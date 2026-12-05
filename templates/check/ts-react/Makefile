# Vérification locale — front React + TypeScript (pnpm). À copier en ./Makefile (alternative au justfile).
# Placeholders : aucun. Seuils de couverture dans vitest.config.ts.
# Usage : `make check` avant chaque commit ; la CI appelle la même cible.

.PHONY: install fmt lint typecheck test build check

install: ## Dépendances selon le lockfile
	pnpm install --frozen-lockfile

fmt: ## Vérifie le formatage
	pnpm exec prettier --check .

lint: ## Lint, frontières de modules comprises
	pnpm exec eslint . --max-warnings 0

typecheck: ## Types stricts
	pnpm exec tsc --noEmit

test: ## Tests avec couverture
	pnpm exec vitest run --coverage

build: ## Build de production
	pnpm run build

check: fmt lint typecheck test build ## Vérification complète
