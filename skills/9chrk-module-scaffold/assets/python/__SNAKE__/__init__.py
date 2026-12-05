"""Module `__SNAKE__` : API publique (seul point d'import autorisé depuis les autres modules).

Dépendances : view → controller → model ; model n'importe que `core`.
"""
from .controller import __PASCAL__Service
from .model import __PASCAL__, __PASCAL__Error, __PASCAL__Repository
from .view import __PASCAL__View

__all__ = ["__PASCAL__", "__PASCAL__Error", "__PASCAL__Repository", "__PASCAL__Service", "__PASCAL__View"]
