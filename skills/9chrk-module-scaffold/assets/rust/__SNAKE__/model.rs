//! Modèle de `__SNAKE__` : entité, invariants et port de dépôt. Aucune I/O ici.

use std::fmt;

/// Entité métier du module, toujours valide une fois construite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct __PASCAL__ {
    pub id: u64,
    pub name: String,
}

/// Erreurs métier du module (jamais de détail technique d'infrastructure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum __PASCAL__Error {
    /// Le nom est vide ou ne contient que des espaces.
    EmptyName,
    /// Aucun élément avec cet identifiant.
    NotFound(u64),
}

impl fmt::Display for __PASCAL__Error {
    /// Message lisible destiné aux couches supérieures (journal, vue).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "name must not be empty"),
            Self::NotFound(id) => write!(f, "__SNAKE__ {id} not found"),
        }
    }
}

impl std::error::Error for __PASCAL__Error {}

impl __PASCAL__ {
    /// Construit l'entité en vérifiant ses invariants (nom non vide, espaces superflus retirés).
    pub fn new(id: u64, name: &str) -> Result<Self, __PASCAL__Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(__PASCAL__Error::EmptyName);
        }
        Ok(Self {
            id,
            name: name.to_owned(),
        })
    }
}

/// Port de persistance : implémenté dans `infra/`, jamais dans le modèle.
pub trait __PASCAL__Repository {
    /// Enregistre (ou remplace) un élément.
    fn save(&mut self, item: __PASCAL__) -> Result<(), __PASCAL__Error>;
    /// Renvoie l'élément d'identifiant `id`, s'il existe.
    fn find(&self, id: u64) -> Option<__PASCAL__>;
    /// Renvoie tous les éléments, dans un ordre stable.
    fn all(&self) -> Vec<__PASCAL__>;
}
