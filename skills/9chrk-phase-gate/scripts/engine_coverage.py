#!/usr/bin/env python3
"""Calcule la couverture de lignes du « moteur » à partir d'un rapport existant.

Formats lus : lcov (`lcov.info`, cargo-llvm-cov, vitest, jest), Cobertura XML (`coverage.xml`
de pytest-cov, tarpaulin) et le résumé JSON d'Istanbul (`coverage-summary.json`).
Le moteur est défini par des motifs glob (par défaut : tout ce qui est sous `core/` ou `model/`).

Utilisable seul : `engine_coverage.py RAPPORT [--engine 'src/core/*,src/modules/*/model/*']`.
"""
from __future__ import annotations

import fnmatch
import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

DEFAULT_ENGINE = ["*/core/*", "*/model/*", "*/model.*", "core/*"]
# Les fichiers de test ne comptent jamais dans la couverture du moteur.
TEST_FILES = ["*.test.*", "*.spec.*", "*_test.*", "*/test_*", "*/tests/*", "*/__tests__/*"]
KNOWN_REPORTS = [
    "coverage/lcov.info", "lcov.info", "target/llvm-cov/lcov.info", "target/lcov.info",
    "coverage.xml", "cobertura.xml", "target/tarpaulin/cobertura.xml",
    "coverage/coverage-summary.json",
]


def find_report(root: Path) -> Path | None:
    """Renvoie le premier rapport de couverture connu présent sous `root`, ou None."""
    for rel in KNOWN_REPORTS:
        candidate = root / rel
        if candidate.is_file():
            return candidate
    return None


def is_engine(path: str, patterns: list[str]) -> bool:
    """Indique si un fichier source appartient au moteur selon les motifs glob."""
    normalized = path.replace("\\", "/")
    if any(fnmatch.fnmatch(normalized, t) for t in TEST_FILES):
        return False
    return any(fnmatch.fnmatch(normalized, p) or fnmatch.fnmatch("/" + normalized, p) for p in patterns)


def parse_lcov(text: str) -> dict[str, tuple[int, int]]:
    """Lit un rapport lcov et renvoie {fichier: (lignes couvertes, lignes instrumentées)}."""
    files: dict[str, tuple[int, int]] = {}
    current, hit, found = None, 0, 0
    for line in text.splitlines():
        if line.startswith("SF:"):
            current, hit, found = line[3:].strip(), 0, 0
        elif line.startswith("DA:") and current:
            # DA:<ligne>,<nombre d'exécutions>[,<somme de contrôle>]
            found += 1
            hit += 1 if int(line[3:].split(",")[1]) > 0 else 0
        elif line.startswith("end_of_record") and current:
            files[current] = (hit, found)
            current = None
    return files


def parse_cobertura(text: str) -> dict[str, tuple[int, int]]:
    """Lit un rapport Cobertura XML et renvoie {fichier: (couvertes, instrumentées)}."""
    files: dict[str, tuple[int, int]] = {}
    for cls in ET.fromstring(text).iter("class"):
        name = cls.get("filename", "")
        lines = cls.findall("./lines/line")
        hit = sum(1 for ln in lines if int(ln.get("hits", "0")) > 0)
        prev_hit, prev_found = files.get(name, (0, 0))
        files[name] = (prev_hit + hit, prev_found + len(lines))
    return files


def parse_istanbul_summary(text: str) -> dict[str, tuple[int, int]]:
    """Lit coverage-summary.json (Istanbul) et renvoie {fichier: (couvertes, instrumentées)}."""
    data = json.loads(text)
    return {
        name: (entry["lines"]["covered"], entry["lines"]["total"])
        for name, entry in data.items()
        if name != "total"
    }


def parse_report(path: Path) -> dict[str, tuple[int, int]]:
    """Choisit le lecteur adapté au format du rapport."""
    text = path.read_text(encoding="utf-8", errors="replace")
    if path.suffix == ".json":
        return parse_istanbul_summary(text)
    if path.suffix == ".xml":
        return parse_cobertura(text)
    return parse_lcov(text)


def engine_coverage(path: Path, patterns: list[str]) -> tuple[float | None, int]:
    """Renvoie (pourcentage de lignes couvertes du moteur, nombre de fichiers moteur).

    Le pourcentage vaut None si aucun fichier du rapport ne correspond aux motifs du moteur.
    """
    files = {f: v for f, v in parse_report(path).items() if is_engine(f, patterns)}
    hit = sum(v[0] for v in files.values())
    found = sum(v[1] for v in files.values())
    if found == 0:
        return None, len(files)
    return 100.0 * hit / found, len(files)


def main(argv: list[str]) -> int:
    """Point d'entrée en ligne de commande : affiche la couverture du moteur."""
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    patterns = DEFAULT_ENGINE
    if "--engine" in argv:
        patterns = argv[argv.index("--engine") + 1].split(",")
    pct, count = engine_coverage(Path(argv[0]), patterns)
    if pct is None:
        print(f"aucun fichier moteur trouvé dans {argv[0]} (motifs : {', '.join(patterns)})")
        return 2
    print(f"couverture moteur : {pct:.1f} % sur {count} fichier(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
