"""Couleurs automatiques du graphe Obsidian (.obsidian/graph.json → colorGroups).

Groupes générés depuis config.json : un groupe par dossier racine déclaré, puis
une couleur de la palette pour tout nouveau dossier racine non déclaré (stable :
dérivée du nom), puis les groupes transverses (ex. tag #auto-capture).
Les autres réglages du graphe (forces, filtres…) sont conservés.

Obsidian lit graph.json au démarrage et peut l'écraser s'il est ouvert : les
couleurs apparaissent à la prochaine ouverture du coffre (ou recharge : Cmd+R).
"""
from __future__ import annotations

import hashlib
import json
import os
from typing import List

from . import vaultlib as V


def _rgb(hex_color: str) -> int:
    return int(hex_color.lstrip("#"), 16)


def _group(query: str, color: str) -> dict:
    return {"query": query, "color": {"a": 1, "rgb": _rgb(color)}}


def build_groups(vault: str) -> List[dict]:
    cfg = V.config()
    vcfg = cfg["vaults"][vault]
    groups: List[dict] = []
    if "graph_groups" in vcfg:
        groups = [_group(g["query"], g["color"]) for g in vcfg["graph_groups"]]
    else:
        folders = vcfg.get("folders", {})
        groups = [_group(f'path:"{name}"', meta["color"]) for name, meta in folders.items() if meta.get("color")]
        root = V.vault_path(vault)
        palette = cfg["graph"]["palette"]
        for d in sorted(os.listdir(root)):
            if d.startswith(".") or d in folders or not os.path.isdir(os.path.join(root, d)):
                continue
            idx = int(hashlib.md5(d.encode()).hexdigest(), 16) % len(palette)
            groups.append(_group(f'path:"{d}"', palette[idx]))
    # groupes transverses en tête pour qu'ils priment (premier match gagne)
    extra = [_group(g["query"], g["color"]) for g in cfg["graph"].get("extra_groups", [])]
    return extra + groups


def apply(vault: str) -> bool:
    path = os.path.join(V.vault_path(vault), ".obsidian", "graph.json")
    try:
        data = json.load(open(path, encoding="utf-8"))
    except (OSError, ValueError):
        data = {}
    groups = build_groups(vault)
    if data.get("colorGroups") == groups:
        return False
    data["colorGroups"] = groups
    data.setdefault("collapse-color-groups", False)
    V.atomic_write(path, json.dumps(data, indent=2, ensure_ascii=False))
    V.log("graph", f"{vault}: {len(groups)} groupes de couleur")
    return True
