#!/usr/bin/env python3
"""Vérifie qu'un README suit la DA des dépôts du profil, et génère le bloc de palette figé.

Usage :
  readme.py check   [--root .]                      audit (code 0 = conforme, 1 = erreurs)
  readme.py palette [--tokens docs/design/tokens.json] bloc Markdown de palette à insérer UNE fois

Les erreurs bloquent ; les avertissements se signalent dans le bilan.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
import unicodedata
from pathlib import Path

BADGE_COLORS = {"374151", "4F46E5", "059669"}
MANDATORY = ["sommaire", "fonctionnalites|contenu", "prerequis", "installation", "utilisation",
             "structure du depot", "verifications", "licence"]
# Attribution à une IA (décision H3) ; citer un outil (« Claude Code », « Codex ») reste permis.
AI_MARKERS = re.compile(r"generated (with|by)|co-authored-by|g[ée]n[ée]r[ée] (avec|par) (l'ia|une ia|claude|chatgpt|codex)"
                        r"|written by (claude|chatgpt|an? ai)|🤖", re.I)
PALETTE = re.compile(r"<!-- palette:start.*?-->(.*?)<!-- palette:end -->", re.S)
ROLE_LABELS = {"bg": "Fond", "surface": "Surface", "surface-raised": "Surface surélevée", "border": "Bordure",
               "text": "Texte", "text-muted": "Texte secondaire", "accent": "Accent",
               "accent-fg": "Texte sur accent", "focus": "Focus", "success": "Succès",
               "warning": "Avertissement", "danger": "Danger"}


def slug(text: str) -> str:
    """Normalise un titre : sans emoji, sans accents, en minuscules."""
    text = unicodedata.normalize("NFKD", text)
    text = "".join(c for c in text if c.isascii())
    return re.sub(r"\s+", " ", re.sub(r"[^a-z0-9 ]", " ", text.lower())).strip()


class Audit:
    """Accumule erreurs et avertissements d'un audit de README."""

    def __init__(self, root: Path):
        """Charge le README et prépare les listes de constats."""
        self.root = root
        self.readme = root / "README.md"
        self.text = self.readme.read_text(encoding="utf-8") if self.readme.exists() else ""
        self.errors: list[str] = []
        self.warnings: list[str] = []

    def headings(self) -> list[str]:
        """Titres de niveau 2 normalisés."""
        return [slug(h) for h in re.findall(r"(?m)^## (.+)$", self.text)]

    def has_section(self, pattern: str) -> bool:
        """Vrai si un titre H2 correspond à l'une des alternatives « a|b »."""
        return any(h == alt or h.startswith(alt + " ") for h in self.headings() for alt in pattern.split("|"))


def check_header(a: Audit) -> None:
    """Titre, badges et visuel d'en-tête (décisions E1, E2)."""
    title = re.search(r"(?m)^# (.+)$", a.text)
    if not title:
        a.errors.append("pas de titre H1 (`# nom-du-depot`)")
    elif title.group(1).strip() != a.root.resolve().name:
        a.warnings.append(f"titre « {title.group(1).strip()} » ≠ nom du dossier « {a.root.resolve().name} »")
    badges = re.findall(r"img\.shields\.io/badge/[^)\s]*", a.text)
    if not badges:
        a.warnings.append("aucun badge shields.io")
    for badge in badges:
        color = re.search(r"-([0-9A-Fa-f]{6})(?:\?|$)", badge)
        if "style=flat-square" not in badge or not color or color.group(1).upper() not in BADGE_COLORS:
            a.warnings.append(f"badge hors DA (flat-square, couleurs {', '.join(sorted(BADGE_COLORS))}) : {badge[:70]}")
    head = a.text.split("\n---", 1)[0]
    images = [m for m in re.findall(r"!\[[^\]]*\]\(([^)]+)\)|<img[^>]+src=\"([^\"]+)\"", head)
              if "shields.io" not in "".join(m)]
    if not images:
        a.warnings.append("pas de bannière ni de visuel avant le premier `---` (attendu dans 99 % des cas)")


def check_sections(a: Audit) -> None:
    """Sections obligatoires, puis optionnelles rendues obligatoires par le contenu du projet."""
    for section in MANDATORY:
        if not a.has_section(section):
            a.errors.append(f"section obligatoire absente : {section.split('|')[0]}")
    conditional = [
        ("direction artistique", (a.root / "docs/design/DA.md").exists(), "docs/design/DA.md existe"),
        ("api", any((a.root / p).exists() for p in ("openapi.yaml", "openapi.yml", "openapi.json", "docs/api")),
         "un contrat d'API existe"),
        ("feuille de route", (a.root / "docs/plan/phases.md").exists(), "docs/plan/phases.md existe"),
    ]
    for section, needed, why in conditional:
        if needed and not a.has_section(section):
            a.warnings.append(f"section « {section} » attendue ({why})")


def check_anchors(a: Audit) -> None:
    """Chaque lien du sommaire pointe vers une ancre `<a id>` existante."""
    ids = set(re.findall(r'<a id="([^"]+)"', a.text))
    for target in re.findall(r"\]\(#([^)]+)\)", a.text):
        if target not in ids:
            a.errors.append(f"ancre introuvable : #{target} (ajouter <a id=\"{target}\"></a>)")


def check_links(a: Audit) -> None:
    """Fichiers locaux référencés présents ; captures de docs/screenshots/ montrées."""
    for target in re.findall(r"\]\(([^)#\s]+)\)", a.text) + re.findall(r'src="([^"]+)"', a.text):
        if not re.match(r"[a-z]+:", target) and not (a.root / target).exists():
            a.errors.append(f"lien local cassé : {target}")
    shots = sorted((a.root / "docs/screenshots").glob("*.png"))
    if shots and "docs/screenshots/" not in a.text:
        a.warnings.append(f"{len(shots)} capture(s) dans docs/screenshots/ mais aucune montrée dans le README")
    for doc in ("LICENSE", "CHANGELOG.md", "CONTRIBUTING.md"):
        if not (a.root / doc).exists():
            a.errors.append(f"{doc} absent (décision E6)")
        elif doc not in a.text:
            a.warnings.append(f"{doc} existe mais n'est pas lié depuis le README")


def check_hygiene(a: Audit) -> None:
    """Placeholders oubliés, attribution à une IA, palette modifiée par rapport au dernier commit."""
    left = sorted(set(re.findall(r"\{\{[A-Z_0-9]+\}\}", a.text)))
    if left:
        a.errors.append("placeholders restants : " + " ".join(left))
    for line in a.text.splitlines():
        if AI_MARKERS.search(line):
            a.errors.append(f"mention interdite (attribution IA) : {line.strip()[:80]}")
    if (a.root / "docs/design/DA.md").exists() and not PALETTE.search(a.text):
        a.warnings.append("pas de bloc palette figé (readme.py palette pour le générer une fois)")
    head = subprocess.run(["git", "show", "HEAD:README.md"], cwd=a.root, capture_output=True, text=True)
    before, now = PALETTE.search(head.stdout or ""), PALETTE.search(a.text)
    if head.returncode == 0 and before and (not now or before.group(1) != now.group(1)):
        a.errors.append("bloc palette modifié : il est figé, seul l'utilisateur le change (annuler la modification)")


def section_body(a: Audit, name: str) -> str:
    """Texte d'une section H2 (du titre jusqu'au H2 suivant), vide si absente."""
    parts = re.split(r"(?m)^## ", a.text)
    return next((p for p in parts[1:] if slug(p.splitlines()[0]).startswith(name)), "")


def check_diagrams(a: Audit) -> None:
    """Décision K : architecture en diagramme Mermaid, aucun schéma ASCII, syntaxe valide."""
    has_code = any((a.root / d).is_dir() for d in ("src", "src-tauri", "lib", "app"))
    if has_code and not a.has_section("architecture"):
        a.errors.append("section 🧬 Architecture absente (diagramme Mermaid de l'architecture, décision K)")
    elif a.has_section("architecture") and "```mermaid" not in section_body(a, "architecture"):
        a.errors.append("section Architecture sans diagramme Mermaid (jamais de schéma ASCII)")
    checker = Path(__file__).resolve().parents[2] / "9chrk-diagrams/scripts/mermaid-check.mjs"
    if not checker.exists():
        return
    try:
        proc = subprocess.run(["node", str(checker), str(a.readme)], capture_output=True, text=True)
    except OSError:
        a.warnings.append("node absent : syntaxe Mermaid et schémas ASCII non vérifiés")
        return
    # Lignes « ✗ chemin:ligne : problème » → « problème (ligne N) ».
    for line in proc.stdout.splitlines():
        if line.startswith("✗ "):
            where, _, problem = line[2:].partition(" : ")
            a.errors.append(f"{problem} (ligne {where.rsplit(':', 1)[-1]})")


def cmd_check(root: Path) -> int:
    """Lance tous les contrôles et affiche le bilan."""
    a = Audit(root)
    if not a.text:
        print("✗ README.md absent")
        return 1
    for check in (check_header, check_sections, check_anchors, check_links, check_hygiene, check_diagrams):
        check(a)
    for err in a.errors:
        print(f"✗ {err}")
    for warn in a.warnings:
        print(f"⚠ {warn}")
    print(f"\n{len(a.errors)} erreur(s), {len(a.warnings)} avertissement(s).")
    return 1 if a.errors else 0


def cmd_palette(tokens: Path) -> int:
    """Imprime le bloc de palette figé (rôles sémantiques × thèmes) depuis tokens.json."""
    sys.dont_write_bytecode = True  # pas de __pycache__ dans le clone ~/.agents
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "9chrk-art-direction/scripts"))
    try:
        import contrast  # type: ignore  # même lecteur de tokens que la skill de DA
    except ImportError:
        print("✗ skill 9chrk-art-direction introuvable (lecteur de tokens)")
        return 2
    scopes = contrast.themes(contrast.resolve(contrast.flatten(json.loads(tokens.read_text(encoding="utf-8")))))
    names = list(scopes)
    print("<!-- palette:start — format figé : seul l'utilisateur modifie ce bloc -->")
    print("| Rôle | Token | " + " | ".join(n.split(".")[-1].capitalize() for n in names) + " |")
    print("|---|---|" + "---|" * len(names))
    for role, label in ROLE_LABELS.items():
        values = [scopes[n].get(role) for n in names]
        if any(values):
            print(f"| {label} | `{role}` | " + " | ".join(f"`{v}`" if v else "—" for v in values) + " |")
    print("<!-- palette:end -->")
    return 0


def main(argv: list[str]) -> int:
    """Point d'entrée : sous-commandes check et palette."""
    if not argv or argv[0] not in ("check", "palette"):
        print(__doc__)
        return 0 if argv and argv[0] in ("-h", "--help") else 2
    root = Path(argv[argv.index("--root") + 1] if "--root" in argv else ".")
    if argv[0] == "palette":
        tokens = argv[argv.index("--tokens") + 1] if "--tokens" in argv else "docs/design/tokens.json"
        return cmd_palette(root / tokens)
    return cmd_check(root)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
