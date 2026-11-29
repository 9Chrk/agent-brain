#!/usr/bin/env python3
"""Faux serveur Ollama (POST /api/chat) imitant un petit modèle (type Haiku/qwen) pour tester Vault Keeper.
Réponses déterministes (hash du prompt) conformes au schéma, avec injection de défauts réalistes.
Env : FAULTS=1 active les défauts ; LOG=/chemin.jsonl journalise chaque requête.
PORT=0 demande un port libre et le serveur annonce le port sur stdout."""
import hashlib, json, os, re, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = os.environ.get("LOG", "/tmp/fake_llm.jsonl")
FAULTS = os.environ.get("FAULTS", "0") == "1"
DELAY = float(os.environ.get("DELAY", "0.05"))

KEYWORDS = [  # mot-clé -> (dossier probable, type, tag)
    (r"facture|montant ttc|iban", "Administratif", "note", "facture"),
    (r"examen|partiel|annales", "Examens", "note", "examen"),
    (r"\btd\b|exercice|corrig", "Exercices", "note", "exercice"),
    (r"journal|aujourd'hui|humeur", "Journal", "journal", "journal"),
    (r"recette|ingr[ée]dients", "Recettes", "note", "recette"),
    (r"meeting|attendees|roadmap|subject:", "Pro", "note", "reunion"),
    (r"cours|chapitre|d[ée]finition|th[ée]or[èe]me", "Cours", "fiche", "cours"),
]

def h(s):
    return int(hashlib.sha256(s.encode()).hexdigest(), 16)

def fill(schema, key=""):
    t = schema.get("type")
    if "enum" in schema:
        return schema["enum"][0]
    if t == "object":
        return {k: fill(v, k) for k, v in schema.get("properties", {}).items()}
    if t == "array":
        return []
    if t == "number" or t == "integer":
        return 0.8
    if t == "boolean":
        return False
    return "ok"

def allowed_folders(prompt, schema):
    props = schema.get("properties", {})
    if "folder" in props and "enum" in props["folder"]:
        return props["folder"]["enum"]
    m = re.search(r"(?:dossiers?|folders?)[^\n]*?:\s*([^\n]+)", prompt, re.I)
    return [x.strip(" `\"'") for x in m.group(1).split(",")] if m else []

def respond(schema, system, prompt):
    props = schema.get("properties", {})
    low = prompt.lower()
    seed = h(prompt)
    kind = "generic"
    out = fill(schema)
    if "body" in props and "folder" in props:  # DistillOutput
        kind = "distill"
        folders = allowed_folders(system + "\n" + prompt, schema)
        folder, ntype, tag = "00-Inbox", "note", "divers"
        for pat, f, nt, tg in KEYWORDS:
            if re.search(pat, low):
                folder, ntype, tag = f, nt, tg
                break
        # fait correspondre au dossier autorisé le plus proche
        if folders:
            cand = [f for f in folders if folder.lower() in f.lower()]
            folder = cand[0] if cand else folders[0]
        first = next((l.strip("# ").strip() for l in prompt.splitlines() if l.strip().startswith("#")), None)
        title = (first or "Note " + str(seed % 10000))[:80]
        out.update({
            "title": title, "folder": folder, "note_type": ntype,
            "tags": [tag, "auto"], "summary": f"Résumé automatique de « {title} ».",
            "body": f"## {title}\n\n" + " ".join(prompt.split()[:120]) + "\n\n- Point clé 1\n- Point clé 2\n",
            "links": [], "confidence": round(0.55 + (seed % 45) / 100, 2),
            "rationale": "Mots-clés détectés dans le document.",
        })
        if FAULTS:
            r = seed % 100
            if r < 6: out["tags"] = ["#" + tag, "machine learning", "Déjà vu!", "a,b", "x" * 80]
            elif r < 9: out["folder"] = "Dossier-Inexistant"
            elif r < 11: out["note_type"] = "Type Bizarre !!"
            elif r < 13: out["confidence"] = 1.7
            elif r < 15: out["title"] = "../../../tmp/evil"
            elif r < 17: out["title"] = ""
    elif "documents" in props or "category" in props or "kind" in props:
        kind = "classify"
        en = len(re.findall(r"\b(the|and|meeting|action|budget)\b", low)) > len(re.findall(r"\b(le|la|et|les|des|cours)\b", low))
        out["lang"] = "en" if en else "fr"
        out["sensitivity"] = "private"
        kinds = (props.get("kind") or {}).get("enum")
        if kinds:
            pick = next((k for pat, _f, _t, k in KEYWORDS if re.search(pat, low) and k in kinds), None)
            out["kind"] = pick or kinds[seed % len(kinds)]
    return kind, out

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(b'{"models":[{"name":"m"}]}')
    def do_POST(self):
        n = int(self.headers.get("content-length", 0))
        body = json.loads(self.rfile.read(n) or b"{}")
        msgs = body.get("messages", [])
        system = next((m["content"] for m in msgs if m["role"] == "system"), "")
        prompt = next((m["content"] for m in msgs if m["role"] == "user"), "")
        schema = body.get("format") or {}
        time.sleep(DELAY)
        kind, out = respond(schema, system, prompt) if isinstance(schema, dict) else ("freeform", {})
        seed = h(prompt)
        fault = None
        if FAULTS:
            r = (seed >> 8) % 100
            if r < 3: fault = "http500"
            elif r < 5: fault = "http429"
            elif r < 8: fault = "bad_json"
            elif r < 10: fault = "prose_json"
            elif r < 11: fault = "slow"
        rec = {"t": time.time(), "kind": kind, "fault": fault, "schema_keys": sorted((schema.get("properties") or {}).keys()) if isinstance(schema, dict) else [],
               "prompt_chars": len(prompt), "system_chars": len(system), "prompt_head": prompt[:300], "system_head": system[:300], "out": out}
        with open(LOG, "a") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        if fault == "http500":
            self.send_response(500); self.end_headers(); self.wfile.write(b'{"error":"model crashed"}'); return
        if fault == "http429":
            self.send_response(429); self.end_headers(); self.wfile.write(b'{"error":"rate limited"}'); return
        if fault == "slow": time.sleep(8)
        content = json.dumps(out, ensure_ascii=False)
        if fault == "bad_json": content = content[: len(content) // 2]
        if fault == "prose_json": content = "Voici le résultat demandé :\n```json\n" + content + "\n```\nJ'espère que cela vous aide !"
        resp = {"model": body.get("model"), "message": {"role": "assistant", "content": content},
                "prompt_eval_count": max(1, len(prompt) // 4), "eval_count": max(1, len(content) // 4), "done": True}
        data = json.dumps(resp).encode()
        self.send_response(200); self.send_header("content-type", "application/json"); self.send_header("content-length", str(len(data))); self.end_headers(); self.wfile.write(data)

if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", int(os.environ.get("PORT", "11434"))), H) as server:
        print(server.server_port, flush=True)
        server.serve_forever()
