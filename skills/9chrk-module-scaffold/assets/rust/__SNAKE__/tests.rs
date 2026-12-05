//! Tests de `__SNAKE__` : règles du modèle (unitaires) et cas d'usage via un dépôt en mémoire.

use super::*;
use std::collections::BTreeMap;

/// Dépôt en mémoire pour les tests (ordre stable grâce au BTreeMap).
#[derive(Default)]
struct InMemory(BTreeMap<u64, __PASCAL__>);

impl __PASCAL__Repository for InMemory {
    /// Range l'élément sous son identifiant.
    fn save(&mut self, item: __PASCAL__) -> Result<(), __PASCAL__Error> {
        self.0.insert(item.id, item);
        Ok(())
    }
    /// Lit l'élément s'il existe.
    fn find(&self, id: u64) -> Option<__PASCAL__> {
        self.0.get(&id).cloned()
    }
    /// Renvoie tous les éléments triés par identifiant.
    fn all(&self) -> Vec<__PASCAL__> {
        self.0.values().cloned().collect()
    }
}

/// Un nom vide est refusé par le modèle.
#[test]
fn rejects_empty_name() {
    assert_eq!(__PASCAL__::new(1, "   "), Err(__PASCAL__Error::EmptyName));
}

/// Les espaces superflus du nom sont retirés.
#[test]
fn trims_name() {
    assert_eq!(__PASCAL__::new(1, "  a ").unwrap().name, "a");
}

/// Après une création, la liste relue contient bien le nouvel élément.
#[test]
fn create_then_list_reflects_new_state() {
    let mut service = __PASCAL__Service::new(InMemory::default());
    let created = service.create("first").unwrap();
    assert_eq!(service.list(), vec![created.clone()]);
    assert_eq!(service.get(created.id), Ok(created));
}

/// Un identifiant inconnu donne une erreur métier explicite.
#[test]
fn get_unknown_is_not_found() {
    let service = __PASCAL__Service::new(InMemory::default());
    assert_eq!(service.get(42), Err(__PASCAL__Error::NotFound(42)));
}

/// La vue affiche l'identifiant et le nom.
#[test]
fn view_label_contains_id_and_name() {
    let item = __PASCAL__::new(7, "x").unwrap();
    assert_eq!(__PASCAL__View::from(&item).label, "#7 · x");
}
