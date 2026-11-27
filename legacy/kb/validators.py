"""Validation déterministe de schémas JSON.

Utilise `jsonschema` s'il est installé, sinon utilise un validateur natif récursif
en Python standard pour éviter toute dépendance cassante.
"""
from __future__ import annotations

from typing import Any, List, Optional


class ValidationError(ValueError):
    """Levée quand une instance JSON ne respecte pas le schéma attendu."""
    pass


try:
    import jsonschema  # type: ignore

    def validate(instance: Any, schema: dict) -> None:
        try:
            jsonschema.validate(instance=instance, schema=schema)
        except jsonschema.ValidationError as e:
            path = ".".join(str(p) for p in e.path) or "root"
            raise ValidationError(f"Échec validation à '{path}': {e.message}") from e

except ImportError:
    # Validateur natif sans dépendance externe
    TYPE_MAP = {
        "object": dict,
        "array": list,
        "string": str,
        "number": (int, float),
        "integer": int,
        "boolean": bool,
        "null": type(None),
    }

    def _check_type(val: Any, expected_type: Any, path: str) -> None:
        if isinstance(expected_type, list):
            py_types = tuple(TYPE_MAP[t] for t in expected_type if t in TYPE_MAP)
        elif expected_type in TYPE_MAP:
            py_types = TYPE_MAP[expected_type]
        else:
            return
        if not isinstance(val, py_types):
            raise ValidationError(
                f"Type invalide à '{path}': attendu {expected_type}, reçu {type(val).__name__}"
            )

    def _validate_node(instance: Any, schema: dict, path: str = "$") -> None:
        if not isinstance(schema, dict):
            return

        # 1. Vérification du type
        if "type" in schema:
            _check_type(instance, schema["type"], path)

        # 2. Vérification des chaînes
        if isinstance(instance, str) and "maxLength" in schema:
            if len(instance) > schema["maxLength"]:
                raise ValidationError(
                    f"Chaîne trop longue à '{path}': attendu au maximum {schema['maxLength']} caractères, reçu {len(instance)}"
                )

        # 3. Vérification des enums
        if "enum" in schema:
            if instance not in schema["enum"]:
                raise ValidationError(
                    f"Valeur invalide à '{path}': '{instance}' n'est pas dans {schema['enum']}"
                )

        # 3. Validation des objets
        if isinstance(instance, dict):
            # Champs requis
            for req in schema.get("required", []):
                if req not in instance:
                    raise ValidationError(f"Champ obligatoire manquant à '{path}': '{req}'")

            # Propriétés
            properties = schema.get("properties", {})
            for key, val in instance.items():
                if key in properties:
                    _validate_node(val, properties[key], f"{path}.{key}")

        # 4. Validation des tableaux
        elif isinstance(instance, list):
            if "maxItems" in schema and len(instance) > schema["maxItems"]:
                raise ValidationError(
                    f"Trop d'éléments à '{path}': attendu au maximum {schema['maxItems']}, reçu {len(instance)}"
                )
            item_schema = schema.get("items")
            if item_schema and isinstance(item_schema, dict):
                for i, item in enumerate(instance):
                    _validate_node(item, item_schema, f"{path}[{i}]")

    def validate(instance: Any, schema: dict) -> None:
        _validate_node(instance, schema, "$")
