"""Bibliothèque commune du pipeline de connaissances.

Toute écriture dans un coffre passe par ici : verrou global, écriture atomique,
filtrage des secrets, en-tête YAML normalisé, ajout daté sans réécriture.
Compatible Python 3.9 (python3 système utilisé par launchd).
"""
from __future__ import annotations

import contextlib
import datetime as _dt
import fcntl
import json
import os
import re
import tempfile
import unicodedata
from typing import Dict, Iterator, List, Optional, Tuple

KB_DIR = os.path.dirname(os.path.abspath(__file__))
CONFIG_PATH = os.path.join(KB_DIR, "config.json")
STATE_DIR = os.path.join(KB_DIR, "state")
LOG_DIR = os.path.join(os.path.expanduser("~"), ".agents", "logs")
LOCK_PATH = os.path.join(STATE_DIR, "vault.lock")

os.makedirs(STATE_DIR, exist_ok=True)
os.makedirs(LOG_DIR, exist_ok=True)


# ---------------------------------------------------------------- config / log
_CONFIG: Optional[dict] = None


def config() -> dict:
    global _CONFIG
    if _CONFIG is None:
        with open(CONFIG_PATH, encoding="utf-8") as f:
            _CONFIG = json.load(f)
    return _CONFIG


def vault_path(name: str) -> str:
    return os.path.expanduser(config()["vaults"][name]["path"])


def vault_names() -> List[str]:
    return list(config()["vaults"].keys())


def log(component: str, msg: str) -> None:
    line = f"{_dt.datetime.now():%Y-%m-%d %H:%M:%S} [{component}] {msg}\n"
    with open(os.path.join(LOG_DIR, "kb.log"), "a", encoding="utf-8") as f:
        f.write(line)


def today() -> str:
    return _dt.date.today().isoformat()


def now_str() -> str:
    return _dt.datetime.now().strftime("%Y-%m-%d %H:%M")


# ---------------------------------------------------------------- state
def load_state(name: str) -> dict:
    p = os.path.join(STATE_DIR, f"{name}.json")
    try:
        with open(p, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def save_state(name: str, data: dict) -> None:
    atomic_write(os.path.join(STATE_DIR, f"{name}.json"), json.dumps(data, indent=1, ensure_ascii=False))


# ---------------------------------------------------------------- locking / io
@contextlib.contextmanager
def vault_lock(timeout_s: float = 60) -> Iterator[None]:
    """Verrou inter-processus : un seul rédacteur à la fois sur les coffres."""
    import time

    fd = open(LOCK_PATH, "w")
    deadline = time.time() + timeout_s
    while True:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            break
        except BlockingIOError:
            if time.time() > deadline:
                fd.close()
                raise TimeoutError("verrou des coffres occupé")
            time.sleep(0.2)
    try:
        yield
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        fd.close()


def atomic_write(path: str, content: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".kb-", suffix=".tmp")
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(content)
    os.replace(tmp, path)


def write_if_changed(path: str, content: str) -> bool:
    try:
        with open(path, encoding="utf-8") as f:
            if f.read() == content:
                return False
    except OSError:
        pass
    atomic_write(path, content)
    return True


def read(path: str) -> str:
    with open(path, encoding="utf-8", errors="ignore") as f:
        return f.read()


# ---------------------------------------------------------------- secrets
def _secret_res() -> List[re.Pattern]:
    return [re.compile(p) for p in config().get("secrets_regex", [])]


def find_secrets(text: str) -> List[str]:
    hits = []
    for rx in _secret_res():
        for m in rx.finditer(text):
            hits.append(m.group(0)[:12] + "…")
    return hits


def scrub(text: str) -> str:
    for rx in _secret_res():
        text = rx.sub("[secret masqué]", text)
    return text


# ---------------------------------------------------------------- frontmatter
FM_RE = re.compile(r"\A---\n([\s\S]*?)\n---\n?")


def split_frontmatter(text: str) -> Tuple[Dict[str, str], str, str]:
    """Retourne (champs simples, bloc brut, corps). Parseur YAML minimal (clé: valeur)."""
    m = FM_RE.match(text)
    if not m:
        return {}, "", text
    fields: Dict[str, str] = {}
    for line in m.group(1).splitlines():
        mm = re.match(r"^([A-Za-z_][\w-]*)\s*:\s*(.*)$", line)
        if mm:
            fields[mm.group(1)] = mm.group(2).strip()
    return fields, m.group(0), text[m.end():]


def _yaml_value(v) -> str:
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(str(x) for x in v) + "]"
    s = str(v)
    if re.search(r"[:#\[\]{}]|^\s|\s$", s):
        return json.dumps(s, ensure_ascii=False)
    return s


def build_frontmatter(fields: dict) -> str:
    lines = ["---"] + [f"{k}: {_yaml_value(v)}" for k, v in fields.items() if v not in (None, "", [])] + ["---", ""]
    return "\n".join(lines)


# ---------------------------------------------------------------- paths / notes
def slugify(text: str, maxlen: int = 70) -> str:
    text = unicodedata.normalize("NFC", text).strip()
    text = re.sub(r"[\\/:*?\"<>|#^\[\]]+", " ", text)
    text = re.sub(r"\s+", " ", text).strip(" .")
    return text[:maxlen].rstrip() or "note"


def nfc(s: str) -> str:
    return unicodedata.normalize("NFC", s)


def iter_notes(vault: str, skip_hidden: bool = True) -> Iterator[Tuple[str, str]]:
    """(chemin absolu, chemin relatif sans .md) pour chaque note du coffre."""
    root = vault_path(vault) if not os.path.isabs(vault) else vault
    for dirpath, dirs, files in os.walk(root):
        if skip_hidden:
            dirs[:] = [d for d in dirs if not d.startswith(".")]
        for f in files:
            if f.endswith(".md") and not f.startswith("."):
                full = os.path.join(dirpath, f)
                yield full, os.path.relpath(full, root)[:-3]


def folder_allowed(vault: str, rel_path: str) -> bool:
    top = rel_path.split("/")[0]
    folders = config()["vaults"][vault].get("folders")
    if folders is None:  # ULBVault : arborescence BAx/... libre
        return re.match(r"^BA\d/", rel_path) is not None
    return top in folders


def resolve_note(vault: str, rel: str) -> Optional[str]:
    """Résout un chemin relatif (avec ou sans .md, NFC/NFD) vers un fichier existant."""
    rel = rel.strip().strip("/")
    if rel.endswith(".md"):
        rel = rel[:-3]
    root = vault_path(vault)
    cand = os.path.join(root, rel + ".md")
    if os.path.isfile(cand):
        return cand
    target = nfc(rel).lower()
    for full, r in iter_notes(vault):
        if nfc(r).lower() == target:
            return full
    return None


def create_note(vault: str, rel_path: str, title: str, body: str, ntype: str = "note",
                tags: Optional[List[str]] = None, source: str = "", extra: Optional[dict] = None,
                links: Optional[List[str]] = None) -> str:
    """Crée une note conforme au schéma. Si elle existe déjà, ajoute le corps en section datée."""
    if not folder_allowed(vault, rel_path):
        raise ValueError(f"dossier non autorisé par la config : {vault}/{rel_path}")
    full = os.path.join(vault_path(vault), rel_path if rel_path.endswith(".md") else rel_path + ".md")
    body = scrub(body).strip()
    if os.path.exists(full):
        append_section(full, title=f"Ajout du {today()}", body=body, source=source)
        return full
    fm = {"title": title, "type": ntype, "tags": tags or [ntype], "source": source,
          "created": today(), "updated": today()}
    if extra:
        fm.update(extra)
    nav = ["[[00-Index/MEMORY]]"] + [f"[[{l}]]" for l in (links or []) if l]
    content = build_frontmatter(fm) + f"# {title}\nRetour : {' · '.join(nav)}\n\n{body}\n"
    atomic_write(full, content)
    log("vaultlib", f"note créée {vault}/{rel_path}")
    return full


def _touch_updated(text: str) -> str:
    fields, raw, body = split_frontmatter(text)
    if not raw:
        return text
    if "updated:" in raw:
        raw = re.sub(r"^updated:.*$", f"updated: {today()}", raw, count=1, flags=re.M)
    else:
        raw = raw.rstrip("\n")[:-3] + f"updated: {today()}\n---\n"
    return raw + body


def append_section(path: str, title: str, body: str, source: str = "") -> None:
    """Ajoute une section datée en fin de note (jamais de réécriture du contenu existant)."""
    text = read(path)
    body = scrub(body).strip()
    squash = lambda s: re.sub(r"\s+", " ", s).strip()
    if body and squash(body) in squash(text):
        return  # contenu déjà présent : on n'ajoute pas de doublon
    src = f"\n*Source : {source}*" if source else ""
    block = f"\n\n## {title}{src}\n\n{body}\n"
    atomic_write(path, _touch_updated(text.rstrip("\n")) + block)


def _norm_bullet(s: str) -> str:
    s = re.sub(r"^\s*[-*]\s*(\d{4}-\d{2}-\d{2}\s*[:—-]\s*)?", "", s)
    return re.sub(r"\W+", " ", nfc(s).lower()).strip()


def is_duplicate(text: str, existing: str, threshold: float = 0.82) -> bool:
    import difflib

    t = _norm_bullet(text)
    if not t:
        return True
    for line in existing.splitlines():
        e = _norm_bullet(line)
        if e and (t == e or t in e or difflib.SequenceMatcher(None, t, e).ratio() >= threshold):
            return True
    return False


def append_bullet(path: str, section: str, bullet: str, source: str = "") -> bool:
    """Ajoute une puce datée sous `## section` (créée si absente). Retourne False si doublon."""
    text = read(path)
    bullet = scrub(bullet).strip()
    if is_duplicate(bullet, text):
        return False
    src = f" *(via {source})*" if source else ""
    line = f"- {today()} : {bullet}{src}"
    header = f"## {section}"
    if header in text:
        idx = text.index(header) + len(header)
        nxt = re.search(r"\n## ", text[idx:])
        end = idx + nxt.start() if nxt else len(text)
        new = text[:end].rstrip("\n") + "\n" + line + "\n" + ("\n" + text[end:].lstrip("\n") if nxt else "")
    else:
        new = text.rstrip("\n") + f"\n\n{header}\n{line}\n"
    atomic_write(path, _touch_updated(new))
    return True


def add_index_link(vault: str, index_rel: str, section: str, link_rel: str, label: str, desc: str = "") -> bool:
    """Ajoute `- [[link|label]] — desc` dans une section d'index si le lien n'y est pas déjà."""
    path = resolve_note(vault, index_rel)
    if not path:
        return False
    text = read(path)
    if f"[[{link_rel}" in text:
        return False
    line = f"- [[{link_rel}|{label}]]" + (f" — {desc}" if desc else "")
    header = f"## {section}"
    if header in text:
        idx = text.index(header) + len(header)
        nxt = re.search(r"\n## ", text[idx:])
        end = idx + nxt.start() if nxt else len(text)
        text = text[:end].rstrip("\n") + "\n" + line + "\n" + ("\n" + text[end:].lstrip("\n") if nxt else "")
    else:
        text = text.rstrip("\n") + f"\n\n{header}\n{line}\n"
    atomic_write(path, text)
    return True


def vault_catalog(vault: str, max_items: int = 400) -> List[str]:
    """Liste compacte des notes (chemin relatif) pour donner au LLM les cibles existantes."""
    out = []
    for _, rel in iter_notes(vault):
        if rel.startswith(("99-Archives", "00-Index/AUTO")) or "/_template/" in rel:
            continue
        out.append(rel)
    return sorted(out)[:max_items]
