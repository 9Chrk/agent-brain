#!/bin/sh
# Branche les hooks agent-brain dans ~/.claude/settings.json et ~/.codex/hooks.json.
# Fusion idempotente : retire les anciennes entrées qui pointent vers ~/.agents/hooks/,
# ajoute celles des gabarits et conserve tous les autres réglages et hooks personnels.
# Sauvegarde horodatée avant toute écriture. Les hooks restent utilisés EN PLACE.
#   usage : sh install-sy-hooks.sh [--apply | --dry-run] [--client claude|codex|all]
#   (sans option : --dry-run, rien n'est modifié ; jq est requis pour --apply)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home="${AGENTS_HOME:-$HOME/.agents}"
mode="dry-run"
client="all"

# usage_error : message d'erreur d'usage puis sortie en échec.
usage_error() {
  echo "✗ $1 (usage : $0 [--apply|--dry-run] [--client claude|codex|all])" >&2
  exit 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --apply) mode="apply" ;;
    --dry-run) mode="dry-run" ;;
    --client) [ $# -ge 2 ] || usage_error "--client attend claude, codex ou all"; client="$2"; shift ;;
    --client=*) client="${1#--client=}" ;;
    *) usage_error "argument inconnu : $1" ;;
  esac
  shift
done
case "$client" in claude | codex | all) ;; *) usage_error "client inconnu : $client" ;; esac

# template_for : gabarit du client, chemins réécrits si AGENTS_HOME n'est pas ~/.agents.
template_for() {
  if [ "$home" = "$HOME/.agents" ]; then cat "$here/$1"; else sed "s#~/\\.agents/hooks#$home/hooks#g" "$here/$1"; fi
}

# merged_config : configuration fusionnée (sur stdout) à partir du fichier cible et du gabarit.
merged_config() {
  _mc_cur='{}'
  [ -s "$1" ] && _mc_cur=$(cat "$1")
  template_for "$2" | jq --argjson cur "$_mc_cur" --arg home "$home/hooks/" '
    def ours: (.command // "") | (contains("/.agents/hooks/") or contains($home));
    def strip: map(.hooks |= map(select(ours | not)) | select((.hooks | length) > 0));
    . as $tpl
    | ($cur.hooks // {} | with_entries(.value |= strip) | with_entries(select((.value | length) > 0))) as $kept
    | $cur + { hooks: (reduce ($tpl.hooks | to_entries[]) as $e ($kept; .[$e.key] = ((.[$e.key] // []) + $e.value))) }'
}

# install_one : fusionne un gabarit dans un fichier de réglages (aperçu ou écriture).
install_one() {
  _io_target="$1" _io_tpl="$2" _io_label="$3"
  echo "=== $_io_label : $_io_target (gabarit $_io_tpl) ==="
  if ! command -v jq >/dev/null 2>&1; then
    echo "⚠ jq introuvable : fusion automatique impossible. Fusionnez ce bloc à la main :"
    template_for "$_io_tpl"
    return 0
  fi
  if [ -s "$_io_target" ] && ! jq -e . "$_io_target" >/dev/null 2>&1; then
    echo "✗ $_io_target n'est pas un JSON valide : corrigez-le d'abord, rien n'a été modifié." >&2
    return 1
  fi
  _io_new=$(merged_config "$_io_target" "$_io_tpl")
  _io_old=$( [ -s "$_io_target" ] && jq -S . "$_io_target" || echo '{}')
  if [ "$(printf '%s' "$_io_new" | jq -S .)" = "$_io_old" ]; then
    echo "✓ déjà à jour"
    return 0
  fi
  if [ "$mode" = dry-run ]; then
    echo "Aperçu (--apply pour écrire) — événements après fusion :"
    printf '%s' "$_io_new" | jq -r '.hooks | to_entries[] | "  \(.key) : \([.value[].hooks[].command] | length) commande(s)"'
    return 0
  fi
  mkdir -p "$(dirname "$_io_target")"
  if [ -e "$_io_target" ]; then
    _io_bak="$_io_target.bak.$(date +%Y%m%d%H%M%S)"
    cp "$_io_target" "$_io_bak" && echo "· sauvegarde : $_io_bak"
  fi
  printf '%s\n' "$_io_new" | jq . >"$_io_target.tmp.$$" && mv "$_io_target.tmp.$$" "$_io_target"
  echo "✓ hooks fusionnés"
}

for f in sy-capture.sh sy-guard.sh sy-session-start.sh git-guard.sh done-gate.sh lib/common.sh lib/journal.sh; do
  [ -f "$home/hooks/$f" ] || echo "⚠ $home/hooks/$f absent : mettez à jour le clone (git -C \"$home\" pull)" >&2
done
command -v "${SY_BIN:-sy}" >/dev/null 2>&1 ||
  echo "⚠ sy introuvable dans le PATH : sy-guard bloquera les outils tant que Synapse n'est pas installé (ou exportez SY_GUARD_ALLOW_MISSING=1)" >&2

status=0
if [ "$client" = all ] || [ "$client" = claude ]; then
  install_one "$HOME/.claude/settings.json" claude-settings.sy.json "Claude Code" || status=1
fi
if [ "$client" = all ] || [ "$client" = codex ]; then
  install_one "$HOME/.codex/hooks.json" codex-hooks.sy.json "Codex" || status=1
fi
exit "$status"
