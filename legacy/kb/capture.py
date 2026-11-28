"""Capture automatique depuis les sessions Claude Code (hooks Stop / PreCompact / SessionEnd).

- Faits durables (préférences, objectifs, matériel, décisions, notions, bugs…) →
  puce datée dans la bonne note du bon coffre.
- Récap de session aux moments importants (compaction, fin de session, jalon :
  commit, PR, déploiement, wrap-up) → AgentMemory/05-Sessions/ + lien dans le projet.

Le hook ne fait que lancer un worker détaché (retour immédiat, aucun impact sur
la session). Le LLM propose un JSON ; ce module valide et écrit.
"""
from __future__ import annotations

import fcntl
import json
import os
import re
import subprocess
import sys
from typing import List, Optional, Tuple

from . import llm
from . import vaultlib as V

PROFILE = ("PersonalVault", "03-Ressources/profil-et-preferences")
INBOX_REVIEW = ("PersonalVault", "00-Inbox/a-valider")
AUTO_SECTION = "Journal auto (IA)"

FACT_KINDS = ["profil", "preference", "objectif", "materiel", "projet", "decision", "cours",
              "administratif", "sante", "runbook", "api", "autre"]

SCHEMA = {
    "type": "object",
    "properties": {
        "facts": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "vault": {"type": "string", "enum": ["AgentMemory", "PersonalVault", "ULBVault"]},
                    "kind": {"type": "string", "enum": FACT_KINDS},
                    "target": {"type": "string", "description": "Chemin relatif d'une note EXISTANTE du catalogue, ou 'new:<dossier>/<Titre distinctif>'"},
                    "text": {"type": "string", "description": "Une phrase autonome, factuelle, en français"},
                    "confidence": {"type": "number"},
                },
                "required": ["vault", "kind", "target", "text", "confidence"],
            },
        },
        "recap": {
            "type": ["object", "null"],
            "properties": {
                "title": {"type": "string"},
                "summary_markdown": {"type": "string"},
                "decisions": {"type": "array", "items": {"type": "string"}},
                "next_steps": {"type": "array", "items": {"type": "string"}},
                "project": {"type": "string", "description": "Nom du projet / dépôt concerné, ou chaîne vide"},
            },
            "required": ["title", "summary_markdown", "decisions", "next_steps", "project"],
        },
    },
    "required": ["facts", "recap"],
}


# ---------------------------------------------------------------- transcript
def _blocks_text(content, role: str) -> Tuple[str, List[str]]:
    texts, tools = [], []
    if isinstance(content, str):
        content = [{"type": "text", "text": content}]
    for b in content or []:
        if not isinstance(b, dict):
            continue
        t = b.get("type")
        if t == "text":
            s = b.get("text", "")
            s = re.sub(r"<system-reminder>[\s\S]*?</system-reminder>", "", s)
            s = re.sub(r"<(command-[\w-]+|local-command-stdout)>[\s\S]*?</\1>", "", s).strip()
            if s:
                texts.append(s)
        elif t == "tool_use" and role == "assistant":
            inp = b.get("input") or {}
            tools.append(f"{b.get('name')} {inp.get('command', '')}"[:300])
    return "\n".join(texts), tools


def parse_transcript(path: str) -> List[dict]:
    turns: List[dict] = []
    try:
        fh = open(path, encoding="utf-8", errors="ignore")
    except OSError:
        return turns
    with fh:
        for line in fh:
            try:
                d = json.loads(line)
            except ValueError:
                continue
            if d.get("type") not in ("user", "assistant") or d.get("isSidechain"):
                continue
            msg = d.get("message") or {}
            role = msg.get("role") or d["type"]
            text, tools = _blocks_text(msg.get("content"), role)
            if not text and not tools:
                continue
            if role == "user" and not text:
                continue  # résultats d'outils
            turns.append({"role": role, "text": text, "tools": tools})
    return turns


def user_turn_indices(turns: List[dict]) -> List[int]:
    return [i for i, t in enumerate(turns) if t["role"] == "user"]


def render(turns: List[dict], max_chars: int) -> str:
    out = []
    for t in turns:
        who = "JAWAD" if t["role"] == "user" else "IA"
        body = t["text"]
        if t["role"] == "assistant" and len(body) > 2500:
            body = body[:2500] + " […]"
        if t["tools"]:
            body += "\n(outils : " + " | ".join(t["tools"][:6]) + ")"
        out.append(f"### {who}\n{body}")
    s = "\n\n".join(out)
    return s[-max_chars:]


# ---------------------------------------------------------------- contexte projet
def project_of(cwd: str) -> str:
    try:
        top = subprocess.run(["git", "-C", cwd, "rev-parse", "--show-toplevel"],
                             capture_output=True, text=True, timeout=5).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        top = ""
    if top:
        return os.path.basename(top)
    if "scratch-workspaces" in cwd:
        return ""
    return os.path.basename(cwd.rstrip("/"))


def find_project_note(name: str) -> Optional[str]:
    if not name:
        return None
    key = V.nfc(name).lower().replace("-", " ").replace("_", " ")
    best = None
    for full, rel in V.iter_notes("AgentMemory"):
        if not rel.startswith("01-Projets/"):
            continue
        stem = V.nfc(rel.split("/")[-1]).lower().replace("-", " ").replace("_", " ")
        if stem == key:
            return full
        if stem.startswith(key) and best is None:
            best = full
    return best


# ---------------------------------------------------------------- prompt
def build_prompt(segment: str, cwd: str, project: str, want_recap: bool) -> str:
    cfg = V.config()
    vaults_desc = []
    for name, v in cfg["vaults"].items():
        folders = v.get("folders")
        fl = ", ".join(f"{k} ({m['desc']})" for k, m in folders.items()) if folders else \
            "BAx/THEME/<CODE titre>/… (notes IA dans un sous-dossier Notes-IA/ du cours)"
        vaults_desc.append(f"- {name} : {v['role']} Dossiers : {fl}")
    catalog = []
    for name in V.vault_names():
        cat = V.vault_catalog(name, 250 if name != "ULBVault" else 120)
        if name == "ULBVault":
            cat = sorted({"/".join(r.split("/")[:3]) for r in cat if r.count("/") >= 2})
        catalog.append(f"## {name}\n" + "\n".join(cat))
    prof = V.resolve_note(*PROFILE)
    known = V.read(prof)[-6000:] if prof else ""
    recap_rule = ("Rédige aussi `recap` : un récapitulatif de CE QUI A ÉTÉ FAIT ET DÉCIDÉ dans ce segment "
                  "(markdown, titres ###, listes, 150-400 mots), décisions clés, prochaines étapes, projet concerné."
                  if want_recap else "Mets `recap` à null.")
    return f"""Tu es l'archiviste des coffres Obsidian de Jawad. Tu lis un extrait de session entre Jawad et une IA de code
et tu extrais UNIQUEMENT ce qui mérite d'être mémorisé durablement. Date : {V.today()}. Dossier de travail : {cwd}. Projet : {project or '(aucun)'}.

# Coffres
{chr(10).join(vaults_desc)}

# Règles d'extraction (`facts`)
- Faits DURABLES seulement : préférences et façons de travailler de Jawad, objectifs, contraintes, matériel, décisions
  d'architecture, bugs résolus et leur cause, notions de cours comprises, infos administratives importantes.
- PAS : l'état transitoire d'une tâche, ce que l'IA a fait étape par étape, les banalités, les infos déjà connues (voir « Déjà connu »).
- Chaque `text` = une phrase autonome compréhensible sans contexte, en français, sans secrets (mots de passe, tokens, IBAN, n° national, e-mails de tiers).
- `target` : de préférence une note EXISTANTE du catalogue (chemin exact). Profil/préférences de Jawad → `03-Ressources/profil-et-preferences` (PersonalVault).
  Sinon `new:<dossier autorisé>/<Titre distinctif en plusieurs mots>` si le sujet mérite sa propre note.
- `confidence` ∈ [0,1] : < 0.7 si tu n'es pas sûr que ce soit durable ou que ce soit le bon endroit.
- 0 à 8 faits. Liste vide si rien de durable — c'est souvent le cas.

# Récap
{recap_rule}

# Déjà connu (profil, ne pas répéter)
{known}

# Catalogue des notes existantes
{chr(10).join(catalog)}

# Extrait de session
{segment}
"""


# ---------------------------------------------------------------- application
def _review(text: str, why: str) -> None:
    path = V.resolve_note(*INBOX_REVIEW)
    if not path:
        path = V.create_note(INBOX_REVIEW[0], INBOX_REVIEW[1], "Faits à valider",
                             "Faits proposés par la capture automatique mais pas assez sûrs pour être classés. "
                             "Déplace-les à la main ou supprime-les.", ntype="note", tags=["inbox", "auto-capture"],
                             links=["03-Ressources/profil-et-preferences"])
    V.append_bullet(path, "À valider", f"{text} — *{why}*")


def apply_facts(facts: List[dict], source: str) -> dict:
    stats = {"ajoutés": 0, "doublons": 0, "à valider": 0, "notes créées": 0}
    min_conf = V.config()["capture"]["min_confidence"]
    for f in facts:
        text = (f.get("text") or "").strip()
        if not text:
            continue
        vault, kind, target = f.get("vault"), f.get("kind"), (f.get("target") or "").strip()
        if f.get("confidence", 0) < min_conf:
            _review(text, f"suggestion : {vault}/{target}")
            stats["à valider"] += 1
            continue
        if kind in ("profil", "preference", "objectif") and vault == "PersonalVault" and not target.startswith("new:"):
            target = PROFILE[1]
        path = None
        if target.startswith("new:"):
            rel = target[4:].strip().strip("/")
            title = rel.split("/")[-1]
            if vault == "ULBVault":
                course = "/".join(rel.split("/")[:3])
                if not os.path.isdir(os.path.join(V.vault_path(vault), course)):
                    _review(text, f"cours introuvable : {rel}")
                    stats["à valider"] += 1
                    continue
                rel = f"{course}/Notes-IA/{V.slugify(title)}"
            else:
                rel = "/".join(rel.split("/")[:-1] + [V.slugify(title)])
            existing = V.resolve_note(vault, rel)
            if existing:
                path = existing
            elif V.folder_allowed(vault, rel) and len(title) >= 6 and not re.fullmatch(r"[a-z0-9]+", title):
                path = V.create_note(vault, rel, title, f"## {AUTO_SECTION}\n- {V.today()} : {text} *(via {source})*",
                                     ntype=V.config()["vaults"][vault].get("folders", {}).get(rel.split("/")[0], {}).get("default_type", "note"),
                                     tags=[kind, "auto-capture"], source=source)
                if vault != "ULBVault":
                    V.add_index_link(vault, "00-Index/MEMORY", "Ajouts automatiques", rel, title, kind)
                stats["notes créées"] += 1
                stats["ajoutés"] += 1
                continue
        else:
            path = V.resolve_note(vault, target) if vault in V.vault_names() else None
        if not path:
            _review(text, f"cible introuvable : {vault}/{target}")
            stats["à valider"] += 1
            continue
        if V.append_bullet(path, AUTO_SECTION, text, source):
            stats["ajoutés"] += 1
        else:
            stats["doublons"] += 1
    return stats


def apply_recap(recap: dict, source: str, session: str, project: str) -> Optional[str]:
    if not recap or not recap.get("summary_markdown"):
        return None
    st = V.load_state("capture")
    sess = st.setdefault("sessions", {}).setdefault(session, {})
    body = recap["summary_markdown"].strip()
    if recap.get("decisions"):
        body += "\n\n### Décisions\n" + "\n".join(f"- {d}" for d in recap["decisions"])
    if recap.get("next_steps"):
        body += "\n\n### Prochaines étapes\n" + "\n".join(f"- [ ] {d}" for d in recap["next_steps"])
    proj = (recap.get("project") or project or "").strip()
    proj_note = find_project_note(proj)
    links = []
    if proj_note:
        links.append(os.path.relpath(proj_note, V.vault_path("AgentMemory"))[:-3])
    existing = sess.get("recap_rel")
    if existing and V.resolve_note("AgentMemory", existing):
        V.append_section(V.resolve_note("AgentMemory", existing), f"Suite — {V.now_str()}", body, source)
        rel = existing
    else:
        title = f"{V.today()} {V.slugify(recap['title'], 60)}"
        rel = f"05-Sessions/{V.today()[:7]}/{title}"
        V.create_note("AgentMemory", rel, recap["title"], body, ntype="session",
                      tags=["session", "auto-capture"] + ([re.sub(r'\W+', '-', proj.lower()).strip('-')] if proj else []),
                      source=source, links=links + ["00-Index/AUTO-INDEX"])
        sess["recap_rel"] = rel
        V.save_state("capture", st)
    if proj_note:
        V.append_bullet(proj_note, "Sessions (récaps auto)", f"[[{rel}|{recap['title']}]]")
    return rel


# ---------------------------------------------------------------- worker
def process(event: str, transcript: str, session: str, cwd: str, start: Optional[int] = None,
            end: Optional[int] = None, force_recap: bool = False) -> str:
    cfg = V.config()["capture"]
    turns = parse_transcript(transcript)
    users = user_turn_indices(turns)
    st = V.load_state("capture")
    sess = st.setdefault("sessions", {}).setdefault(session, {"done_user_turns": 0})
    done = sess.get("done_user_turns", 0) if start is None else start
    end = len(users) if end is None else end
    if end <= done:
        return "rien de nouveau"
    seg_from = users[done] if done < len(users) else len(turns)
    segment_turns = turns[seg_from:]
    new_users = end - done
    new_chars = sum(len(t["text"]) for t in segment_turns)
    tools_blob = " ".join(" ".join(t["tools"]) for t in segment_turns)
    milestone = any(p in tools_blob for p in cfg["milestone_patterns"])
    big_event = event in ("PreCompact", "SessionEnd")
    want_facts = new_users >= cfg["min_new_user_turns"] or new_chars >= cfg["min_new_chars"] or (big_event and new_users >= 1)
    want_recap = force_recap or (big_event and len(users) >= cfg["recap_min_user_turns"]) or (milestone and new_users >= 2)
    if not (want_facts or want_recap):
        return f"seuil non atteint ({new_users} tours, {new_chars} car.)"
    project = project_of(cwd)
    source = f"session {session[:8]} · {project or os.path.basename(cwd)}"
    prompt = build_prompt(V.scrub(render(segment_turns, cfg["max_transcript_chars"])), cwd, project, want_recap)
    default_model = cfg.get("ollama_model", "qwen2.5:7b")
    chosen_model = (cfg.get("recap_model") if want_recap else cfg.get("model")) or default_model
    try:
        result = llm.call_json(prompt, SCHEMA, model=chosen_model)
    except llm.LLMUnavailable as e:
        llm.enqueue("capture", {"event": event, "transcript": transcript, "session": session, "cwd": cwd,
                                "start": done, "end": end, "force_recap": want_recap}, str(e))
        result = None
    st = V.load_state("capture")
    s = st.setdefault("sessions", {}).setdefault(session, {})
    s["done_user_turns"] = max(end, s.get("done_user_turns", 0))
    V.save_state("capture", st)
    if result is None:
        return "LLM indisponible → mis en file d'attente"
    with V.vault_lock():
        stats = apply_facts(result.get("facts") or [], source)
        rel = apply_recap(result.get("recap"), source, session, project) if want_recap else None
    msg = f"{event}: faits {stats}" + (f", récap {rel}" if rel else "")
    V.log("capture", msg)
    return msg


def run_job(payload: dict) -> None:
    """Rejoue une tâche de la file (lève LLMUnavailable si toujours indisponible)."""
    cfg = V.config()["capture"]
    turns = parse_transcript(payload["transcript"])
    users = user_turn_indices(turns)
    s, e = payload["start"], min(payload["end"], len(users))
    seg = turns[users[s]:] if s < len(users) else []
    if e > s:
        seg_end = users[e] if e < len(users) else len(turns)
        seg = turns[users[s]:seg_end]
    if not seg:
        return
    project = project_of(payload["cwd"])
    source = f"session {payload['session'][:8]} · {project or os.path.basename(payload['cwd'])}"
    want_recap = payload.get("force_recap", False)
    prompt = build_prompt(V.scrub(render(seg, cfg["max_transcript_chars"])), payload["cwd"], project, want_recap)
    default_model = cfg.get("ollama_model", "qwen2.5:7b")
    chosen_model = (cfg.get("recap_model") if want_recap else cfg.get("model")) or default_model
    result = llm.call_json(prompt, SCHEMA, model=chosen_model)
    with V.vault_lock():
        apply_facts(result.get("facts") or [], source)
        if want_recap:
            apply_recap(result.get("recap"), source, payload["session"], project)


# ---------------------------------------------------------------- entrée hook
def hook_entry(event: str) -> int:
    """Appelé par le hook : lit le payload, lance le worker détaché, rend la main tout de suite."""
    if os.environ.get(llm.CHILD_ENV) or not V.config()["capture"].get("enabled", True):
        return 0
    try:
        payload = json.loads(sys.stdin.read() or "{}")
    except ValueError:
        return 0
    transcript = payload.get("transcript_path") or ""
    session = payload.get("session_id") or "inconnue"
    cwd = payload.get("cwd") or os.getcwd()
    if not transcript or not os.path.isfile(transcript):
        return 0
    kb_parent = os.path.dirname(V.KB_DIR)
    logf = open(os.path.join(V.LOG_DIR, "capture-worker.log"), "a")
    subprocess.Popen([sys.executable, "-m", "kb", "capture-worker", event, transcript, session, cwd],
                     cwd=kb_parent, stdin=subprocess.DEVNULL, stdout=logf, stderr=logf, start_new_session=True,
                     env={**os.environ, "PYTHONPATH": kb_parent})
    return 0


def worker_entry(event: str, transcript: str, session: str, cwd: str) -> int:
    lock_path = os.path.join(V.STATE_DIR, f"capture-{re.sub(r'[^A-Za-z0-9-]', '', session)[:40]}.lock")
    fd = open(lock_path, "w")
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return 0  # un worker traite déjà cette session ; le prochain Stop reprendra
    try:
        print(f"{V.now_str()} {process(event, transcript, session, cwd)}", flush=True)
    except Exception as e:  # ne jamais casser silencieusement : on journalise
        V.log("capture", f"ERREUR {type(e).__name__}: {e}")
        raise
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        fd.close()
        try:
            os.remove(lock_path)
        except OSError:
            pass
    return 0
