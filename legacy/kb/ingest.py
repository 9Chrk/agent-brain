"""Ingestion du dossier de dépôt (~/Inbox-Obsidian) vers les coffres.

Pipeline : empreinte (anti-doublon) → règles déterministes (config.routing) →
conversion en texte → archive brute (PersonalVault/99-Archives/inbox) →
LLM « distillation » en note structurée (vault/dossier/titre imposés par le
schéma et validés) → index. Le fichier source est déplacé dans _traite/.
"""
from __future__ import annotations

import hashlib
import os
import re
import shutil
from typing import Optional

from . import capture, convert, llm
from . import vaultlib as V

DISTILL_SCHEMA = {
    "type": "object",
    "properties": {
        "vault": {"type": "string", "enum": ["AgentMemory", "PersonalVault", "ULBVault"]},
        "path": {"type": "string", "description": "Chemin relatif de la note à créer (dossier autorisé + titre distinctif), ou chemin EXACT d'une note existante à compléter"},
        "title": {"type": "string"},
        "type": {"type": "string", "enum": ["note", "fiche", "projet", "runbook", "synthese"]},
        "tags": {"type": "array", "items": {"type": "string"}},
        "body_markdown": {"type": "string", "description": "Contenu structuré (titres ##, listes, tableaux), dense, sans bavardage"},
        "index_desc": {"type": "string", "description": "Résumé d'une ligne pour l'index"},
        "facts": capture.SCHEMA["properties"]["facts"],
        "confidence": {"type": "number"},
    },
    "required": ["vault", "path", "title", "type", "tags", "body_markdown", "index_desc", "facts", "confidence"],
}


def _inbox() -> str:
    d = os.path.expanduser(V.config()["routing"]["inbox_dir"])
    for sub in ("", "_traite", "_ignore"):
        os.makedirs(os.path.join(d, sub), exist_ok=True)
    readme = os.path.join(d, "LISEZ-MOI.txt")
    if not os.path.exists(readme):
        open(readme, "w").write("Dépose ici n'importe quel fichier (PDF, Word, Markdown, texte, export ChatGPT .zip/.json…).\n"
                                "Il sera classé automatiquement dans tes coffres Obsidian (kb ingest), puis déplacé dans _traite/.\n")
    return d


def _sha(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _move(path: str, sub: str) -> None:
    dest_dir = os.path.join(_inbox(), sub, V.today()[:7])
    os.makedirs(dest_dir, exist_ok=True)
    dest = os.path.join(dest_dir, os.path.basename(path))
    if os.path.exists(dest):
        base, ext = os.path.splitext(dest)
        dest = f"{base}-{V.now_str().replace(' ', '_').replace(':', '')}{ext}"
    shutil.move(path, dest)


def archive_raw(name: str, text: str, source: str) -> str:
    rel = f"99-Archives/inbox/{V.today()[:7]}/{V.slugify(os.path.splitext(name)[0])}"
    full = os.path.join(V.vault_path("PersonalVault"), rel + ".md")
    if not os.path.exists(full):
        V.atomic_write(full, V.build_frontmatter({"title": name, "type": "archive", "tags": ["archive", "inbox"],
                                                   "source": source, "created": V.today()})
                       + f"# {name}\n\n{V.scrub(text)}\n")
    return rel


def distill(text: str, source: str, hint: str = "", forced: Optional[dict] = None) -> str:
    """Transforme un texte brut en note structurée. Lève llm.LLMUnavailable si pas de LLM."""
    cfg = V.config()
    vaults = "\n".join(f"- {n} : {v['role']} Dossiers : " +
                       (", ".join(f"{k} ({m['desc']})" for k, m in v['folders'].items()) if v.get('folders') else "BAx/THEME/<CODE titre>/Notes-IA/")
                       for n, v in cfg["vaults"].items())
    catalog = "\n".join(f"## {n}\n" + "\n".join(V.vault_catalog(n, 200 if n != "ULBVault" else 0) or
                                                   sorted({'/'.join(r.split('/')[:3]) for r in V.vault_catalog(n, 2000) if r.count('/') >= 2}))
                        for n in V.vault_names())
    constraint = f"\nCONTRAINTE : vault={forced['vault']}, dossier={forced['folder']}." if forced else ""
    prompt = f"""Tu ranges un document dans les coffres Obsidian de Jawad. Date : {V.today()}. Source : {source}. {hint}{constraint}
# Coffres
{vaults}
# Règles
- Choisis le bon coffre et un dossier AUTORISÉ. Si une note existante du catalogue traite exactement du sujet, donne son chemin exact (le contenu y sera ajouté en section datée).
- Titre distinctif (plusieurs mots, pas « notes » / « setup »). Corps en français, structuré, dense : faits, chiffres, décisions, étapes, TODO. Pas de remplissage, rien d'inventé.
- Jamais de secrets (mots de passe, tokens, IBAN, n° national) ni coordonnées de tiers.
- `facts` : faits durables sur Jawad (préférences, objectifs, contraintes) tirés du document, sinon liste vide.
- `confidence` < 0.7 si le classement est incertain.
# Catalogue
{catalog}
# Document
{V.scrub(text)[:cfg['capture']['max_transcript_chars']]}
"""
    recap_model = cfg["capture"].get("recap_model") or cfg["capture"].get("ollama_model", "qwen2.5:7b")
    r = llm.call_json(prompt, DISTILL_SCHEMA, model=recap_model)
    return write_distilled(r, source)


def write_distilled(r: dict, source: str) -> str:
    vault, path = r["vault"], r["path"].strip().strip("/")
    if path.endswith(".md"):
        path = path[:-3]
    with V.vault_lock():
        existing = V.resolve_note(vault, path)
        if r.get("confidence", 0) < V.config()["capture"]["min_confidence"] or not (existing or V.folder_allowed(vault, path)):
            vault, path = "PersonalVault", f"00-Inbox/{V.slugify(r['title'])}"
            r["tags"] = list(r.get("tags", [])) + ["a-valider"]
            existing = V.resolve_note(vault, path)
        if existing:
            V.append_section(existing, f"{r['title']} ({V.today()})", r["body_markdown"], source)
            full = existing
        else:
            if vault == "ULBVault" and "/Notes-IA/" not in path and "/ChatGPT/" not in path:
                parts = path.split("/")
                path = "/".join(parts[:3] + ["Notes-IA"] + parts[3:])
            full = V.create_note(vault, path, r["title"], r["body_markdown"], ntype=r["type"],
                                 tags=list(dict.fromkeys(r.get("tags", []) + ["auto-capture"])), source=source)
            if vault != "ULBVault" and not path.startswith("00-Inbox"):
                V.add_index_link(vault, "00-Index/MEMORY", "Ajouts automatiques", path, r["title"], r.get("index_desc", ""))
        capture.apply_facts(r.get("facts") or [], source)
    V.log("ingest", f"distillé → {vault}/{path}")
    return f"{vault}/{path}"


def run_distill_job(payload: dict) -> None:
    text = V.read(os.path.join(V.vault_path("PersonalVault"), payload["raw_rel"] + ".md"))
    distill(text, payload["source"], payload.get("hint", ""), payload.get("forced"))


def process_file(path: str) -> str:
    name = os.path.basename(path)
    st = V.load_state("ingest")
    digest = _sha(path)
    if digest in st.get("seen", {}):
        _move(path, "_traite")
        return f"{name} : déjà ingéré ({st['seen'][digest]})"
    action, forced = "llm", None
    for rule in V.config()["routing"]["rules"]:
        if re.search(rule["pattern"], name, re.I):
            action = rule["action"]
            if action == "route":
                forced = {"vault": rule["vault"], "folder": rule["folder"]}
            break
    if action == "skip":
        _move(path, "_ignore")
        return f"{name} : ignoré (règle)"
    if action == "import-chatgpt":
        from .importers import chatgpt
        res = chatgpt.import_export(path, distill_new=True)
        result = f"import ChatGPT : {res}"
    else:
        text = convert.to_text(path)
        if len(text.strip()) < 30:
            _move(path, "_ignore")
            return f"{name} : pas de texte exploitable"
        source = f"inbox · {name}"
        raw_rel = archive_raw(name, text, source)
        if not V.config()["capture"].get("enabled", True):
            result = f"archivé ({raw_rel}), capture LLM en pause"
        else:
            try:
                result = distill(text, source, forced=forced)
            except llm.LLMUnavailable as e:
                llm.enqueue("distill", {"raw_rel": raw_rel, "source": source, "forced": forced}, str(e))
                result = f"archivé ({raw_rel}), distillation en file d'attente"
    st.setdefault("seen", {})[digest] = f"{V.today()} {name}"
    V.save_state("ingest", st)
    _move(path, "_traite")
    return f"{name} → {result}"


def run() -> list:
    d = _inbox()
    out = []
    for name in sorted(os.listdir(d)):
        p = os.path.join(d, name)
        if name.startswith((".", "_")) or name == "LISEZ-MOI.txt" or not os.path.isfile(p):
            continue
        try:
            out.append(process_file(p))
        except Exception as e:  # un fichier problématique ne bloque pas les autres
            V.log("ingest", f"ERREUR {name}: {type(e).__name__}: {e}")
            out.append(f"{name} : ERREUR {e}")
    for line in out:
        V.log("ingest", line)
    return out
