"""Vérificateur de qualité des coffres → rapport 00-Index/QUALITE.md par coffre.

Contrôles : en-tête YAML et champs obligatoires, liens cassés, notes orphelines,
secrets, notes vides, noms génériques, dossiers racine non déclarés dans la config.
Les notes générées (support de cours synchronisés, index auto, archives) sont
dispensées des contrôles de schéma.
"""
from __future__ import annotations

import os
import re
from typing import Dict, List, Set, Tuple

from . import vaultlib as V

LINK_RE = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]")
CODE_RE = re.compile(r"```[\s\S]*?```|`[^`\n]+`")


def _generated(rel: str, fields: dict) -> bool:
    name = rel.split("/")[-1]
    return (rel.startswith("99-Archives") or "/_template/" in rel or name.startswith("_INDEX")
            or name in {"AUTO-INDEX", "QUALITE", "MEMORY"} or "synced_at" in fields
            or fields.get("tags", "").startswith("[cours-moc"))


def lint_vault(vault: str) -> Tuple[Dict[str, List[str]], int]:
    cfg = V.config()
    types = cfg["note_types"]
    folders = cfg["vaults"][vault].get("folders")
    notes = list(V.iter_notes(vault))
    by_path: Set[str] = {V.nfc(r).lower() for _, r in notes}
    by_stem: Dict[str, int] = {}
    for _, r in notes:
        s = V.nfc(r.split("/")[-1]).lower()
        by_stem[s] = by_stem.get(s, 0) + 1
    inbound: Dict[str, int] = {V.nfc(r).lower(): 0 for _, r in notes}
    issues: Dict[str, List[str]] = {k: [] for k in
                                    ["schema", "liens", "orphelines", "secrets", "vides", "noms", "dossiers"]}

    root = V.vault_path(vault)
    if folders is not None:
        for d in sorted(os.listdir(root)):
            if not d.startswith(".") and os.path.isdir(os.path.join(root, d)) and d not in folders:
                issues["dossiers"].append(f"`{d}/` n'est pas déclaré dans kb/config.json")

    for full, rel in notes:
        text = V.read(full)
        fields, _, body = V.split_frontmatter(text)
        gen = _generated(rel, fields)
        archived = rel.startswith("99-Archives")
        if not gen:
            if not fields:
                issues["schema"].append(f"[[{rel}]] — pas d'en-tête YAML")
            else:
                req = types.get(fields.get("type", ""), types["default"])["required"]
                miss = [k for k in req if k not in fields]
                if miss:
                    issues["schema"].append(f"[[{rel}]] — champs manquants : {', '.join(miss)}")
            if len(re.sub(r"\s+", "", body)) < 40:
                issues["vides"].append(f"[[{rel}]]")
            stem = rel.split("/")[-1]
            if re.fullmatch(r"[a-z0-9]+", stem) and len(stem) < 12 and rel.count("/") <= 1:
                issues["noms"].append(f"[[{rel}]] — nom trop générique pour l'auto-liaison")
        synced = "synced_at" in fields  # supports de cours extraits de PDF : contenu tiers, notation [[x]]
        if not archived and not synced:
            hits = V.find_secrets(text)
            if hits:
                issues["secrets"].append(f"[[{rel}]] — {len(hits)} motif(s) : {', '.join(hits[:3])}")
        if archived or synced or rel.split("/")[-1] in {"AUTO-INDEX", "QUALITE"}:
            continue  # ces index listent tout : ils ne comptent pas comme liens entrants
        for m in LINK_RE.finditer(CODE_RE.sub("", body)):
            tgt = V.nfc(m.group(1).strip().rstrip("\\")).lower()  # \| = pipe échappé dans un tableau
            if tgt.endswith(".md"):
                tgt = tgt[:-3]
            if tgt in by_path:
                inbound[tgt] = inbound.get(tgt, 0) + 1
            elif by_stem.get(tgt.split("/")[-1]) and "/" not in tgt:
                for _, r in notes:
                    if V.nfc(r.split("/")[-1]).lower() == tgt:
                        inbound[V.nfc(r).lower()] += 1
            elif not re.match(r"^[\d,\s.]+$", tgt) and not os.path.exists(os.path.join(root, m.group(1).rstrip("\\"))):
                issues["liens"].append(f"[[{rel}]] → `{m.group(1)[:80]}`")

    # orphelines : aucune note (hors AUTO-INDEX) ne pointe vers elles
    for full, rel in notes:
        key = V.nfc(rel).lower()
        fields, _, _ = V.split_frontmatter(V.read(full))
        if inbound.get(key, 0) == 0 and not _generated(rel, fields):
            issues["orphelines"].append(f"[[{rel}]]")
    total = sum(len(v) for v in issues.values())
    return issues, total


LABELS = {
    "secrets": "🔐 Secrets potentiels (à retirer en priorité)",
    "liens": "🔗 Liens cassés",
    "schema": "🧾 En-tête YAML incomplet",
    "dossiers": "📁 Dossiers non déclarés",
    "orphelines": "🏝️ Notes orphelines (aucun lien entrant)",
    "vides": "📭 Notes quasi vides",
    "noms": "🏷️ Noms génériques",
}


def write_report(vault: str) -> int:
    issues, total = lint_vault(vault)
    lines = ["---", "tags: [auto-index, qualite]", "---", f"# Rapport qualité — {vault}",
             f"Retour : [[00-Index/MEMORY]] · Généré le {V.now_str()} par `kb lint` — ne pas éditer.", "",
             f"**{total} point(s) à vérifier.**", ""]
    for key, label in LABELS.items():
        items = issues[key]
        if not items:
            continue
        lines.append(f"## {label} ({len(items)})")
        lines += [f"- {i}" for i in items[:80]]
        if len(items) > 80:
            lines.append(f"- … et {len(items) - 80} autres")
        lines.append("")
    path = os.path.join(V.vault_path(vault), "00-Index", "QUALITE.md")
    V.write_if_changed(path, "\n".join(lines) + "\n")
    return total


def fix_schema(vault: str) -> int:
    """Complète les champs d'en-tête manquants (title, type, tags, created) sans toucher au contenu."""
    import datetime
    folders = V.config()["vaults"][vault].get("folders") or {}
    fixed = 0
    for full, rel in V.iter_notes(vault):
        text = V.read(full)
        fields, raw, body = V.split_frontmatter(text)
        if _generated(rel, fields):
            continue
        top = rel.split("/")[0]
        h1 = re.search(r"^# (.+)$", body, re.M)
        try:
            born = datetime.date.fromtimestamp(os.stat(full).st_birthtime).isoformat()
        except AttributeError:
            born = V.today()
        defaults = {"title": (h1.group(1).strip() if h1 else rel.split("/")[-1]),
                    "type": folders.get(top, {}).get("default_type", "note"),
                    "tags": "[" + re.sub(r"^\d+-", "", top).lower() + "]",
                    "created": born}
        missing = {k: v for k, v in defaults.items() if k not in fields}
        if not missing:
            continue
        add = "".join(f"{k}: {V._yaml_value(v) if k != 'tags' else v}\n" for k, v in missing.items())
        new = (raw[:-4] + add + "---\n" if raw.endswith("---\n") else "---\n" + add + "---\n") + body if raw else "---\n" + add + "---\n" + text
        V.atomic_write(full, new)
        fixed += 1
    return fixed
