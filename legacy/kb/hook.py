"""Points d'entrée ultra-légers pour les hooks Claude Code (< 15 ms).

Ce module :
1. Lit le payload JSON sur stdin envoyé par Claude Code.
2. Pour 'checkpoint' (Stop / PreCompact / SessionEnd) :
   - Sauvegarde les lignes dans le spool local.
   - Enregistre la tâche dans la file SQLite (`queue.sqlite`).
   - Rend la main immédiatement sans aucun appel LLM.
3. Pour 'session-start' :
   - Détecte le projet courant.
   - Injecte un contexte concis (300-500 tokens) sur stdout.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
from typing import Optional, Tuple

from . import queue
from . import vaultlib as V


def detect_project(cwd: str) -> Tuple[str, str]:
    """Retourne (project_id, git_root). Traversée rapide sans sous-processus (< 0.5 ms)."""
    cur = os.path.abspath(cwd)
    git_root = ""
    while cur and cur != "/":
        if os.path.isdir(os.path.join(cur, ".git")):
            git_root = cur
            break
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent

    raw_name = os.path.basename(git_root) if git_root else os.path.basename(cwd.rstrip("/"))
    project_id = re.sub(r"[^a-zA-Z0-9_\-]+", "-", raw_name).strip("-").lower() or "divers"
    return project_id, git_root or cwd


def is_ephemeral(project_id: str) -> bool:
    """Dossiers jetables (session sans projet de l'app desktop) : pas de fiche projet."""
    return project_id.startswith(("scratch-", "tmp", "divers"))


def _norm(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", V.nfc(name).lower()).strip("-")


def find_project_note(project_id: str) -> Optional[str]:
    """Fiche 01-Projets existante pour ce projet (« lic-booking » ↔ « LIC Booking.md »), sinon None."""
    if is_ephemeral(project_id):
        return None
    exact = V.resolve_note("AgentMemory", f"01-Projets/{project_id}")
    if exact:
        return exact
    for full, rel in V.iter_notes("AgentMemory"):
        if rel.startswith("01-Projets/") and rel.count("/") == 1 and _norm(rel.split("/")[-1]) == project_id:
            return full
    return None


def get_transcript_cursor(transcript_path: str) -> int:
    """Compte rapidement le nombre de lignes (tours) dans le transcript JSONL."""
    if not transcript_path or not os.path.isfile(transcript_path):
        return 0
    try:
        with open(transcript_path, "rb") as f:
            return sum(1 for _ in f)
    except Exception:
        return 0


def update_spool(session_id: str, transcript_path: str) -> str:
    """Maintient une copie persistante de la transcription dans runtime/spool/."""
    spool_file = os.path.join(queue.SPOOL_DIR, f"{session_id}.jsonl")
    if not transcript_path or not os.path.isfile(transcript_path):
        return spool_file

    try:
        # Copie rapide si le fichier spool n'existe pas ou est plus petit
        if not os.path.exists(spool_file) or os.path.getsize(spool_file) < os.path.getsize(transcript_path):
            shutil.copyfile(transcript_path, spool_file)
    except Exception:
        pass
    return spool_file


def handle_checkpoint(event_type: str = "checkpoint") -> int:
    """Enregistre l'état dans la file SQLite en < 15 ms sans appel LLM."""
    try:
        raw_in = sys.stdin.read()
        payload = json.loads(raw_in) if raw_in.strip() else {}
    except Exception:
        payload = {}

    transcript_path = payload.get("transcript_path", "")
    session_id = payload.get("session_id") or "session-inconnue"
    cwd = payload.get("cwd") or os.getcwd()

    if not transcript_path or not os.path.isfile(transcript_path):
        return 0

    project_id, _ = detect_project(cwd)
    cursor = get_transcript_cursor(transcript_path)
    spool_path = update_spool(session_id, transcript_path)

    queue.enqueue_event(
        session_id=session_id,
        project_id=project_id,
        event_type=event_type,
        source_path=spool_path,
        cursor=cursor,
    )
    return 0


def handle_session_start() -> int:
    """Injecte un court contexte initial (300-500 tokens) sur stdout."""
    try:
        raw_in = sys.stdin.read()
        payload = json.loads(raw_in) if raw_in.strip() else {}
    except Exception:
        payload = {}

    cwd = payload.get("cwd") or os.getcwd()
    project_id, _ = detect_project(cwd)

    lines = [f"=== MÉMOIRE LOCALE OBSIDIAN (Projet: {project_id}) ==="]

    # 1. Vérifier si une note de projet existe dans AgentMemory/01-Projets/
    project_note = find_project_note(project_id)

    if project_note:
        try:
            with open(project_note, "r", encoding="utf-8") as f:
                content = f.read()
            # On extrait uniquement l'essentiel : les 30 premières lignes après le frontmatter
            cleaned = re.sub(r"\A---\n[\s\S]*?\n---\n?", "", content).strip()
            excerpt = "\n".join(cleaned.splitlines()[:25])
            lines.append(f"--- Fiche projet ({os.path.basename(project_note)}) ---")
            lines.append(excerpt)
        except Exception:
            pass
    else:
        # Fiche de suivi locale si disponible
        for track in ("task_plan.md", "findings.md", "progress.md"):
            p = os.path.join(cwd, track)
            if os.path.isfile(p):
                try:
                    with open(p, "r", encoding="utf-8") as tf:
                        lines.append(f"[{track}] " + tf.readline().strip()[:100])
                except Exception:
                    pass

    # 2. Indication de recherche ciblée pour l'agent
    lines.append(
        "\n> Pour retrouver une décision ou un correctif : utilise `kb search \"<mots-clés>\"`"
    )

    print("\n".join(lines))
    return 0


def main() -> int:
    cmd = sys.argv[1] if len(sys.argv) > 1 else "checkpoint"
    if cmd in ("checkpoint", "stop", "pre-compact", "session-end"):
        # lifecycle.sh appelle `checkpoint <Event>` : on garde le vrai nom (Stop/PreCompact/SessionEnd),
        # sinon le worker ne sait jamais qu'une session se termine et ne produit aucun récap.
        event = sys.argv[2] if len(sys.argv) > 2 else cmd
        return handle_checkpoint(event)
    elif cmd in ("session-start", "start"):
        return handle_session_start()
    return 0


if __name__ == "__main__":
    sys.exit(main())
