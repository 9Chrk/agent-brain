"""Cas d'usage de `__SNAKE__` : orchestrent le modèle, sans logique d'affichage."""
from __future__ import annotations

from .model import __PASCAL__, __PASCAL__Error, __PASCAL__Repository


class __PASCAL__Service:
    """Service applicatif du module, paramétré par son dépôt (injection de dépendance)."""

    def __init__(self, repository: __PASCAL__Repository) -> None:
        """Crée le service au-dessus d'un dépôt."""
        self._repository = repository

    def create(self, name: str) -> __PASCAL__:
        """Crée un élément valide, l'enregistre et le renvoie."""
        next_id = max((item.id for item in self._repository.all()), default=0) + 1
        item = __PASCAL__.create(next_id, name)
        self._repository.save(item)
        return item

    def get(self, id: int) -> __PASCAL__:
        """Renvoie l'élément demandé ou lève une erreur métier explicite."""
        item = self._repository.find(id)
        if item is None:
            raise __PASCAL__Error("not-found", f"__SNAKE__ {id} not found")
        return item

    def list(self) -> list[__PASCAL__]:
        """Liste les éléments ; après toute action, l'appelant relit cette liste."""
        return self._repository.all()
