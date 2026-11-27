"""Auto-liaison prudente + index automatique (reprend auto_obsidian.py, corrigé).

Règles : seules les notes au nom distinctif sont cibles ; jamais dans le code,
le frontmatter, les liens existants ni les archives ; un seul lien par cible et
par note ; écriture uniquement si le contenu change.
"""
from __future__ import annotations

import os
import re
from typing import Dict

from . import vaultlib as V

SKIP_DIRS = ("99-Archives",)
PROTECT_RE = re.compile(r"(```[\s\S]*?```|`[^`\n]+`|\[\[[^\]]*\]\]|\[[^\]\n]*\]\([^)\n]*\)|^#+ .*$)", re.M)


def _skipped(rel: str) -> bool:
    return any(p in SKIP_DIRS for p in rel.split("/"))


def _linkable(stem: str, rel: str) -> bool:
    if len(stem) < 4 or stem.upper() in {"README", "MEMORY", "INDEX", "AUTO-INDEX", "QUALITE"}:
        return False
    if any(p.startswith("_") for p in rel.split("/")) or _skipped(rel):
        return False
    if re.fullmatch(r"[a-z0-9]+", stem):  # mot courant (« pipeline », « setup »…)
        return False
    return True


def collect_targets(vault: str) -> Dict[str, str]:
    notes: Dict[str, str] = {}
    dup = set()
    for _, rel in V.iter_notes(vault):
        stem = rel.split("/")[-1]
        if not _linkable(stem, rel):
            continue
        if stem in notes:
            dup.add(stem)
        notes[stem] = rel
    for s in dup:
        notes.pop(s, None)
    return notes


def link_vault(vault: str) -> int:
    targets = collect_targets(vault)
    stems = sorted(targets, key=len, reverse=True)
    patterns = {s: re.compile(rf"(?<![\[\w/|-])({re.escape(s)})(?![\]\w/|-])", re.IGNORECASE) for s in stems}
    changed_files = 0
    for full, rel in V.iter_notes(vault):
        name = rel.split("/")[-1]
        if _skipped(rel) or name in {"MEMORY", "AUTO-INDEX", "QUALITE"}:
            continue
        text = V.read(full)
        _, fm, body = V.split_frontmatter(text)
        parts = PROTECT_RE.split(body)
        changed = False
        for stem in stems:
            tgt = targets[stem]
            if tgt == rel or f"[[{tgt}" in body or f"[[{stem}]]" in body or f"[[{stem}|" in body:
                continue
            for i in range(0, len(parts), 2):
                new, n = patterns[stem].subn(rf"[[{tgt}|\1]]", parts[i], count=1)
                if n:
                    parts[i] = new
                    changed = True
                    break
        if changed and V.write_if_changed(full, fm + "".join(parts)):
            changed_files += 1
    return changed_files


def auto_index(vault: str) -> bool:
    root = V.vault_path(vault)
    groups: Dict[str, list] = {}
    for _, rel in V.iter_notes(vault):
        if rel.endswith(("AUTO-INDEX", "QUALITE")) or _skipped(rel):
            continue
        top = rel.split("/")[0] if "/" in rel else "(racine)"
        groups.setdefault(top, []).append(rel)
    lines = ["---", "tags: [auto-index]", "---", "# Index automatique du coffre",
             "Retour : [[00-Index/MEMORY]] · Généré par `kb garden` — ne pas éditer.", ""]
    folders = V.config()["vaults"][vault].get("folders", {})
    for top in sorted(groups):
        desc = folders.get(top, {}).get("desc", "")
        lines.append(f"## {top}" + (f" — {desc}" if desc else ""))
        lines += [f"- [[{r}]]" for r in sorted(groups[top])]
        lines.append("")
    archives = sum(1 for _, r in V.iter_notes(vault) if _skipped(r))
    if archives:
        lines.append(f"*{archives} notes d'archives (99-Archives) non listées.*")
    return V.write_if_changed(os.path.join(root, "00-Index", "AUTO-INDEX.md"), "\n".join(lines) + "\n")
