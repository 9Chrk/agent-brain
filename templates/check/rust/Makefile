# Vérification locale — projet Rust (workspace cargo). À copier en ./Makefile (alternative au justfile).
# Placeholders :
#   {{CRATE_MOTEUR}}  Crate (ou paquet) du moteur, mesuré à 90 % de couverture minimum
# Usage : `make check` avant chaque commit ; la CI appelle la même cible.

.PHONY: fmt lint test coverage build check

fmt: ## Vérifie le formatage
	cargo fmt --all -- --check

lint: ## Lint strict, avertissements = erreurs
	cargo clippy --workspace --all-targets --all-features -- -D warnings

test: ## Tests unitaires, d’intégration et doctests
	cargo test --workspace --all-features

coverage: ## Couverture du moteur ≥ 90 %
	cargo llvm-cov --package {{CRATE_MOTEUR}} --fail-under-lines 90

build: ## Build de production
	cargo build --workspace --release

check: fmt lint test coverage build ## Vérification complète
