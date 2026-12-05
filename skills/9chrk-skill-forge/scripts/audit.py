#!/usr/bin/env python3
"""Audit mécanique des skills d'agent-brain : frontmatter, taille, liens, scripts, risques, redondances.

Usage : audit.py [DOSSIER_SKILLS] [--only 9chrk-]   (défaut : ${AGENTS_HOME:-~/.agents}/skills)

Le jugement (règle trop ou pas assez restrictive, skill inutile) reste humain : ce script fournit les
faits sur lesquels fonder la revue critique. Code de sortie 1 si au moins une erreur.
"""
from __future__ import annotations

import os
import re
import sys
from itertools import combinations
from pathlib import Path

MAX_DESCRIPTION = 1024
MAX_SKILL_LINES = 500
SIMILARITY = 0.45
RISKS = [
    (re.compile(r"curl[^|\n]*\|\s*(ba|z)?sh\b"), "téléchargement exécuté directement (curl | sh)"),  # noqa: audit
    (re.compile(r"chmod\s+(-R\s+)?777"), "chmod 777"),  # noqa: audit
    (re.compile(r"(api[_-]?key|secret|token|password)\s*[:=]\s*['\"][A-Za-z0-9_\-]{16,}['\"]", re.I),  # noqa: audit
     "secret en clair"),  # noqa: audit
    (re.compile(r"--no-verify|--dangerously|bypassPermissions"), "contournement de vérification"),  # noqa: audit
]
# Motifs à relire par un humain (souvent légitimes quand ils sont gardés par une condition).
REVIEW = [
    (re.compile(r"\brm\s+-rf?\s+(\"?\$\{?\w+\}?\"?/?\s*$|/\s|~)"), "rm -rf sur une variable : vérifier la garde"),
    (re.compile(r"\beval\s+[\"']?\$"), "eval d'une variable : vérifier l'origine"),
]
STOP = set("a à au aux de des du en et la le les l un une ou pour quand sur the to of and or use when with "
           "is in on for est ce qui que il elle on dans par plus ne pas son sa ses".split())


def front_matter(text: str) -> dict[str, str]:
    """Extrait name/description du frontmatter (valeurs sur une ligne ou repliées)."""
    match = re.match(r"^---\n(.*?)\n---", text, re.S)
    if not match:
        return {}
    data, key = {}, None
    for line in match.group(1).splitlines():
        head = re.match(r"^([\w-]+):\s*(.*)$", line)
        if head:
            key, data[head.group(1)] = head.group(1), head.group(2).strip().strip("\"'>|")
        elif key and line.startswith(" "):
            data[key] = (data[key] + " " + line.strip()).strip()
    return data


def tokens(text: str) -> set[str]:
    """Mots significatifs d'une description (pour mesurer les recouvrements)."""
    return {w for w in re.findall(r"[a-zà-ÿ0-9]{3,}", text.lower()) if w not in STOP}


def check_skill(skill: Path) -> tuple[list[str], list[str], str]:
    """Contrôle une skill ; renvoie (erreurs, avertissements, description)."""
    errors, warnings = [], []
    doc = skill / "SKILL.md"
    if not doc.exists():
        return [f"SKILL.md absent"], [], ""
    text = doc.read_text(encoding="utf-8", errors="replace")
    fm = front_matter(text)
    desc = fm.get("description", "")
    if fm.get("name") != skill.name:
        errors.append(f"name « {fm.get('name')} » ≠ dossier « {skill.name} »")
    if not desc:
        errors.append("description absente")
    elif len(desc) > MAX_DESCRIPTION:
        errors.append(f"description trop longue ({len(desc)} > {MAX_DESCRIPTION})")
    elif not re.search(r"use (this skill )?(when|for|whenever)|triggers? (on|when)|[àa] utiliser|d[èe]s que|quand ", desc, re.I):
        warnings.append("description sans déclencheur explicite (« À utiliser quand… » / « Use when… »)")
    lines = text.count("\n")
    if lines > MAX_SKILL_LINES:
        warnings.append(f"SKILL.md long ({lines} lignes) : déplacer le détail dans references/")
    for target in re.findall(r"\]\(([^)#\s]+)\)", text):
        if not re.match(r"[a-z]+:", target) and not (skill / target).exists():
            warnings.append(f"lien cassé : {target}")
    errors += check_scripts(skill, warnings)
    return errors, warnings, desc


def check_scripts(skill: Path, warnings: list[str]) -> list[str]:
    """Scripts : exécutables, shebang, motifs dangereux. Renvoie les erreurs (risques graves)."""
    errors = []
    for script in sorted(skill.rglob("*")):
        if not script.is_file() or script.suffix not in (".sh", ".py", ".mjs", ".js", ".ts"):
            continue
        rel = script.relative_to(skill)
        text = script.read_text(encoding="utf-8", errors="replace")
        if rel.parts[0] == "scripts" and len(rel.parts) == 2 and text.startswith("#!") and not os.access(script, os.X_OK):
            warnings.append(f"{rel} : shebang mais pas exécutable (chmod +x)")
        for number, line in enumerate(text.splitlines(), 1):
            if "noqa: audit" in line:
                continue
            errors += [f"{rel}:{number} : {label}" for pattern, label in RISKS if pattern.search(line)]
            warnings += [f"{rel}:{number} : {label}" for pattern, label in REVIEW if pattern.search(line)]
    return errors


def redundancies(descs: dict[str, str]) -> list[str]:
    """Paires de skills dont les descriptions se recouvrent fortement (Jaccard)."""
    found = []
    for (a, da), (b, db) in combinations(descs.items(), 2):
        ta, tb = tokens(da), tokens(db)
        if ta and tb:
            score = len(ta & tb) / len(ta | tb)
            if score >= SIMILARITY:
                found.append(f"{a} ↔ {b} (recouvrement {score:.0%}) : fusionner ou différencier les déclencheurs")
    return found


def main(argv: list[str]) -> int:
    """Point d'entrée : audite chaque skill et affiche un rapport Markdown."""
    if argv and argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    paths = [a for i, a in enumerate(argv) if not a.startswith("--") and (i == 0 or argv[i - 1] != "--only")]
    root = Path(paths[0]) if paths else Path(os.environ.get("AGENTS_HOME", Path.home() / ".agents")) / "skills"
    prefix = argv[argv.index("--only") + 1] if "--only" in argv else ""
    skills = sorted(p for p in root.iterdir() if p.is_dir() and p.name.startswith(prefix) and not p.name.startswith("."))
    total_errors, descs = 0, {}
    print(f"# Audit des skills ({len(skills)}) — {root}\n")
    for skill in skills:
        errors, warnings, descs[skill.name] = check_skill(skill)
        total_errors += len(errors)
        if errors or warnings:
            print(f"## {skill.name}")
            for item in errors:
                print(f"- ✗ {item}")
            for item in warnings:
                print(f"- ⚠ {item}")
            print()
    overlaps = redundancies(descs)
    if overlaps:
        print("## Redondances possibles")
        for item in overlaps:
            print(f"- ⚠ {item}")
        print()
    print(f"Bilan : {total_errors} erreur(s), {len(overlaps)} redondance(s) possible(s).")
    return 1 if total_errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
