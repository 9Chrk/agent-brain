//! Cas d'usage de `__SNAKE__` : orchestrent le modèle, sans logique d'affichage.

use super::model::{__PASCAL__, __PASCAL__Error, __PASCAL__Repository};

/// Service applicatif du module, paramétré par son dépôt (injection de dépendance).
pub struct __PASCAL__Service<R: __PASCAL__Repository> {
    repository: R,
    next_id: u64,
}

impl<R: __PASCAL__Repository> __PASCAL__Service<R> {
    /// Crée le service au-dessus d'un dépôt ; les identifiants repartent après le plus grand existant.
    pub fn new(repository: R) -> Self {
        let next_id = repository
            .all()
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or(0)
            + 1;
        Self {
            repository,
            next_id,
        }
    }

    /// Crée un élément valide et l'enregistre ; renvoie l'élément créé.
    pub fn create(&mut self, name: &str) -> Result<__PASCAL__, __PASCAL__Error> {
        let item = __PASCAL__::new(self.next_id, name)?;
        self.repository.save(item.clone())?;
        self.next_id += 1;
        Ok(item)
    }

    /// Renvoie l'élément demandé ou une erreur métier explicite.
    pub fn get(&self, id: u64) -> Result<__PASCAL__, __PASCAL__Error> {
        self.repository.find(id).ok_or(__PASCAL__Error::NotFound(id))
    }

    /// Liste tous les éléments (l'état « après action » se relit toujours ici, jamais en cache).
    pub fn list(&self) -> Vec<__PASCAL__> {
        self.repository.all()
    }
}
