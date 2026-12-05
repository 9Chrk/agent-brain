#!/usr/bin/env python3
"""Liste ce qui est relié aux fichiers modifiés, pour élargir la revue après une implémentation.

Usage :
  related.py                       fichiers modifiés de la branche (depuis la base) + non commités
  related.py --base origin/main    base de comparaison explicite
  related.py src/a.ts src/b.rs     fichiers donnés explicitement

Pour chaque fichier : qui l'importe, quels tests le couvrent, les vues du même module (état après
action), les composants similaires ailleurs (cohérence) et les diagrammes Mermaid qui le décrivent. Heuristique par recherche textuelle :
elle peut manquer un import dynamique, jamais remplacer la lecture.
"""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

CODE = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".vue", ".svelte", ".py", ".rs"}
UI = {".tsx", ".jsx", ".vue", ".svelte"}
TEST = re.compile(r"(\.test\.|\.spec\.|_test\.|/tests?/|/__tests__/|(^|/)test_|(^|/)tests?\.rs$)")
IMPORT_LINE = re.compile(r"\b(import|from|require|use|mod|export)\b")
INDEX_STEMS = {"index", "mod", "__init__"}
MAX_LIST = 12


def git(*args: str) -> list[str]:
    """Lance git et renvoie les lignes non vides de la sortie (liste vide en cas d'échec)."""
    proc = subprocess.run(["git", *args], capture_output=True, text=True)
    return [line for line in proc.stdout.splitlines() if line.strip()] if proc.returncode == 0 else []


def default_base() -> str | None:
    """Base de comparaison : merge-base avec origin/main, main ou master (None si introuvable)."""
    for ref in ("origin/main", "main", "origin/master", "master"):
        base = git("merge-base", "HEAD", ref)
        if base:
            return base[0]
    return None


def changed_files(argv: list[str]) -> list[str]:
    """Fichiers de code modifiés : arguments explicites, sinon diff de branche + non commités."""
    explicit = [a for i, a in enumerate(argv) if not a.startswith("--") and (i == 0 or argv[i - 1] != "--base")]
    if explicit:
        return explicit
    base = argv[argv.index("--base") + 1] if "--base" in argv else default_base()
    files = set(git("diff", "--name-only", f"{base}...HEAD")) if base else set()
    files |= set(git("diff", "--name-only", "HEAD")) | set(git("ls-files", "--others", "--exclude-standard"))
    return sorted(f for f in files if Path(f).suffix in CODE and Path(f).exists())


def strip_src(path: Path) -> Path:
    """Chemin relatif à la racine des sources (`src/`, `src-tauri/src/`), pour les chemins de modules."""
    parts = path.parts
    return Path(*parts[parts.index("src") + 1:]) if "src" in parts else path


def js_targets(importer: str, line: str) -> list[Path]:
    """Fichiers candidats désignés par les imports relatifs ou `@/` d'une ligne JS/TS."""
    out = []
    for spec in re.findall(r"""(?:from|import|require\()\s*['"]([^'"]+)['"]""", line):
        if spec.startswith("."):
            base = Path(importer).parent / spec
        elif spec.startswith(("@/", "~/")):
            base = Path("src") / spec[2:]
        else:
            continue
        base = Path(*[p for p in base.parts if p != "."])
        out += [base, *[base.with_name(base.name + ext) for ext in CODE], *[base / f"index{ext}" for ext in CODE]]
    return [Path(*_normalize(p.parts)) for p in out if p.parts]


def _normalize(parts: tuple) -> list[str]:
    """Résout les « .. » d'un chemin relatif sans toucher au disque."""
    stack: list[str] = []
    for part in parts:
        if part == "..":
            if stack:
                stack.pop()
        else:
            stack.append(part)
    return stack or ["."]


def rust_matches(target: Path, importer: Path, line: str) -> bool:
    """Vrai si une ligne Rust de `importer` déclare ou utilise le module `target`."""
    name = target.parent.name if target.stem == "mod" else target.stem
    home = target.parent.parent if target.stem == "mod" else target.parent
    mod_path = "::".join(strip_src(home).parts + (name,))
    if f"crate::{mod_path}" in line:
        return True
    if target.stem == "mod" and importer.parent == target.parent and re.search(r"\bsuper::(\*|\{)", line):
        return True  # sous-module (ex. tests.rs) qui importe son module parent
    same_level = importer.parent == home
    return same_level and bool(re.search(rf"\bmod\s+{name}\s*;|\b(super|self)::{name}\b", line))


def python_matches(target: Path, importer: Path, line: str) -> bool:
    """Vrai si une ligne Python de `importer` importe le module `target` (absolu ou relatif)."""
    name = target.parent.name if target.stem == "__init__" else target.stem
    home = target.parent.parent if target.stem == "__init__" else target.parent
    dotted = ".".join(strip_src(home).parts + (name,))
    if re.search(rf"\b(from|import)\s+{re.escape(dotted)}\b", line):
        return True
    if target.stem == "__init__" and importer.parent == target.parent and re.search(r"from\s+\.\s+import", line):
        return True  # fichier du paquet qui importe depuis son __init__
    if importer.parent == home:
        return bool(re.search(rf"from\s+\.{name}\b|from\s+\.\s+import\s+[\w, ]*\b{name}\b", line))
    return importer.parent.parent == home and target.stem != "__init__" and f"from ..{name}" in line


def imports_file(target: str, importer: str, text: str) -> bool:
    """Vrai si `importer` importe `target`, selon le langage de la cible."""
    t, i = Path(target), Path(importer)
    for line in text.splitlines():
        if not IMPORT_LINE.search(line):
            continue
        if t.suffix == ".rs" and i.suffix == ".rs" and rust_matches(t, i, line):
            return True
        if t.suffix == ".py" and i.suffix == ".py" and python_matches(t, i, line):
            return True
        if t.suffix not in (".rs", ".py") and i.suffix not in (".rs", ".py") and t in js_targets(importer, line):
            return True
    return False


def importers(path: str, corpus: dict[str, str]) -> list[str]:
    """Fichiers du dépôt qui importent `path`."""
    return [other for other, text in corpus.items() if other != path and imports_file(path, other, text)]


def importers_via_index(path: str, corpus: dict[str, str]) -> list[str]:
    """Importeurs directs, plus ceux qui passent par l'index public du module (un niveau)."""
    direct = importers(path, corpus)
    result = list(direct)
    for user in direct:
        if Path(user).stem in INDEX_STEMS:
            result += [f"{u} (via {Path(user).name})" for u in importers(user, corpus) if u != path]
    return result


def module_root(path: str) -> Path | None:
    """Dossier du module (`…/modules/<nom>`) contenant le fichier, s'il y en a un."""
    parts = Path(path).parts
    if "modules" in parts and parts.index("modules") + 1 < len(parts) - 1:
        return Path(*parts[: parts.index("modules") + 2])
    return None


def module_views(path: str, files: list[str]) -> list[str]:
    """Vues du même module : là où se voit l'état après l'action modifiée."""
    root = module_root(path)
    if root is None:
        return []
    return [f for f in files if Path(f).is_relative_to(root) and f != path
            and ("/view" in f or Path(f).suffix in UI) and not TEST.search(f)]


def words(stem: str) -> list[str]:
    """Découpe un nom en mots (CamelCase, kebab-case, snake_case), en minuscules."""
    return [w.lower() for w in re.findall(r"[A-Z]?[a-z0-9]+|[A-Z]+(?![a-z])", stem)]


def similar(path: str, files: list[str]) -> list[str]:
    """Composants d'interface de même rôle ailleurs (même dernier mot : List, Form, Modal…)."""
    if Path(path).suffix not in UI or not words(Path(path).stem):
        return []
    role = words(Path(path).stem)[-1]
    return [f for f in files if f != path and Path(f).suffix in UI and not TEST.search(f)
            and words(Path(f).stem) and words(Path(f).stem)[-1] == role]


def mermaid_docs() -> dict[str, str]:
    """Documents Markdown contenant au moins un diagramme Mermaid : {chemin: texte des diagrammes}."""
    paths = [f for f in git("ls-files", "--cached", "--others", "--exclude-standard") if f.endswith(".md")]
    if not paths:
        paths = [str(p) for p in Path(".").rglob("*.md") if "node_modules" not in p.parts]
    docs = {}
    for path in paths:
        text = Path(path).read_text(encoding="utf-8", errors="replace") if Path(path).exists() else ""
        blocks = re.findall(r"```mermaid\n(.*?)```", text, re.S)
        if blocks:
            docs[path] = "\n".join(blocks)
    return docs


def diagrams_for(path: str, docs: dict[str, str]) -> list[str]:
    """Diagrammes qui citent le fichier modifié ou son module (à remettre à jour avec le code)."""
    root = module_root(path)
    names = {Path(path).stem.split(".")[0]} | ({root.name} if root else set())
    names |= {"".join(w.capitalize() for w in words(n)) for n in list(names)}
    names = {n for n in names if len(n) > 2 and n not in INDEX_STEMS}
    return [doc for doc, body in docs.items()
            if any(re.search(rf"\b{re.escape(n)}\b", body, re.I) for n in names)]


def walk_code() -> list[str]:
    """Fichiers de code sous le dossier courant, hors dépendances et artefacts (projet sans git)."""
    skip = {".git", "node_modules", "target", "dist", "build", ".venv", "__pycache__"}
    return sorted(str(p) for p in Path(".").rglob("*")
                  if p.suffix in CODE and p.is_file() and not skip.intersection(p.parts))


def print_list(title: str, items: list[str], empty: str) -> None:
    """Affiche une sous-liste bornée, ou le message prévu quand elle est vide."""
    print(f"- **{title}** : " + (empty if not items else ""))
    for item in items[:MAX_LIST]:
        print(f"  - `{item}`")
    if len(items) > MAX_LIST:
        print(f"  - … et {len(items) - MAX_LIST} autre(s)")


def main(argv: list[str]) -> int:
    """Point d'entrée : imprime le rapport Markdown des fichiers liés."""
    if argv and argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    changed = changed_files(argv)
    if not changed:
        print("Aucun fichier de code modifié détecté (préciser --base ou passer les fichiers).")
        return 0
    files = [f for f in git("ls-files", "--cached", "--others", "--exclude-standard")
             if Path(f).suffix in CODE and Path(f).exists()] or walk_code()
    files = sorted(set(files) | set(changed))
    corpus = {f: Path(f).read_text(encoding="utf-8", errors="replace") for f in files}
    docs = mermaid_docs()
    print(f"# Fichiers liés aux {len(changed)} fichier(s) modifié(s)\n")
    for path in changed:
        users = importers_via_index(path, corpus)
        print(f"## `{path}`\n")
        tests = [u for u in users if TEST.search(u.split(" (via")[0])]
        print_list("Importé par", [u for u in users if u not in tests], "personne (point d'entrée ou code mort ?)")
        print_list("Tests liés", tests, "⚠️ aucun test n'importe ce fichier")
        print_list("Vues du même module (état après action)", module_views(path, files), "—")
        print_list("Composants similaires (cohérence)", similar(path, files), "—")
        print_list("Diagrammes Mermaid qui le décrivent (à tenir à jour)", diagrams_for(path, docs), "—")
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
