"""File persistante SQLite et gestion du spool pour la capture différée.

Garantit :
- Écritures en < 5ms dans les hooks (mode WAL SQLite).
- Anti-doublons stricts par (session_id, source_cursor).
- Reprise après interruption (statuts pending, processing, retry, failed, completed).
- Gestion des compteurs de tentatives avec journalisation des erreurs.
"""
from __future__ import annotations

import os
import sqlite3
import time
import uuid
from typing import Dict, List, Optional, Tuple

from . import vaultlib as V

RUNTIME_DIR = os.path.join(V.KB_DIR, "runtime")
SPOOL_DIR = os.path.join(RUNTIME_DIR, "spool")
LOG_DIR = os.path.join(RUNTIME_DIR, "logs")
DB_PATH = os.path.join(RUNTIME_DIR, "queue.sqlite")

os.makedirs(RUNTIME_DIR, exist_ok=True)
os.makedirs(SPOOL_DIR, exist_ok=True)
os.makedirs(LOG_DIR, exist_ok=True)


def get_connection(db_path: Optional[str] = None) -> sqlite3.Connection:
    path = db_path or DB_PATH
    conn = sqlite3.connect(path, timeout=10.0)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA journal_mode = WAL;")
    conn.execute("PRAGMA synchronous = NORMAL;")
    return conn


def init_db(db_path: Optional[str] = None) -> None:
    """Initialise les tables de file et de suivi de sessions."""
    with get_connection(db_path) as conn:
        conn.executescript("""
        CREATE TABLE IF NOT EXISTS queue (
            job_id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            project_id TEXT NOT NULL,
            event_type TEXT NOT NULL,
            source_path TEXT NOT NULL,
            source_cursor INTEGER DEFAULT 0,
            status TEXT CHECK(status IN ('pending', 'processing', 'completed', 'retry', 'failed')) DEFAULT 'pending',
            attempt_count INTEGER DEFAULT 0,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            last_error TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_queue_status ON queue(status);
        CREATE INDEX IF NOT EXISTS idx_queue_session ON queue(session_id);

        CREATE TABLE IF NOT EXISTS session_cursors (
            session_id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            last_cursor INTEGER DEFAULT 0,
            last_event TEXT,
            is_ended INTEGER DEFAULT 0,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        );
        """)


def enqueue_event(
    session_id: str,
    project_id: str,
    event_type: str,
    source_path: str,
    cursor: int,
    db_path: Optional[str] = None,
) -> Optional[str]:
    """Enregistre un événement dans la file de manière idempotente (< 5ms).

    Retourne le job_id créé, ou None si l'événement est un doublon/inchangé.
    """
    init_db(db_path)
    with get_connection(db_path) as conn:
        cursor_row = conn.execute(
            "SELECT last_cursor, is_ended FROM session_cursors WHERE session_id = ?",
            (session_id,),
        ).fetchone()

        # Si le curseur n'a pas bougé et que ce n'est pas un événement final (SessionEnd), on ignore
        if cursor_row:
            last_c = cursor_row["last_cursor"]
            if cursor <= last_c and event_type != "SessionEnd":
                return None
            if cursor_row["is_ended"] and event_type != "SessionEnd":
                return None

        # Vérifier si un job pending/processing identique existe déjà
        dup = conn.execute(
            "SELECT job_id FROM queue WHERE session_id = ? AND source_cursor = ? AND status IN ('pending', 'processing')",
            (session_id, cursor),
        ).fetchone()
        if dup and event_type != "SessionEnd":
            return None

        job_id = f"job-{int(time.time())}-{uuid.uuid4().hex[:6]}"
        is_ended = 1 if event_type == "SessionEnd" else (cursor_row["is_ended"] if cursor_row else 0)

        conn.execute(
            """
            INSERT INTO queue (
                job_id, session_id, project_id, event_type, source_path, source_cursor, status
            ) VALUES (?, ?, ?, ?, ?, ?, 'pending')
            """,
            (job_id, session_id, project_id, event_type, source_path, cursor),
        )

        conn.execute(
            """
            INSERT INTO session_cursors (session_id, project_id, last_cursor, last_event, is_ended, updated_at)
            VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP)
            ON CONFLICT(session_id) DO UPDATE SET
                last_cursor = max(last_cursor, excluded.last_cursor),
                last_event = excluded.last_event,
                is_ended = excluded.is_ended,
                updated_at = CURRENT_TIMESTAMP
            """,
            (session_id, project_id, cursor, event_type, is_ended),
        )
        return job_id


def fetch_next_job(db_path: Optional[str] = None, max_attempts: int = 3) -> Optional[dict]:
    """Récupère le travail le plus ancien prêt à être traité et passe son statut à 'processing'."""
    init_db(db_path)
    with get_connection(db_path) as conn:
        row = conn.execute(
            """
            SELECT * FROM queue
            WHERE status IN ('pending', 'retry') AND attempt_count < ?
            ORDER BY created_at ASC
            LIMIT 1
            """,
            (max_attempts,),
        ).fetchone()

        if not row:
            return None

        job_id = row["job_id"]
        conn.execute(
            """
            UPDATE queue
            SET status = 'processing', attempt_count = attempt_count + 1, updated_at = CURRENT_TIMESTAMP
            WHERE job_id = ?
            """,
            (job_id,),
        )
        data = dict(row)
        data["status"] = "processing"
        data["attempt_count"] = data.get("attempt_count", 0) + 1
        return data


def mark_completed(job_id: str, db_path: Optional[str] = None) -> None:
    with get_connection(db_path) as conn:
        conn.execute(
            "UPDATE queue SET status = 'completed', updated_at = CURRENT_TIMESTAMP WHERE job_id = ?",
            (job_id,),
        )


def mark_retry(job_id: str, error: str, max_attempts: int = 3, db_path: Optional[str] = None) -> None:
    with get_connection(db_path) as conn:
        row = conn.execute("SELECT attempt_count FROM queue WHERE job_id = ?", (job_id,)).fetchone()
        attempts = row["attempt_count"] if row else 1
        new_status = "failed" if attempts >= max_attempts else "retry"
        conn.execute(
            "UPDATE queue SET status = ?, last_error = ?, updated_at = CURRENT_TIMESTAMP WHERE job_id = ?",
            (new_status, error[:500], job_id),
        )


def mark_failed(job_id: str, error: str, db_path: Optional[str] = None) -> None:
    with get_connection(db_path) as conn:
        conn.execute(
            "UPDATE queue SET status = 'failed', last_error = ?, updated_at = CURRENT_TIMESTAMP WHERE job_id = ?",
            (error[:500], job_id),
        )


def last_completed_cursor(session_id: str, before: int, db_path: Optional[str] = None) -> int:
    """Curseur du dernier job terminé de la session (0 si aucun) : base du traitement incrémental."""
    init_db(db_path)
    with get_connection(db_path) as conn:
        row = conn.execute(
            "SELECT MAX(source_cursor) AS c FROM queue WHERE session_id = ? AND status = 'completed' AND source_cursor < ?",
            (session_id, before),
        ).fetchone()
    return int(row["c"] or 0) if row else 0


def get_queue_stats(db_path: Optional[str] = None) -> Dict[str, int]:
    init_db(db_path)
    with get_connection(db_path) as conn:
        rows = conn.execute("SELECT status, count(*) as cnt FROM queue GROUP BY status").fetchall()
        stats = {"pending": 0, "processing": 0, "completed": 0, "retry": 0, "failed": 0}
        for r in rows:
            stats[r["status"]] = r["cnt"]
        return stats
