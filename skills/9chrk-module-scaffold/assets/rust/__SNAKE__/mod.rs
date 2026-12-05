//! Module `__SNAKE__` : point d'entrée public (seul chemin autorisé depuis les autres modules).
//!
//! Dépendances : view → controller → model ; model n'importe que `crate::core`.
//! Remplacer la description générique par la capacité métier réelle du module.

mod controller;
mod model;
mod view;

#[cfg(test)]
mod tests;

pub use controller::__PASCAL__Service;
pub use model::{__PASCAL__, __PASCAL__Error, __PASCAL__Repository};
pub use view::__PASCAL__View;
