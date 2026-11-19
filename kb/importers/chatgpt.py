"""Import d'un export ChatGPT (.zip ou conversations.json).

- Suit le fil affiché (current_node → racine), pas les branches abandonnées.
- Anti-doublon par id de conversation + update_time : une conversation modifiée
  est ré-archivée, une conversation inchangée est ignorée.
- Transcripts bruts → PersonalVault/99-Archives/chatgpt/ (e-mails et téléphones de particuliers masqués).
- distill_new=True : chaque conversation nouvelle ou modifiée est distillée par le LLM
  en note structurée dans le bon coffre (ou mise en file d'attente).
"""
from __future__ import annotations

import datetime
import json
import os
import re
import tempfile
import zipfile

from .. import ingest, llm
from .. import vaultlib as V

ARCHIVE_DIR = "99-Archives/chatgpt"
GENERIC_MAIL = re.compile(r"^(info|sales|contact|hello|support|accueil|courrier|admin|noreply|no-reply|team|office|secretariat)", re.I)


def _redact(t: str) -> str:
    t = re.sub(r"([A-Za-z0-9._%+-]+)@([A-Za-z0-9.-]+\.[a-z]{2,})",
               lambda m: m.group(0) if GENERIC_MAIL.match(m.group(1)) else f"[e-mail masqué]@{m.group(2)}", t)
    t = re.sub(r"\+32 ?4\d{2}( ?\d{2}){3}|\b04\d{2}( ?\d{2}){3}\b", "[tél. masqué]", t)
    return V.scrub(t)


def _text(msg: dict) -> str:
    ct = msg.get("content") or {}
    out = []
    for p in ct.get("parts") or []:
        if isinstance(p, str):
            out.append(p)
        elif isinstance(p, dict):
            out.append("[image]" if p.get("content_type") == "image_asset_pointer" else p.get("text", ""))
    if ct.get("content_type") == "code" and ct.get("text"):
        out.append("```\n" + ct["text"][:2000] + "\n```")
    s = "\n".join(x for x in out if x).strip()
    s = re.sub(r"[^]*|filecite\S*|turn\d+file\d+\S*", "", s)  # artefacts de citations
    return s


def render_conversation(conv: dict) -> str:
    mp, node, chain = conv.get("mapping", {}), conv.get("current_node"), []
    while node and node in mp:
        chain.append(mp[node])
        node = mp[node].get("parent")
    lines = []
    for n in reversed(chain):
        m = n.get("message")
        if not m or m["author"]["role"] not in ("user", "assistant"):
            continue
        if (m.get("metadata") or {}).get("is_visually_hidden_from_conversation"):
            continue
        t = _text(m)
        if t:
            lines.append(f"### {'JAWAD' if m['author']['role'] == 'user' else 'GPT'}\n{t}")
    return _redact("\n\n".join(lines))


def _load(path: str):
    if path.endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            name = next(n for n in z.namelist() if n.endswith("conversations.json"))
            with z.open(name) as f:
                return json.load(f)
    return json.load(open(path, encoding="utf-8"))


def import_export(path: str, distill_new: bool = False) -> str:
    convs = _load(path)
    st = V.load_state("chatgpt")
    seen = st.setdefault("conversations", {})
    new = updated = same = queued = 0
    for c in sorted(convs, key=lambda x: x.get("create_time") or 0):
        cid = c.get("conversation_id") or c.get("id")
        ut = c.get("update_time") or 0
        prev = seen.get(cid)
        if prev and prev.get("update_time") == ut:
            same += 1
            continue
        body = render_conversation(c)
        if body.count("### JAWAD") < 1:
            continue
        date = datetime.datetime.fromtimestamp(c.get("create_time") or 0).strftime("%Y-%m-%d")
        title = c.get("title") or "Sans titre"
        rel = (prev or {}).get("rel") or f"{ARCHIVE_DIR}/{date} {V.slugify(title, 60)}"
        V.atomic_write(os.path.join(V.vault_path("PersonalVault"), rel + ".md"),
                       V.build_frontmatter({"title": title, "type": "archive", "tags": ["archive", "chatgpt"],
                                            "source": f"chatgpt {cid}", "created": date, "updated": V.today()})
                       + f"# {title} ({date})\n\n{body}\n")
        seen[cid] = {"update_time": ut, "rel": rel, "title": title}
        if prev:
            updated += 1
        else:
            new += 1
        if distill_new:
            payload = {"raw_rel": rel, "source": f"ChatGPT « {title} » ({date})",
                       "hint": "C'est une conversation ChatGPT : extrais le savoir utile, les décisions et l'état final, pas le dialogue."}
            try:
                ingest.run_distill_job(payload)
            except llm.LLMUnavailable as e:
                llm.enqueue("distill", payload, str(e))
                queued += 1
        V.save_state("chatgpt", st)
    V.save_state("chatgpt", st)
    msg = f"{new} nouvelles, {updated} mises à jour, {same} inchangées" + (f", {queued} distillations en attente" if queued else "")
    V.log("chatgpt", msg)
    return msg


def seed_from_export(path: str, archive_rel_dir: str) -> int:
    """Marque comme déjà importées les conversations archivées à la main (évite les doublons)."""
    convs = _load(path)
    st = V.load_state("chatgpt")
    seen = st.setdefault("conversations", {})
    root = os.path.join(V.vault_path("PersonalVault"), archive_rel_dir)
    files = {f: f for f in os.listdir(root)} if os.path.isdir(root) else {}
    n = 0
    for c in convs:
        date = datetime.datetime.fromtimestamp(c.get("create_time") or 0).strftime("%Y-%m-%d")
        slug = re.sub(r"[^A-Za-z0-9]+", "-", c.get("title") or "")[:40]
        f = files.get(f"{date}_{slug}.md")
        if f:
            seen[c.get("conversation_id") or c["id"]] = {"update_time": c.get("update_time") or 0,
                                                         "rel": f"{archive_rel_dir}/{f[:-3]}", "title": c.get("title")}
            n += 1
    V.save_state("chatgpt", st)
    return n
