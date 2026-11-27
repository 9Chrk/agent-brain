"""Moteur de recherche local plein texte (SQLite FTS5) pour les coffres Obsidian.

- Indexation ultra-rapide (< 500 ms pour l'ensemble des coffres).
- Requêtes en < 5 ms avec classement de pertinence BM25 et extraits en contexte (snippets).
- Filtrage par projet, coffre et type de note.
- Source de vérité : les fichiers Markdown d'Obsidian.
  Base de données : index technique reconstructible à tout moment.
"""
from __future__ import annotations

import os
import re
import sqlite3
import time
from typing import Dict, List, Optional, Tuple

from . import queue
from . import vaultlib as V

SEARCH_DB_PATH = os.path.join(queue.RUNTIME_DIR, "search.db")


def get_search_connection(db_path: Optional[str] = None) -> sqlite3.Connection:
    path = db_path or SEARCH_DB_PATH
    conn = sqlite3.connect(path, timeout=10.0)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA journal_mode = WAL;")
    conn.execute("PRAGMA synchronous = NORMAL;")
    return conn


def init_search_db(db_path: Optional[str] = None) -> None:
    """Initialise la table virtuelle FTS5 et la table des métadonnées."""
    with get_search_connection(db_path) as conn:
        conn.executescript("""
        CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
            memory_id UNINDEXED,
            vault,
            project_id,
            type,
            status,
            title,
            content,
            tags,
            path UNINDEXED,
            updated_at UNINDEXED,
            tokenize='porter unicode61'
        );

        CREATE TABLE IF NOT EXISTS index_meta (
            key TEXT PRIMARY KEY,
            value TEXT,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        );
        """)


def sanitize_fts_query(query: str) -> str:
    """Transforme une saisie utilisateur en requête FTS5 sûre (sans plantage de syntaxe)."""
    # Retirer les caractères problématiques pour FTS5 tout en préservant les mots
    raw_words = query.strip().split()
    terms = []
    for w in raw_words:
        cleaned = re.sub(r"[^\wÀ-ÿ_\-]+", "", w).strip("-")
        if len(cleaned) >= 2:
            terms.append(f'"{cleaned}"*')
    return " AND ".join(terms) if terms else '""'


def index_single_note(
    vault: str,
    full_path: str,
    rel_path: str,
    db_path: Optional[str] = None,
    conn: Optional[sqlite3.Connection] = None,
) -> bool:
    """Indexe ou met à jour une note Markdown dans la table FTS5."""
    try:
        with open(full_path, "r", encoding="utf-8", errors="ignore") as f:
            raw_text = f.read()
    except Exception:
        return False

    fields, _, body = V.split_frontmatter(raw_text)
    title = fields.get("title") or os.path.splitext(os.path.basename(rel_path))[0]
    ntype = fields.get("type") or "note"
    status = fields.get("status") or "confirmed"
    raw_tags = fields.get("tags") or []
    if isinstance(raw_tags, list):
        tags_str = " ".join(str(t) for t in raw_tags)
    else:
        tags_str = str(raw_tags)

    # Détection du project_id
    project_id = fields.get("project_id") or ""
    if not project_id:
        if rel_path.startswith("01-Projets/"):
            project_id = rel_path.split("/")[1].replace(".md", "").lower()
        else:
            # Chercher dans les tags
            for t in (raw_tags if isinstance(raw_tags, list) else []):
                if str(t).lower() not in ("note", "session", "runbook", "projet", "auto-capture"):
                    project_id = str(t).lower()
                    break

    memory_id = fields.get("id") or f"{vault}:{rel_path}"
    updated_at = fields.get("updated") or fields.get("created") or V.today()

    # Nettoyage du corps pour l'indexation (suppression du markdown brut trop lourd)
    cleaned_body = re.sub(r"\[\[([^\]|]+)(?:\|[^\]]+)?\]\]", r"\1", body)
    cleaned_body = re.sub(r"[*_#>`]", "", cleaned_body)

    sql = """
    INSERT INTO notes_fts (
        memory_id, vault, project_id, type, status, title, content, tags, path, updated_at
    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    """
    params = (
        memory_id,
        vault,
        project_id,
        ntype,
        status,
        title,
        cleaned_body,
        tags_str,
        rel_path,
        updated_at,
    )

    if conn:
        conn.execute(sql, params)
    else:
        with get_search_connection(db_path) as c:
            c.execute(sql, params)
    return True


def rebuild_index(db_path: Optional[str] = None) -> int:
    """Reconstruit intégralement l'index FTS5 à partir de tous les coffres Obsidian."""
    init_search_db(db_path)
    count = 0
    t0 = time.perf_counter()

    with get_search_connection(db_path) as conn:
        conn.execute("DELETE FROM notes_fts;")
        for vault in V.vault_names():
            vpath = V.vault_path(vault)
            if not os.path.isdir(vpath):
                continue
            for full, rel in V.iter_notes(vault):
                if rel.startswith("00-Index/QUALITE"):
                    continue
                if index_single_note(vault, full, rel, conn=conn):
                    count += 1

        conn.execute(
            """
            INSERT INTO index_meta (key, value, updated_at)
            VALUES ('last_rebuild', ?, CURRENT_TIMESTAMP)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP
            """,
            (str(count),),
        )

    elapsed_ms = (time.perf_counter() - t0) * 1000
    V.log("search", f"Index FTS5 reconstruit : {count} note(s) en {elapsed_ms:.1f} ms")
    return count


def search(
    query: str,
    project_id: Optional[str] = None,
    vault: Optional[str] = None,
    note_type: Optional[str] = None,
    limit: int = 5,
    db_path: Optional[str] = None,
) -> List[dict]:
    """Recherche plein texte ultra-rapide avec scoring BM25 et extraits ciblés."""
    init_search_db(db_path)
    fts_query = sanitize_fts_query(query)
    if not fts_query or fts_query == '""':
        return []

    sql = """
    SELECT
        memory_id,
        vault,
        project_id,
        type,
        status,
        title,
        snippet(notes_fts, 6, '>>> ', ' <<<', '...', 25) AS snippet,
        path,
        rank
    FROM notes_fts
    WHERE notes_fts MATCH ?
      AND (? IS NULL OR project_id = ?)
      AND (? IS NULL OR vault = ?)
      AND (? IS NULL OR type = ?)
    ORDER BY rank
    LIMIT ?;
    """

    results = []
    with get_search_connection(db_path) as conn:
        try:
            cursor = conn.execute(
                sql,
                (
                    fts_query,
                    project_id,
                    project_id,
                    vault,
                    vault,
                    note_type,
                    note_type,
                    limit,
                ),
            )
            for row in cursor.fetchall():
                results.append(dict(row))
        except sqlite3.OperationalError as e:
            V.log("search", f"Erreur requête FTS5 '{fts_query}': {e}")
            return []

    return results


def format_search_results(results: List[dict]) -> str:
    """Formate les résultats pour affichage terminal ou injection agent."""
    if not results:
        return "Aucune connaissance trouvée dans la mémoire locale."

    out = [f"=== Résultats mémoire ({len(results)} note(s)) ==="]
    for i, r in enumerate(results, 1):
        vault_label = f"{r['vault']}/{r['path']}"
        meta = f"type: {r['type']} | score: {r['rank']:.2f}"
        if r.get("project_id"):
            meta += f" | projet: {r['project_id']}"
        out.append(f"\n[{i}] {r['title']} ({vault_label})")
        out.append(f"    {meta}")
        snippet = (r.get("snippet") or "").strip().replace("\n", " ")
        if snippet:
            out.append(f"    Extrait : {snippet}")

    return "\n".join(out)
