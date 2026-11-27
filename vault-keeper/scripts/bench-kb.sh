#!/usr/bin/env bash
# Bancs avant / après (lot F4) : pipeline Python `kb` vs `vk`, sans LLM, dans un HOME jetable.
#   1. ingestion de N fichiers (défaut 200) déposés dans ~/Inbox-Obsidian
#   2. lint d'un coffre de M notes générées (défaut 5000)
# Usage : scripts/bench-kb.sh [N_FICHIERS] [M_NOTES]   (depuis vault-keeper/, après `just cli`)
# Rien n'est écrit hors du dossier temporaire ; les vrais coffres ne sont jamais touchés.
set -euo pipefail
cd "$(dirname "$0")/.."
N=${1:-200}
M=${2:-5000}
REPO=$(cd .. && pwd)
VK=${VK_BIN:-$PWD/target/release/vk}
[ -x "$VK" ] || { echo "binaire $VK absent : lancer 'just cli'" >&2; exit 1; }
PY=${PYTHON:-python3}

B=$(mktemp -d "${TMPDIR:-/tmp}/vk-bench.XXXXXX")
trap 'rm -rf "$B"' EXIT
export HOME="$B/home" VK_HOME="$B/vk" VK_PRESETS="$PWD/presets"
mkdir -p "$HOME/.agents" "$HOME/Inbox-Obsidian"
for v in AgentMemory PersonalVault ULBVault; do mkdir -p "$HOME/Obsidian/$v"; done
cp -R "$REPO/legacy/kb" "$HOME/.agents/kb"
rm -rf "$HOME/.agents/kb/state" "$HOME/.agents/kb/runtime"

now() { date +%s.%N; }
secs() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", b - a }'; }

# --- jeu de données d'ingestion (texte varié, ~3 Ko, quelques motifs de routage)
gen_inbox() {
  local dir=$1 i
  for i in $(seq 1 "$N"); do
    case $((i % 4)) in
      0) name="facture-$i.txt" ;;
      1) name="runbook-incident-$i.md" ;;
      *) name="note-de-lecture-$i.md" ;;
    esac
    {
      echo "# Document $i"
      for p in 1 2 3 4 5 6; do
        echo "Paragraphe $p du document $i : la mémoire des agents conserve décisions, contraintes et correctifs. Les liens [[Index]] relient les notes entre elles et le graphe reste lisible."
        echo
      done
    } >"$dir/$name"
  done
}

# --- coffre de lint (frontmatter partiel, liens, orphelines)
gen_vault() {
  local root=$1 i d
  for d in 01-Cours 02-Projets 03-Ressources; do mkdir -p "$root/$d"; done
  for i in $(seq 1 "$M"); do
    d=01-Cours; [ $((i % 3)) = 1 ] && d=02-Projets; [ $((i % 3)) = 2 ] && d=03-Ressources
    {
      echo "---"
      echo "title: Note $i"
      [ $((i % 5)) = 0 ] || echo "type: note"
      echo "tags: [bench]"
      echo "created: 2026-01-01"
      echo "---"
      echo "# Note $i"
      echo "Contenu de la note $i, voir [[Note $(((i % M) + 1))]] et [[Absente $i]]."
      echo
      echo "## Détails"
      echo "Texte de remplissage pour un corps réaliste de quelques centaines d'octets, répété pour la note $i."
    } >"$root/$d/Note $i.md"
  done
}

echo "== préparation ($N fichiers, $M notes) dans $B"
gen_inbox "$HOME/Inbox-Obsidian"

# Python : LLM injoignable (pas d'Ollama sur 127.0.0.1:11434) ⇒ conversion + archive + mise en file.
t0=$(now)
(cd "$HOME/.agents" && "$PY" -m kb ingest >"$B/py-ingest.log" 2>&1) || true
py_ingested=$(find "$HOME/Obsidian" -name "*.md" | wc -l | tr -d " ")
t1=$(now)
py_ingest=$(secs "$t0" "$t1")

# vk : même config importée, IA coupée (règles + inbox, sans LLM) pour comparer à périmètre égal.
"$VK" import-kb-config "$HOME/.agents/kb/config.json" --force >/dev/null
"$VK" profile export "$B/p.toml" >/dev/null 2>&1 || true
if [ -f "$B/p.toml" ]; then
  # [llm] policy = off ; coffres en never_llm (règles + inbox, appliqué sans revue).
  awk '/^\[/{sec=$0} /^policy = /{ if (sec=="[llm]") $0="policy = \"off\""; else if (sec=="[[vaults]]") $0="policy = \"never_llm\"" } {print}' "$B/p.toml" >"$B/p2.toml" && mv "$B/p2.toml" "$B/p.toml"
  "$VK" profile import "$B/p.toml" --force >/dev/null
fi
mkdir -p "$B/inbox2" && gen_inbox "$B/inbox2"
t0=$(now)
"$VK" add "$B"/inbox2/* >/dev/null
"$VK" run --max 100000 >/dev/null 2>&1 || true
t1=$(now)
vk_ingest=$(secs "$t0" "$t1")
vk_done=$("$VK" --json queue --limit 100000 2>/dev/null | grep -o '"state": *"[A-Za-z]*"' | sort | uniq -c | tr '\n' ' ' || true)

# Lint
gen_vault "$HOME/Obsidian/PersonalVault"
t0=$(now)
(cd "$HOME/.agents" && "$PY" -m kb lint >/dev/null 2>&1) || true
t1=$(now)
py_lint=$(secs "$t0" "$t1")
t0=$(now)
"$VK" lint PersonalVault >/dev/null 2>&1 || true
t1=$(now)
vk_lint=$(secs "$t0" "$t1")

ratio() { awk -v a="$1" -v b="$2" 'BEGIN { if (b > 0) printf "×%.1f", a / b; else print "—" }'; }
[ -n "${BENCH_DEBUG:-}" ] && { echo '--- journal kb ingest'; tail -n 20 "$B/py-ingest.log"; }
cat <<EOF

| Banc | Python \`kb\` | Rust \`vk\` | Gain |
|---|---|---|---|
| Ingestion de $N fichiers (sans LLM) | ${py_ingest} s | ${vk_ingest} s | $(ratio "$py_ingest" "$vk_ingest") |
| Lint d'un coffre de $M notes | ${py_lint} s | ${vk_lint} s | $(ratio "$py_lint" "$vk_lint") |

Notes produites par kb (archives + notes, sans LLM) : ${py_ingested} ; états des jobs vk : ${vk_done:-n/a}
Machine : $(uname -sm), $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo ?) cœurs ; $("$PY" --version 2>&1) ; vk $("$VK" --version | awk '{print $2}')
EOF
