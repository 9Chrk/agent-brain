"""Worker asynchrone de traitement de la file SQLite.

- Récupère les tâches 'pending' / 'retry' de `runtime/queue.sqlite`.
- Extrait le segment de transcription depuis le spool persistant.
- Appelle Ollama (Qwen 2.5 7B) avec le schéma strict V2.
- Valide déterministement les faits (seuls les faits confirmés sont consolidés).
- Écrit de manière atomique dans Obsidian (AgentMemory, PersonalVault).
- Met à jour le statut du job (completed, retry, failed).
"""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Dict, List, Optional, Tuple

from . import hook, llm, queue
from . import vaultlib as V

SCHEMA_V2 = {
    "type": "object",
    "properties": {
        "facts": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "type": {
                        "type": "string",
                        "enum": [
                            "architecture_decision",
                            "technical_constraint",
                            "business_rule",
                            "resolved_bug",
                            "user_preference",
                            "project_milestone",
                            "open_task",
                            "reference",
                        ],
                    },
                    "status": {
                        "type": "string",
                        "enum": ["confirmed", "hypothesis", "deprecated", "superseded", "needs_review"],
                    },
                    "title": {"type": "string"},
                    "content": {"type": "string"},
                    "rationale": {"type": "string"},
                    "source_refs": {"type": "array", "items": {"type": "string"}},
                    "supersedes": {"type": "array", "items": {"type": "string"}},
                },
                "required": ["type", "status", "title", "content", "source_refs"],
            },
        },
        "recap": {
            "type": ["object", "null"],
            "properties": {
                "title": {"type": "string"},
                "summary": {"type": "string"},
                "decisions": {"type": "array", "items": {"type": "string"}},
                "next_steps": {"type": "array", "items": {"type": "string"}},
            },
            "required": ["title", "summary"],
        },
    },
    "required": ["facts"],
}


def parse_spool_transcript(path: str, max_lines: Optional[int] = None, min_line: int = 0) -> List[dict]:
    """Parse le fichier JSONL spooled et extrait les tours substantiels."""
    turns: List[dict] = []
    if not os.path.isfile(path):
        return turns

    try:
        with open(path, "r", encoding="utf-8", errors="ignore") as f:
            for i, line in enumerate(f):
                if max_lines is not None and i >= max_lines:
                    break
                if i < min_line:
                    continue
                line = line.strip()
                if not line:
                    continue
                try:
                    d = json.loads(line)
                except ValueError:
                    continue

                if d.get("type") not in ("user", "assistant"):
                    continue

                msg = d.get("message") or {}
                role = msg.get("role") or d.get("type")
                raw_content = msg.get("content")

                texts: List[str] = []
                tools: List[str] = []

                if isinstance(raw_content, str):
                    texts.append(raw_content)
                elif isinstance(raw_content, list):
                    for b in raw_content:
                        if not isinstance(b, dict):
                            continue
                        t = b.get("type")
                        if t == "text":
                            s = b.get("text", "")
                            s = re.sub(r"<system-reminder>[\s\S]*?</system-reminder>", "", s)
                            s = re.sub(r"<(command-[\w-]+|local-command-stdout)>[\s\S]*?</\1>", "", s).strip()
                            if s:
                                texts.append(s)
                        elif t == "tool_use":
                            inp = b.get("input") or {}
                            cmd = inp.get("command", "") or inp.get("path", "")
                            tools.append(f"{b.get('name')} {cmd}"[:150])

                text_body = "\n".join(texts).strip()
                if text_body or tools:
                    turns.append({"role": role, "text": text_body, "tools": tools})
    except Exception as e:
        V.log("worker", f"Erreur lecture spool {path}: {e}")

    return turns


def render_turns(turns: List[dict], max_chars: int = 15000) -> str:
    """Rend lisible les derniers tours pour Qwen sans exploser la fenêtre de contexte."""
    out = []
    for t in turns:
        who = "UTILISATEUR" if t["role"] == "user" else "ASSISTANT"
        body = t["text"]
        if t["role"] == "assistant" and len(body) > 1200:
            body = body[:1200] + " […]"
        if t["tools"]:
            body += "\n(outils: " + " | ".join(t["tools"][:4]) + ")"
        out.append(f"### {who}\n{body}")
    rendered = "\n\n".join(out)
    return rendered[-max_chars:]


def build_prompt(rendered_turns: str, project_id: str, is_final: bool) -> str:
    recap_inst = (
        "Fournis aussi un objet 'recap' synthétisant la session (100-250 mots, décisions et prochaines étapes)."
        if is_final
        else "Mets 'recap' à null (session en cours)."
    )

    return f"""Tu es l'archiviste technique de la mémoire Obsidian pour le projet '{project_id}'.
Tu analyses un extrait de session de développement.
Date : {V.today()}

# Consignes strictes :
1. Extrais UNIQUEMENT les connaissances RÉUTILISABLES pour de futurs agents :
   - 'architecture_decision' : décisions techniques durables avec justification.
   - 'resolved_bug' : bugs résolus avec la cause racine confirmée et la solution exacte.
   - 'technical_constraint' : contrainte système ou règle métier incontournable.
   - 'user_preference' : préférence explicite de Jawad sur sa manière de coder/travailler.
   - 'project_milestone' : jalon majeur (ex: release v1, passage en prod).
   - 'open_task' : tâche explicitement laissée en suspens à la fin.
2. Règle anti-hallucination :
   - 'status' doit être 'confirmed' UNIQUEMENT si le fait a été vérifié (code testé, commit validé).
   - Si c'est une simple hypothèse non vérifiée, mets 'status': 'hypothesis'.
   - Ne conserve JAMAIS de commits de routine ni de fautes de frappe corrigées en 30s.
3. 'source_refs' : cite au moins 1 mot-clé ou outil prouvant l'événement (ex: ['git commit 57ec5fa', 'test réussi']).
4. {recap_inst}

# Extrait de session :
{rendered_turns}
"""


def apply_fact(fact: dict, project_id: str, session_id: str) -> bool:
    """Consolide un fait dans Obsidian de manière déterministe et atomique."""
    status = fact.get("status")
    # Filtre strict : seules les connaissances confirmées sont écrites directement
    if status != "confirmed":
        return False

    ftype = fact.get("type")
    title = V.scrub(fact.get("title", "").strip())
    content = V.scrub(fact.get("content", "").strip())
    rationale = V.scrub(fact.get("rationale", "").strip())
    source_refs = [V.scrub(s) for s in fact.get("source_refs", [])]
    source_label = f"session {session_id[:8]} · {project_id}"

    if not title or not content:
        return False

    with V.vault_lock():
        if ftype == "resolved_bug":
            slug = V.slugify(title, 60)
            rel = f"03-Debug-Runbooks/{slug}"
            existing = V.resolve_note("AgentMemory", rel)
            body = (
                f"## Symptômes & Problème\n{title}\n\n"
                f"## Cause & Solution\n{content}\n\n"
                + (f"## Justification\n{rationale}\n\n" if rationale else "")
                + f"## Preuves & Références\n- " + "\n- ".join(source_refs or [source_label])
            )
            if existing:
                V.append_section(existing, f"Mise à jour — {V.today()}", body, source_label)
            else:
                V.create_note("AgentMemory", rel, title, body, ntype="runbook", tags=["runbook", project_id, "auto-capture"], source=source_label)
                V.add_index_link("AgentMemory", "00-Index/MEMORY", "Runbooks récents", rel, title, "Bug résolu")
            return True

        elif ftype == "architecture_decision":
            slug = V.slugify(title, 60)
            rel = f"02-Architecture/{slug}"
            existing = V.resolve_note("AgentMemory", rel)
            body = (
                f"## Contexte\n{rationale or title}\n\n"
                f"## Décision\n{content}\n\n"
                f"## Validation & Références\n- " + "\n- ".join(source_refs or [source_label])
            )
            if existing:
                V.append_section(existing, f"Complément — {V.today()}", body, source_label)
            else:
                V.create_note("AgentMemory", rel, title, body, ntype="note", tags=["architecture", project_id, "auto-capture"], source=source_label)
                V.add_index_link("AgentMemory", "00-Index/MEMORY", "Décisions d'architecture", rel, title, "Décision")
            return True

        elif ftype in ("technical_constraint", "business_rule", "project_milestone", "open_task"):
            if hook.is_ephemeral(project_id):
                return False  # dossier jetable : pas de fiche projet poubelle
            proj_note = hook.find_project_note(project_id)
            if not proj_note:
                proj_note = V.create_note(
                    "AgentMemory", f"01-Projets/{project_id}", project_id,
                    f"> Fiche de suivi du projet `{project_id}`.\n\n## Contraintes & Règles\n\n## Jalons\n\n## Tâches ouvertes\n",
                    ntype="projet", tags=["projet", project_id]
                )

            sec_map = {
                "technical_constraint": "Contraintes & Règles",
                "business_rule": "Contraintes & Règles",
                "project_milestone": "Jalons",
                "open_task": "Tâches ouvertes",
            }
            sec_name = sec_map.get(ftype, "Notes diverses")
            bullet_text = f"**{title}** : {content}"
            V.append_bullet(proj_note, sec_name, bullet_text, source_label)
            return True

        elif ftype == "user_preference":
            pref_note = V.resolve_note("PersonalVault", "03-Ressources/profil-et-preferences")
            if pref_note:
                V.append_bullet(pref_note, "Préférences techniques (auto)", f"**{title}** : {content}", source_label)
                return True

    return False


def apply_recap(recap: Optional[dict], project_id: str, session_id: str) -> None:
    """Enregistre un récapitulatif de session dans AgentMemory/05-Sessions/."""
    if not recap or not recap.get("title") or not recap.get("summary"):
        return

    title = V.scrub(recap["title"].strip())
    summary = V.scrub(recap["summary"].strip())
    decisions = [V.scrub(d) for d in recap.get("decisions", [])]
    next_steps = [V.scrub(ns) for ns in recap.get("next_steps", [])]

    today_str = V.today()
    month_dir = today_str[:7]
    slug = V.slugify(title, 50)
    rel = f"05-Sessions/{month_dir}/{today_str}-{slug}"

    body = f"## Résumé\n{summary}\n"
    if decisions:
        body += "\n## Décisions prises\n" + "\n".join(f"- {d}" for d in decisions) + "\n"
    if next_steps:
        body += "\n## Prochaines étapes\n" + "\n".join(f"- [ ] {ns}" for ns in next_steps) + "\n"

    source_label = f"session {session_id[:8]} · {project_id}"
    with V.vault_lock():
        existing = V.resolve_note("AgentMemory", rel)
        if not existing:
            V.create_note(
                "AgentMemory", rel, title, body,
                ntype="session", tags=["session", project_id, "auto-capture"],
                source=source_label
            )
            # Lien dans la fiche projet
            proj_note = hook.find_project_note(project_id)
            if proj_note:
                V.append_bullet(proj_note, "Sessions récentes", f"[[{rel}|{title}]]", source_label)


def process_single_job(job: dict) -> bool:
    """Traite un job extrait de la file SQLite."""
    job_id = job["job_id"]
    session_id = job["session_id"]
    project_id = job["project_id"]
    source_path = job["source_path"]
    cursor = job.get("source_cursor")
    event_type = job.get("event_type", "checkpoint")
    is_final = event_type in ("SessionEnd", "session-end", "PreCompact")

    # Incrémental : seuls les tours depuis le dernier job traité de la session (+ petit recouvrement
    # pour le contexte). Avant, chaque Stop renvoyait toute la session au LLM → doublons et lenteur.
    # Le récap final, lui, voit toute la fin de session.
    prev = 0 if is_final else queue.last_completed_cursor(session_id, before=cursor)
    turns = parse_spool_transcript(source_path, max_lines=cursor, min_line=max(0, prev - 6))
    if len(turns) < 2 and not is_final:
        # Moins de 2 tours significatifs : rien de durable à extraire
        queue.mark_completed(job_id)
        return True

    rendered = render_turns(turns)
    prompt = build_prompt(rendered, project_id, is_final)

    try:
        # Inférence locale sur Qwen 2.5 7B avec schéma strict GBNF
        result = llm.call_json(prompt, SCHEMA_V2, model="qwen2.5:7b", timeout_s=180)
    except Exception as e:
        queue.mark_retry(job_id, f"Erreur inférence: {e}")
        V.log("worker", f"Job {job_id} échoué : {e}")
        return False

    facts = result.get("facts", [])
    consolidated_count = 0
    for f in facts:
        if apply_fact(f, project_id, session_id):
            consolidated_count += 1

    if is_final:
        apply_recap(result.get("recap"), project_id, session_id)

    queue.mark_completed(job_id)
    V.log("worker", f"Job {job_id} terminé avec succès ({consolidated_count} fait(s) consolidé(s))")
    return True


def run_worker(max_jobs: int = 10) -> int:
    """Boucle principale du worker : traite les tâches en attente une par une."""
    processed = 0
    while processed < max_jobs:
        job = queue.fetch_next_job()
        if not job:
            break
        ok = process_single_job(job)
        if ok:
            processed += 1
    return processed
