#!/usr/bin/env python3
"""Évalue les critères de sortie de la phase courante et fait passer à la suivante quand tout est vert.

Usage :
  gate.py check   [--phase N] [--root .]   évalue les critères (code 0 = vert, 1 = rouge)
  gate.py advance [--root .]               évalue puis, si vert, passe à la phase suivante

Configuration facultative dans le front matter de docs/plan/phases.md :
  check: sh scripts/check.sh                       commande de vérification locale
  coverage_cmd: cargo llvm-cov --lcov --output-path coverage/lcov.info
  coverage_report: coverage/lcov.info
  engine: src/core/*,src/modules/*/model/*         motifs du « moteur »
  api: aucune                                      projet sans API (phase 2)
"""
from __future__ import annotations

import datetime as dt
import json
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # pas de __pycache__ dans le clone ~/.agents
sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine_coverage as cov  # noqa: E402  (module voisin)

PHASES = ["Cadrage", "Moteur", "Back-end", "Validation headless", "Direction artistique",
          "Front-end", "Finition", "Livraison"]
ENGINE_MIN = 90.0
API_CONTRACTS = ["openapi.yaml", "openapi.yml", "openapi.json", "docs/api/*", "api/*.yaml",
                 "**/*.proto", "schema.graphql", "docs/api.md"]


class Gate:
    """Contexte d'évaluation : racine du projet, configuration et résultats accumulés."""

    def __init__(self, root: Path):
        """Charge docs/plan/phases.md (front matter et phase courante)."""
        self.root = root
        self.phases_file = root / "docs/plan/phases.md"
        self.text = self.phases_file.read_text(encoding="utf-8") if self.phases_file.exists() else ""
        self.conf = front_matter(self.text)
        self.results: list[tuple[str, bool | None, str]] = []

    def current_phase(self) -> int:
        """Renvoie la phase courante (front matter `phase:` ou ligne « Phase courante : N »)."""
        if "phase" in self.conf and self.conf["phase"].isdigit():
            return int(self.conf["phase"])
        match = re.search(r"Phase courante\s*:\s*(\d+)", self.text)
        return int(match.group(1)) if match else 0

    def record(self, label: str, ok: bool | None, detail: str = "") -> None:
        """Consigne un critère : True vert, False rouge, None à confirmer par l'humain (non bloquant)."""
        self.results.append((label, ok, detail))

    def run(self, cmd: str) -> tuple[bool, str]:
        """Lance une commande shell à la racine ; renvoie (succès, 15 dernières lignes de sortie)."""
        proc = subprocess.run(cmd, shell=True, cwd=self.root, capture_output=True, text=True)
        tail = "\n".join((proc.stdout + proc.stderr).strip().splitlines()[-15:])
        return proc.returncode == 0, tail


def front_matter(text: str) -> dict[str, str]:
    """Extrait les paires clé: valeur simples du front matter YAML (sans dépendance)."""
    match = re.match(r"^---\n(.*?)\n---", text, re.S)
    if not match:
        return {}
    pairs = (line.split(":", 1) for line in match.group(1).splitlines() if ":" in line)
    return {k.strip(): unquote(v.strip()) for k, v in pairs}


def unquote(value: str) -> str:
    """Retire les guillemets englobants d'une valeur YAML (et seulement eux)."""
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def file_status(path: Path) -> str:
    """Renvoie la valeur `status:` du front matter d'un fichier Markdown (vide si absent)."""
    if not path.is_file():
        return ""
    return front_matter(path.read_text(encoding="utf-8")).get("status", "").lower()


def check_validated(g: Gate, rel: str, label: str) -> None:
    """Critère : le document `rel` existe et porte `status: validée`."""
    status = file_status(g.root / rel)
    ok = status in ("validée", "validee", "validated")
    g.record(label, ok, f"{rel} : status={status or 'absent'}")


def check_command(g: Gate) -> None:
    """Critère : la vérification locale complète passe."""
    cmd = g.conf.get("check", "sh scripts/check.sh")
    if cmd == "sh scripts/check.sh" and not (g.root / "scripts/check.sh").exists():
        g.record("Vérification locale", False, "scripts/check.sh absent (configurer `check:` dans phases.md)")
        return
    ok, tail = g.run(cmd)
    g.record("Vérification locale verte", ok, f"`{cmd}`" + ("" if ok else f"\n{tail}"))


def check_coverage(g: Gate) -> None:
    """Critère : couverture de lignes du moteur ≥ 90 % (décision F7)."""
    if g.conf.get("coverage_cmd"):
        ok, tail = g.run(g.conf["coverage_cmd"])
        if not ok:
            g.record("Couverture moteur ≥ 90 %", False, f"échec de `{g.conf['coverage_cmd']}`\n{tail}")
            return
    rel = g.conf.get("coverage_report")
    report = g.root / rel if rel else cov.find_report(g.root)
    if not report or not report.is_file():
        g.record("Couverture moteur ≥ 90 %", False, "aucun rapport de couverture (voir references/couverture.md)")
        return
    patterns = g.conf["engine"].split(",") if g.conf.get("engine") else cov.DEFAULT_ENGINE
    pct, count = cov.engine_coverage(report, patterns)
    if pct is None:
        g.record("Couverture moteur ≥ 90 %", False, f"aucun fichier moteur dans {report.name} ({', '.join(patterns)})")
    else:
        g.record("Couverture moteur ≥ 90 %", pct >= ENGINE_MIN, f"{pct:.1f} % sur {count} fichier(s)")


def check_api(g: Gate) -> None:
    """Critère : un contrat d'API existe, sauf si phases.md déclare `api: aucune`."""
    if g.conf.get("api", "").lower() == "aucune":
        g.record("Contrat d'API", True, "projet sans API (api: aucune)")
        return
    found = [str(p.relative_to(g.root)) for pat in API_CONTRACTS for p in g.root.glob(pat)
             if "node_modules" not in p.parts]
    g.record("Contrat d'API figé", bool(found), ", ".join(found[:3]) or "aucun contrat trouvé")


def check_demo(g: Gate) -> None:
    """Critère : une démo bout en bout sans UI existe et passe (scripts/demo*)."""
    demos = sorted(g.root.glob("scripts/demo*"))
    if not demos:
        g.record("Démo headless", False, "aucun scripts/demo* (CLI ou script qui exerce tous les cas d'usage)")
        return
    ok, tail = g.run(f"sh {demos[0].relative_to(g.root)}" if demos[0].suffix == ".sh" else str(demos[0]))
    g.record("Démo headless verte", ok, demos[0].name + ("" if ok else f"\n{tail}"))


def check_design(g: Gate) -> None:
    """Critères de DA : DA.md validée, tokens.json lisible, contrastes WCAG conformes."""
    check_validated(g, "docs/design/DA.md", "DA validée")
    tokens = g.root / "docs/design/tokens.json"
    try:
        json.loads(tokens.read_text(encoding="utf-8"))
        g.record("tokens.json lisible", True, str(tokens.relative_to(g.root)))
    except (OSError, ValueError) as err:
        g.record("tokens.json lisible", False, str(err))
        return
    contrast = Path(__file__).resolve().parents[2] / "9chrk-art-direction/scripts/contrast.py"
    if contrast.exists():
        ok, tail = g.run(f'"{sys.executable}" "{contrast}" --tokens docs/design/tokens.json')
        g.record("Contrastes WCAG", ok, "" if ok else tail)


def check_front(g: Gate) -> None:
    """Critères front : maquettes validées et captures présentes dans docs/screenshots/."""
    check_validated(g, "docs/design/maquettes/README.md", "Maquettes validées")
    shots = list((g.root / "docs/screenshots").glob("*.png"))
    g.record("Captures à jour", bool(shots), f"{len(shots)} capture(s) dans docs/screenshots/")


def check_delivery(g: Gate) -> None:
    """Critères de livraison : documents présents et README sans placeholder."""
    for rel in ("README.md", "LICENSE", "CHANGELOG.md", "CONTRIBUTING.md"):
        g.record(f"{rel} présent", (g.root / rel).is_file())
    readme = g.root / "README.md"
    if readme.is_file():
        left = sorted(set(re.findall(r"\{\{[A-Z_0-9]+\}\}", readme.read_text(encoding="utf-8"))))
        g.record("README sans placeholder", not left, " ".join(left))


def evaluate(g: Gate, phase: int) -> None:
    """Évalue tous les critères de sortie de `phase`."""
    if phase == 0:
        check_validated(g, "docs/spec.md", "Spec validée")
    if phase in (1, 2, 3, 6, 7):
        check_command(g)
    if phase == 1:
        check_coverage(g)
    if phase == 2:
        check_api(g)
    if phase == 3:
        check_demo(g)
    if phase == 4:
        check_design(g)
    if phase == 5:
        check_front(g)
        check_command(g)
    if phase == 6:
        g.record("Accessibilité clavier, focus, reduced-motion", None, "à confirmer à la main")
        g.record("Budgets de performance", None, "à confirmer à la main")
    if phase == 7:
        check_delivery(g)


def report(g: Gate, phase: int) -> bool:
    """Affiche le bilan en Markdown et renvoie True si aucun critère n'est rouge."""
    print(f"## Phase {phase} — {PHASES[phase]}\n")
    for label, ok, detail in g.results:
        mark = {True: "✅", False: "❌", None: "⚠️ "}[ok]
        first, *rest = (detail or "").splitlines() or [""]
        print(f"- {mark} {label}" + (f" — {first}" if first else ""))
        for line in rest:
            print(f"      {line}")
    green = all(ok is not False for _, ok, _ in g.results)
    print("\nVerdict : " + ("VERT — critères de sortie atteints." if green else "ROUGE — corriger les ❌."))
    return green


def advance(g: Gate, phase: int) -> None:
    """Écrit la phase suivante dans phases.md et journalise le passage dans progression.md."""
    nxt = phase + 1
    text = re.sub(r"(?m)^phase:\s*\d+", f"phase: {nxt}", g.text, count=1)
    text = re.sub(r"Phase courante\s*:\s*\d+[^\n]*", f"Phase courante : {nxt} — {PHASES[nxt]}", text, count=1)
    g.phases_file.write_text(text, encoding="utf-8")
    log = g.root / "docs/plan/progression.md"
    stamp = dt.datetime.now().strftime("%Y-%m-%d %H:%M")
    with log.open("a", encoding="utf-8") as fh:
        fh.write(f"- {stamp} · passage de phase : {phase} ({PHASES[phase]}) → {nxt} ({PHASES[nxt]})\n")
    print(f"→ Phase {nxt} — {PHASES[nxt]} (phases.md et progression.md mis à jour)")


def main(argv: list[str]) -> int:
    """Point d'entrée : sous-commandes check et advance."""
    if not argv or argv[0] in ("-h", "--help") or argv[0] not in ("check", "advance"):
        print(__doc__)
        return 0 if argv and argv[0] in ("-h", "--help") else 2
    root = Path(argv[argv.index("--root") + 1] if "--root" in argv else ".").resolve()
    if (root / ".agent-brain/exempt").exists():
        print("Projet exempté (.agent-brain/exempt) : pas de phases.")
        return 0
    g = Gate(root)
    if not g.text:
        print("docs/plan/phases.md absent : lancer 9chrk-project-bootstrap ou créer le fichier.")
        return 1
    phase = int(argv[argv.index("--phase") + 1]) if "--phase" in argv else g.current_phase()
    evaluate(g, phase)
    green = report(g, phase)
    if argv[0] == "advance" and green:
        if phase + 1 >= len(PHASES):
            print("Dernière phase atteinte : rien après la livraison.")
        else:
            advance(g, phase)
    return 0 if green else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
