#!/usr/bin/env python3
"""Calcule et vérifie les contrastes WCAG 2.x d'une palette.

Usage :
  contrast.py "#1F2937" "#FFFFFF"                 ratio d'une paire (texte, fond)
  contrast.py --tokens docs/design/tokens.json    vérifie les paires sémantiques de chaque thème
             [--pair text-muted:surface:4.5]      paire supplémentaire (premier plan:fond:seuil)
             [--markdown]                         tableau prêt à coller dans DA.md

Seuils : 4.5:1 texte courant (AA), 3:1 grand texte et composants d'interface (WCAG 1.4.11).
Code de sortie : 0 tout passe, 1 au moins une paire échoue, 2 erreur d'entrée.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

# Rôle sémantique → noms acceptés dans tokens.json (premier trouvé gagne).
ALIASES = {
    "bg": ["bg", "background", "canvas"],
    "surface": ["surface", "card"],
    "surface-raised": ["surface-raised", "surface-elevated", "popover"],
    "text": ["text", "fg", "foreground"],
    "text-muted": ["text-muted", "fg-muted", "muted-foreground", "text-secondary"],
    "accent": ["accent", "primary", "brand"],
    "accent-fg": ["accent-fg", "on-accent", "primary-foreground", "accent-foreground"],
    "focus": ["focus", "ring", "focus-ring"],
    "danger": ["danger", "error", "destructive"],
    "success": ["success"],
    "warning": ["warning"],
}
# (premier plan, fond, seuil) vérifiés dans chaque thème quand les deux rôles existent.
RULES = [
    ("text", "bg", 4.5), ("text", "surface", 4.5), ("text", "surface-raised", 4.5),
    ("text-muted", "bg", 4.5), ("text-muted", "surface", 4.5),
    ("accent-fg", "accent", 4.5), ("accent", "bg", 3.0), ("focus", "bg", 3.0),
    ("danger", "bg", 3.0), ("success", "bg", 3.0), ("warning", "bg", 3.0),
]
HEX = re.compile(r"^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$")


def parse_color(value: str) -> tuple[float, float, float, float]:
    """Convertit #rgb, #rgba, #rrggbb, #rrggbbaa ou rgb()/rgba() en (r, g, b, alpha), r/g/b sur 0-255."""
    value = value.strip()
    if HEX.match(value):
        digits = value[1:]
        if len(digits) in (3, 4):
            digits = "".join(c * 2 for c in digits)
        channels = [int(digits[i:i + 2], 16) for i in range(0, len(digits), 2)]
        alpha = channels[3] / 255 if len(channels) == 4 else 1.0
        return channels[0], channels[1], channels[2], alpha
    match = re.match(r"rgba?\(([^)]*)\)", value)
    if match:
        parts = [p for p in re.split(r"[\s,/]+", match.group(1)) if p]
        alpha = float(parts[3].rstrip("%")) / (100 if parts[3].endswith("%") else 1) if len(parts) > 3 else 1.0
        return float(parts[0]), float(parts[1]), float(parts[2]), alpha
    raise ValueError(f"couleur non reconnue : {value}")


def composite(fg: tuple, bg: tuple) -> tuple[float, float, float]:
    """Compose une couleur translucide sur son fond (le contraste se mesure sur le rendu réel)."""
    a = fg[3]
    return tuple(fg[i] * a + bg[i] * (1 - a) for i in range(3))


def luminance(rgb: tuple) -> float:
    """Luminance relative WCAG d'une couleur sRGB (0-255 par canal)."""
    def channel(c: float) -> float:
        c = c / 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (channel(c) for c in rgb[:3])
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(fg: str, bg: str) -> float:
    """Ratio de contraste WCAG entre un premier plan et un fond (alpha du premier plan composé)."""
    back = parse_color(bg)
    front = composite(parse_color(fg), back)
    hi, lo = sorted((luminance(front), luminance(back)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def flatten(node, path: str = "") -> dict[str, str]:
    """Aplati tokens.json en {chemin.pointé: valeur}, en lisant `$value` / `value` (format DTCG)."""
    if isinstance(node, dict):
        for key in ("$value", "value"):
            if key in node and not isinstance(node[key], (dict, list)):
                return {path: str(node[key])}
        out: dict[str, str] = {}
        for key, child in node.items():
            if not key.startswith("$"):
                out.update(flatten(child, f"{path}.{key}" if path else key))
        return out
    return {path: str(node)} if isinstance(node, str) else {}


def resolve(values: dict[str, str]) -> dict[str, str]:
    """Résout les alias `{color.neutral.900}` jusqu'à une valeur concrète."""
    def follow(v: str, depth: int = 0) -> str:
        match = re.fullmatch(r"\{([^}]+)\}", v.strip())
        if not match or depth > 10:
            return v
        return follow(values.get(match.group(1), v), depth + 1)
    return {k: follow(v) for k, v in values.items()}


def themes(values: dict[str, str]) -> dict[str, dict[str, str]]:
    """Regroupe les couleurs par portée (chemin parent) et garde celles qui ont un fond et un texte."""
    scopes: dict[str, dict[str, str]] = {}
    for path, value in values.items():
        parent, _, leaf = path.rpartition(".")
        scopes.setdefault(parent or "(racine)", {})[leaf.lower()] = value
    return {name: s for name, s in scopes.items()
            if any(a in s for a in ALIASES["bg"]) and any(a in s for a in ALIASES["text"])}


def pick(scope: dict[str, str], role: str) -> tuple[str, str] | None:
    """Trouve dans une portée la couleur jouant un rôle (nom réel, valeur), ou None."""
    for name in ALIASES.get(role, [role]):
        if name in scope:
            return name, scope[name]
    return None


def check_scope(scope: dict[str, str], rules: list) -> list[tuple]:
    """Évalue les règles sur une portée : liste de (fg, bg, ratio, seuil, ok)."""
    rows = []
    for fg_role, bg_role, minimum in rules:
        fg, bg = pick(scope, fg_role), pick(scope, bg_role)
        if fg and bg:
            value = ratio(fg[1], bg[1])
            rows.append((fg[0], bg[0], value, minimum, value >= minimum))
    return rows


def print_rows(theme: str, rows: list[tuple], markdown: bool) -> None:
    """Affiche les résultats d'un thème (texte simple ou tableau Markdown)."""
    if markdown:
        print(f"\n**{theme}**\n\n| Premier plan | Fond | Ratio | Seuil | |\n|---|---|---|---|---|")
        for fg, bg, value, minimum, ok in rows:
            print(f"| `{fg}` | `{bg}` | {value:.2f}:1 | {minimum}:1 | {'✅' if ok else '❌'} |")
        return
    print(f"\n[{theme}]")
    for fg, bg, value, minimum, ok in rows:
        print(f"  {'✓' if ok else '✗'} {fg:<16} sur {bg:<16} {value:5.2f}:1  (min {minimum}:1)")


def check_tokens(path: Path, extra: list, markdown: bool) -> int:
    """Vérifie toutes les portées de thème d'un tokens.json ; renvoie le code de sortie."""
    found = themes(resolve(flatten(json.loads(path.read_text(encoding="utf-8")))))
    if not found:
        print("Aucun thème trouvé (il faut au moins un fond `bg` et un texte `text` dans un même groupe).")
        return 2
    failures = 0
    for name, scope in found.items():
        rows = check_scope(scope, RULES + extra)
        failures += sum(1 for row in rows if not row[4])
        print_rows(name, rows, markdown)
    print(f"\n{'Toutes les paires passent.' if not failures else f'{failures} paire(s) en échec.'}")
    return 1 if failures else 0


def main(argv: list[str]) -> int:
    """Point d'entrée en ligne de commande."""
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    try:
        if "--tokens" in argv:
            extra = [(p.split(":")[0], p.split(":")[1], float(p.split(":")[2]))
                     for i, p in enumerate(argv) if i > 0 and argv[i - 1] == "--pair"]
            return check_tokens(Path(argv[argv.index("--tokens") + 1]), extra, "--markdown" in argv)
        value = ratio(argv[0], argv[1])
    except (ValueError, IndexError, OSError) as err:
        print(f"erreur : {err}")
        return 2
    verdict = "AA texte ✓" if value >= 4.5 else ("AA grand texte / UI seulement" if value >= 3 else "✗ insuffisant")
    print(f"{value:.2f}:1 — {verdict}{' · AAA ✓' if value >= 7 else ''}")
    return 0 if value >= 4.5 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
