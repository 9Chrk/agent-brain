"""Modèle de `__SNAKE__` : entité, invariants et port de dépôt. Aucune I/O ici."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Protocol


class __PASCAL__Error(Exception):
    """Erreur métier du module, avec un code stable (`empty-name`, `not-found`)."""

    def __init__(self, code: str, message: str) -> None:
        """Crée l'erreur avec son code et son message."""
        super().__init__(message)
        self.code = code


@dataclass(frozen=True)
class __PASCAL__:
    """Entité métier du module, toujours valide une fois construite."""

    id: int
    name: str

    @classmethod
    def create(cls, id: int, name: str) -> __PASCAL__:
        """Construit l'entité en vérifiant ses invariants (nom non vide, espaces retirés)."""
        trimmed = name.strip()
        if not trimmed:
            raise __PASCAL__Error("empty-name", "name must not be empty")
        return cls(id=id, name=trimmed)


class __PASCAL__Repository(Protocol):
    """Port de persistance : implémenté dans `infra/`, jamais dans le modèle."""

    def save(self, item: __PASCAL__) -> None:
        """Enregistre (ou remplace) un élément."""

    def find(self, id: int) -> __PASCAL__ | None:
        """Renvoie l'élément d'identifiant `id`, ou None."""

    def all(self) -> list[__PASCAL__]:
        """Renvoie tous les éléments, dans un ordre stable."""
