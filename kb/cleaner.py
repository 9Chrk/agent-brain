"""Nettoyeur et standardiseur de notes Obsidian piloté par Qwen 2.5 7B local.

Architecture hybride (Rapide & Sûre) :
- Qwen génère les métadonnées et la synthèse exécutive (60-80 tokens = ~4 secondes par note).
- Python gère l'assemblage déterministe, le frontmatter YAML et la déduplication sans risquer de corrompre le code.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
import unicodedata
from typing import Dict, List, Optional, Tuple

from . import llm, validators
from . import vaultlib as V

METADATA_SCHEMA = {
    "type": "object",
    "properties": {
        "title": {"type": "string", "maxLength": 100},
        "project_id": {"type": "string", "maxLength": 35},
        "tags": {
            "type": "array",
            "items": {"type": "string", "maxLength": 30},
            "maxItems": 4,
        },
        "summary": {"type": "string", "maxLength": 350},
    },
    "required": ["title", "summary"],
}


def deduplicate_body(body: str) -> str:
    """Nettoie déterministement les sections dupliquées (ex: double ### Décisions)."""
    lines = body.splitlines()
    seen_sections: Dict[str, List[str]] = {}
    current_sec = "root"
    reconstructed: List[str] = []

    for line in lines:
        if line.startswith("#"):
            sec_header = line.strip()
            if sec_header in seen_sections:
                # Section déjà vue : on l'ignore si c'est un doublon immédiat
                current_sec = f"{sec_header}__dup"
                continue
            seen_sections[sec_header] = []
            current_sec = sec_header
            reconstructed.append(line)
        else:
            if current_sec.endswith("__dup"):
                # Si la ligne est déjà dans la première occurrence, on la saute
                orig_sec = current_sec.replace("__dup", "")
                if line.strip() and line.strip() in seen_sections.get(orig_sec, []):
                    continue
            else:
                if line.strip():
                    seen_sections.setdefault(current_sec, []).append(line.strip())
            reconstructed.append(line)

    return "\n".join(reconstructed)


def clean_note_content(raw_text: str, rel_path: str, vault: str) -> Optional[str]:
    """Nettoie une note et renvoie le nouveau contenu Markdown complet en ~4 secondes."""
    fields, raw_fm, body = V.split_frontmatter(raw_text)

    orig_title = fields.get("title") or os.path.splitext(os.path.basename(rel_path))[0]
    orig_type = fields.get("type") or "note"
    orig_created = fields.get("created") or fields.get("date") or V.today()
    orig_source = fields.get("source") or ""
    orig_project = fields.get("project_id") or ""

    # Échantillon de lecture pour Qwen (titre + 1500 caractères suffisent pour la synthèse)
    sample_text = body[:1500].strip()

    prompt = f"""Tu es l'archiviste technique de la mémoire Obsidian.
Analyse cette note pour en extraire une synthèse et les bonnes métadonnées.

# Fichier : {rel_path}
# Titre actuel : {orig_title}
# Type : {orig_type}

# Instructions strictes :
1. 'summary' : Rédige une synthèse dense de 2 à 3 phrases (ce qu'un agent IA doit absolument savoir).
2. 'tags' : Suggère 2 à 4 tags pertinents (en minuscules, sans espaces, ex: ['lic-booking', 'runbook', 'backend']).
3. 'project_id' : Identifiant court du projet concerné en minuscules (ex: 'lic-booking', 'shift-manager', 'bruxnav') ou chaîne vide.

# Extrait de la note :
{sample_text}
"""

    try:
        data = llm.call_json(
            prompt,
            METADATA_SCHEMA,
            model="qwen2.5:7b",
            timeout_s=60,
            num_predict=350,
            num_ctx=4096,
        )
    except Exception as e:
        V.log("cleaner", f"Erreur inférence '{rel_path}': {e}")
        return None

    new_title = data.get("title") or orig_title
    new_summary = (data.get("summary") or "").strip()
    new_tags = data.get("tags") or fields.get("tags") or [orig_type]
    new_project = data.get("project_id") or orig_project

    # Identifiant stable et propre (slug ascii)
    slug = unicodedata.normalize("NFKD", new_title).encode("ascii", "ignore").decode("ascii")
    slug = re.sub(r"[^a-zA-Z0-9]+", "-", slug).strip("-").lower()[:40]
    stable_id = fields.get("id") or f"{orig_type[:3]}-{slug}"

    # Construction du nouveau frontmatter normalisé
    new_fm = {
        "id": stable_id,
        "title": new_title,
        "type": orig_type,
        "status": "confirmed",
        "tags": list(dict.fromkeys([t.lower().strip() for t in new_tags if t])),
        "created": orig_created,
        "updated": V.today(),
    }
    if new_project:
        new_fm["project_id"] = new_project
    if orig_source:
        new_fm["source"] = orig_source

    fm_str = V.build_frontmatter(new_fm)

    # Nettoyage déterministe du corps
    cleaned_body = deduplicate_body(body)

    # Retirer un éventuel ancien titre H1 en doublon ou un ancien callout de synthèse
    cleaned_body = re.sub(r"\A#\s+[^\n]+\n+", "", cleaned_body)
    cleaned_body = re.sub(r"> \[!abstract\][^\n]*\n(?:> [^\n]*\n*)*", "", cleaned_body).strip()

    # Liens de navigation existants
    nav_line = ""
    for line in body.splitlines()[:5]:
        if line.startswith("Retour :") or "[[00-Index/MEMORY]]" in line:
            nav_line = line.strip() + "\n\n"
            cleaned_body = cleaned_body.replace(line.strip(), "").strip()
            break

    # Assemblage final
    out = (
        f"{fm_str}"
        f"# {new_title}\n\n"
        f"{nav_line}"
        f"> [!abstract] Synthèse\n"
        f"> {new_summary}\n\n"
        f"{cleaned_body}\n"
    )
    return out


def clean_file(full_path: str, rel_path: str, vault: str, dry_run: bool = False) -> bool:
    """Traite un fichier individuel."""
    if not os.path.isfile(full_path):
        return False

    with open(full_path, "r", encoding="utf-8", errors="ignore") as f:
        old_content = f.read()

    print(f"-> Traitement de [{vault}] {rel_path} ...", flush=True)
    new_content = clean_note_content(old_content, rel_path, vault)
    if not new_content:
        print(f"   [ÉCHEC] Inférence échouée pour {rel_path}", flush=True)
        return False

    if dry_run:
        print(f"   [DRY-RUN] Synthèse générée avec succès pour {rel_path}", flush=True)
    else:
        V.atomic_write(full_path, new_content)
        print(f"   [SUCCÈS] Note mise à jour : {rel_path}", flush=True)

    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="Nettoyeur de notes Obsidian avec Qwen local")
    parser.add_argument("--vault", "-v", default="AgentMemory")
    parser.add_argument("--files", nargs="*", help="Liste de fichiers spécifiques")
    parser.add_argument("--limit", "-l", type=int, default=50)
    parser.add_argument("--skip-cleaned", action="store_true", default=True, help="Ignorer les notes déjà standardisées")
    parser.add_argument("--force", action="store_true", help="Forcer le re-nettoyage des notes déjà faites")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    vpath = V.vault_path(args.vault)
    if not os.path.isdir(vpath):
        print(f"Erreur : coffre introuvable '{args.vault}'")
        return 1

    targets: List[Tuple[str, str]] = []
    if args.files:
        for f in args.files:
            full = os.path.join(vpath, f if f.endswith(".md") else f + ".md")
            if os.path.isfile(full):
                targets.append((full, os.path.relpath(full, vpath)))
    else:
        for full, rel in V.iter_notes(args.vault):
            if rel.startswith("00-Index/") or rel.startswith("99-Archives/"):
                continue
            if not args.force and args.skip_cleaned:
                try:
                    with open(full, "r", encoding="utf-8", errors="ignore") as note_f:
                        head = note_f.read(1500)
                        if "> [!abstract] Synthèse" in head:
                            continue
                except OSError:
                    pass
            targets.append((full, rel))
            if len(targets) >= args.limit:
                break

    print(f"=== Nettoyage de {len(targets)} note(s) dans [{args.vault}] (dry-run={args.dry_run}) ===", flush=True)
    success = 0
    for i, (full, rel) in enumerate(targets, 1):
        print(f"\n[{i}/{len(targets)}] ", end="", flush=True)
        if clean_file(full, rel, args.vault, dry_run=args.dry_run):
            success += 1

    print(f"\n=== Terminé : {success}/{len(targets)} note(s) traitée(s) ===", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
