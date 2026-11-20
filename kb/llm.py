"""Appel LLM headless (claude -p) avec sortie JSON validée par schéma.

Si le LLM est indisponible (CLI non connecté, hors ligne, timeout), la tâche est
mise en file d'attente dans state/queue/ et rejouée plus tard par `kb queue`
(lancé par le jardinier toutes les heures). Rien n'est perdu.
"""
from __future__ import annotations

import glob
import json
import os
import shutil
import subprocess
import time
import uuid
from typing import Optional

from . import vaultlib as V

QUEUE_DIR = os.path.join(V.STATE_DIR, "queue")
os.makedirs(QUEUE_DIR, exist_ok=True)

CHILD_ENV = "KB_CAPTURE_CHILD"  # empêche les hooks de se déclencher dans le claude enfant


class LLMUnavailable(RuntimeError):
    pass


def _claude_bin() -> Optional[str]:
    cands = [shutil.which("claude"), os.path.expanduser("~/.local/bin/claude")]
    cands += sorted(glob.glob(os.path.expanduser("~/.nvm/versions/node/*/bin/claude")), reverse=True)
    cands += ["/opt/homebrew/bin/claude", "/usr/local/bin/claude"]
    for c in cands:
        if c and os.path.isfile(c) and os.access(c, os.X_OK):
            return c
    return None


def call_json(prompt: str, schema: dict, model: Optional[str] = None, timeout_s: Optional[int] = None) -> dict:
    """Retourne l'objet JSON conforme au schéma, ou lève LLMUnavailable."""
    cfg = V.config()["capture"]
    exe = _claude_bin()
    if not exe:
        raise LLMUnavailable("CLI claude introuvable")
    env = dict(os.environ)
    env[CHILD_ENV] = "1"
    # Variables d'une session hôte (app desktop) qui redirigent l'auth : on les retire
    for k in list(env):
        if (k.startswith("CLAUDE_CODE_") and k != "CLAUDE_CODE_OAUTH_TOKEN") or k == "ANTHROPIC_BASE_URL":
            env.pop(k, None)
    env["PATH"] = os.pathsep.join([os.path.dirname(exe), "/usr/bin", "/bin", env.get("PATH", "")])
    cmd = [exe, "-p", "--model", model or cfg["model"], "--output-format", "json",
           "--no-session-persistence", "--json-schema", json.dumps(schema), "--tools", ""]
    try:
        proc = subprocess.run(cmd, input=prompt, capture_output=True, text=True,
                              timeout=timeout_s or cfg["timeout_s"], env=env, cwd=V.STATE_DIR)
    except subprocess.TimeoutExpired:
        raise LLMUnavailable("timeout")
    try:
        out = json.loads(proc.stdout)
    except ValueError:
        raise LLMUnavailable(f"sortie illisible : {proc.stdout[:200]} {proc.stderr[:200]}")
    if out.get("is_error"):
        raise LLMUnavailable(str(out.get("result", ""))[:200])
    data = out.get("structured_output")
    if data is None:
        try:
            data = json.loads(out.get("result", ""))
        except ValueError:
            raise LLMUnavailable("pas de sortie structurée")
    return data


def status() -> str:
    cfg = V.config()["capture"]
    if not cfg.get("enabled", True):
        return "EN PAUSE (désactivé dans config.json)"
    try:
        r = call_json("Réponds ok.", {"type": "object", "properties": {"ok": {"type": "string"}}, "required": ["ok"]},
                      timeout_s=90)
        return f"OK ({r})"
    except LLMUnavailable as e:
        return f"INDISPONIBLE : {e}"


# ---------------------------------------------------------------- file d'attente
def enqueue(kind: str, payload: dict, reason: str = "") -> str:
    job_id = f"{int(time.time())}-{kind}-{uuid.uuid4().hex[:6]}"
    V.atomic_write(os.path.join(QUEUE_DIR, job_id + ".json"),
                   json.dumps({"kind": kind, "payload": payload, "reason": reason, "tries": 0}, ensure_ascii=False))
    V.log("queue", f"en attente {job_id} ({reason})")
    return job_id


def pending() -> list:
    return sorted(glob.glob(os.path.join(QUEUE_DIR, "*.json")))


def drain(handlers: dict, max_jobs: int = 20) -> int:
    """Rejoue les tâches en attente. handlers[kind](payload) doit lever LLMUnavailable si échec."""
    done = 0
    for path in pending()[:max_jobs]:
        try:
            job = json.load(open(path, encoding="utf-8"))
        except ValueError:
            os.remove(path)
            continue
        fn = handlers.get(job["kind"])
        if not fn:
            continue
        try:
            fn(job["payload"])
            os.remove(path)
            done += 1
        except LLMUnavailable as e:
            job["tries"] += 1
            job["reason"] = str(e)
            V.atomic_write(path, json.dumps(job, ensure_ascii=False))
            break  # LLM toujours indisponible : inutile d'insister
    return done
