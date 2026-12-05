//! Présentation de `__SNAKE__` : transforme le modèle en données affichables (CLI, API, UI).

use super::model::__PASCAL__;

/// Représentation destinée à l'extérieur ; découple le format exposé du modèle interne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct __PASCAL__View {
    pub id: u64,
    pub label: String,
}

impl From<&__PASCAL__> for __PASCAL__View {
    /// Construit la vue à partir de l'entité.
    fn from(item: &__PASCAL__) -> Self {
        Self {
            id: item.id,
            label: format!("#{} · {}", item.id, item.name),
        }
    }
}
