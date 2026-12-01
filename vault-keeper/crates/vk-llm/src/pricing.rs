//! Prix par modèle, lus depuis `presets/pricing.toml` (local, modifiable,
//! **jamais** téléchargé). Un modèle absent coûte 0 (affiché « prix inconnu »).

use serde::Deserialize;
use std::collections::BTreeMap;
use vk_types::{VkError, VkResult};

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct ModelPrice {
    /// USD par million de tokens d'entrée.
    #[serde(default)]
    pub input_per_mtok: f64,
    #[serde(default)]
    pub output_per_mtok: f64,
    #[serde(default)]
    pub cached_input_per_mtok: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Pricing {
    #[serde(default)]
    pub models: BTreeMap<String, ModelPrice>,
}

impl Pricing {
    pub fn parse(text: &str) -> VkResult<Self> {
        toml::from_str(text).map_err(|e| VkError::Config(format!("pricing.toml : {e}")))
    }

    /// Correspondance exacte, sinon par préfixe le plus long (`modele-2026-01-01` → `modele`).
    pub fn price(&self, model: &str) -> Option<&ModelPrice> {
        self.models
            .get(model)
            .or_else(|| self.models.iter().filter(|(k, _)| model.starts_with(k.as_str())).max_by_key(|(k, _)| k.len()).map(|(_, v)| v))
    }

    /// Coût estimé en USD, ou `None` si le modèle est absent du barème
    /// (distingue « prix inconnu » d'un modèle explicitement gratuit `Some(0.0)`).
    pub fn cost_opt(&self, model: &str, input: u64, output: u64, cached: u64) -> Option<f64> {
        let p = self.price(model)?;
        let uncached = input.saturating_sub(cached) as f64;
        let cached_price = p.cached_input_per_mtok.unwrap_or(p.input_per_mtok);
        Some((uncached * p.input_per_mtok + cached as f64 * cached_price + output as f64 * p.output_per_mtok) / 1_000_000.0)
    }

    pub fn cost(&self, model: &str, input: u64, output: u64, cached: u64) -> f64 {
        self.cost_opt(model, input, output, cached).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_with_prefix_and_cache() {
        let p = Pricing::parse(
            r#"
[models."fam-fast"]
input_per_mtok = 1.0
output_per_mtok = 5.0
cached_input_per_mtok = 0.1
[models."fam"]
input_per_mtok = 2.0
output_per_mtok = 10.0
"#,
        )
        .unwrap();
        assert!((p.cost("fam-fast-2026", 1_000_000, 1_000_000, 0) - 6.0).abs() < 1e-9);
        assert!((p.cost("fam-fast", 1_000_000, 0, 1_000_000) - 0.1).abs() < 1e-9);
        assert!((p.cost("fam-x", 1_000_000, 0, 0) - 2.0).abs() < 1e-9);
        assert_eq!(p.cost("inconnu", 10, 10, 0), 0.0);
    }

    #[test]
    fn cost_opt_distinguishes_unknown_free_and_priced() {
        let p = Pricing::parse(
            r#"
[models."free-local"]
input_per_mtok = 0.0
output_per_mtok = 0.0
[models."paid-model"]
input_per_mtok = 2.0
output_per_mtok = 8.0
"#,
        )
        .unwrap();
        assert_eq!(p.cost_opt("inconnu", 1_000, 1_000, 0), None);
        assert_eq!(p.cost("inconnu", 1_000, 1_000, 0), 0.0);

        assert_eq!(p.cost_opt("free-local", 1_000, 1_000, 0), Some(0.0));
        assert_eq!(p.cost("free-local", 1_000, 1_000, 0), 0.0);

        let paid = p.cost_opt("paid-model", 1_000_000, 500_000, 0).unwrap();
        assert!(paid > 0.0);
        assert!((paid - 6.0).abs() < 1e-9);
        assert!((p.cost("paid-model", 1_000_000, 500_000, 0) - paid).abs() < 1e-9);
    }
}
