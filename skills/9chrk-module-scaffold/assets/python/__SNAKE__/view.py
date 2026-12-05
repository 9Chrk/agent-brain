"""Présentation de `__SNAKE__` : transforme le modèle en données affichables (CLI, API)."""
from __future__ import annotations

from dataclasses import dataclass

from .model import __PASCAL__


@dataclass(frozen=True)
class __PASCAL__View:
    """Représentation destinée à l'extérieur ; découple le format exposé du modèle."""

    id: int
    label: str

    @classmethod
    def of(cls, item: __PASCAL__) -> __PASCAL__View:
        """Construit la vue à partir de l'entité."""
        return cls(id=item.id, label=f"#{item.id} · {item.name}")
