"""Tests de `__SNAKE__` : règles du modèle et cas d'usage via un dépôt en mémoire."""
from __future__ import annotations

import pytest

from . import __PASCAL__, __PASCAL__Error, __PASCAL__Service, __PASCAL__View


class InMemory:
    """Dépôt en mémoire pour les tests."""

    def __init__(self) -> None:
        """Initialise un stockage vide."""
        self.items: dict[int, __PASCAL__] = {}

    def save(self, item: __PASCAL__) -> None:
        """Range l'élément sous son identifiant."""
        self.items[item.id] = item

    def find(self, id: int) -> __PASCAL__ | None:
        """Lit l'élément s'il existe."""
        return self.items.get(id)

    def all(self) -> list[__PASCAL__]:
        """Renvoie les éléments triés par identifiant."""
        return [self.items[k] for k in sorted(self.items)]


def test_rejects_empty_name() -> None:
    """Un nom vide est refusé par le modèle."""
    with pytest.raises(__PASCAL__Error):
        __PASCAL__.create(1, "   ")


def test_list_reflects_new_state_after_create() -> None:
    """Après une création, la liste relue contient le nouvel élément."""
    service = __PASCAL__Service(InMemory())
    created = service.create(" first ")
    assert service.list() == [created]
    assert created.name == "first"


def test_get_unknown_is_not_found() -> None:
    """Un identifiant inconnu donne une erreur métier explicite."""
    with pytest.raises(__PASCAL__Error) as err:
        __PASCAL__Service(InMemory()).get(42)
    assert err.value.code == "not-found"


def test_view_label() -> None:
    """La vue affiche l'identifiant et le nom."""
    assert __PASCAL__View.of(__PASCAL__.create(7, "x")).label == "#7 · x"
