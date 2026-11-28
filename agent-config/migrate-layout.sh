#!/bin/sh
# migrate-layout.sh — aligne ~/.agents sur la disposition en zones (ADR dépôt 0001).
#   sh migrate-layout.sh            dry-run (défaut) : affiche ce qui serait fait, ne touche à rien
#   sh migrate-layout.sh --apply    agit ; idempotent ; sauvegardes dans $AGENTS_HOME/logs/migrate-layout-<date>/
#   sh migrate-layout.sh --check    vérifie seulement ; code de sortie 1 s'il reste une action ou un problème
# Variables : AGENTS_HOME (~/.agents) CLAUDE_DIR (~/.claude) CODEX_DIR (~/.codex) LAUNCH_DIR (~/Library/LaunchAgents)
# Ne modifie JAMAIS settings.json, hooks.json ni les plist launchd : il vérifie seulement qu'ils résolvent.
set -eu
AGENTS_HOME=${AGENTS_HOME:-$HOME/.agents}
CLAUDE_DIR=${CLAUDE_DIR:-$HOME/.claude}
CODEX_DIR=${CODEX_DIR:-$HOME/.codex}
LAUNCH_DIR=${LAUNCH_DIR:-$HOME/Library/LaunchAgents}
MODE=dry
for a in "$@"; do
  case $a in
    --apply) MODE=apply ;;
    --check) MODE=check ;;
    -h|--help) sed -n '2,7p' "$0"; exit 0 ;;
    *) echo "option inconnue : $a" >&2; exit 2 ;;
  esac
done
SAVE="$AGENTS_HOME/logs/migrate-layout-$(date +%Y%m%d-%H%M%S)"
NEW_CHARTER="$AGENTS_HOME/agent-config/AGENTS.md"
pending=0; problems=0
say()  { printf '%s\n' "$*"; }
ok()   { say "  ok    $*"; }
warn() { say "  !!    $*"; problems=$((problems + 1)); }
todo() { say "  todo  $*"; pending=$((pending + 1)); }
ga()   { git -C "$AGENTS_HOME" "$@"; }

# Ancien chemin suivi -> nouveau chemin (zones). Les chemins hors liste ne bougent pas.
new_path() {
  case $1 in
    AGENTS.md|bootstrap.py|rules/*|templates/*) echo "agent-config/$1" ;;
    hooks/vk-*|hooks/post-tool-format.sh|hooks/install-vk-hooks.sh|hooks/claude-settings.vk.json) echo "agent-config/$1" ;;
    hooks/*|kb/*|bin/*) echo "legacy/$1" ;;
    *) echo "$1" ;;
  esac
}

say "== 0. Clone $AGENTS_HOME ($MODE)"
ga rev-parse --is-inside-work-tree >/dev/null 2>&1 || { say "pas un clone git : voir agent-config/bootstrap.py"; exit 2; }
case $(ga remote get-url origin 2>/dev/null || true) in
  *agent-brain*) ok "origin = agent-brain" ;;
  *) say "origin n'est pas agent-brain : arrêt"; exit 2 ;;
esac

say "== 1. Disposition des fichiers"
if [ -f "$NEW_CHARTER" ]; then
  ok "déjà en zones (agent-config/AGENTS.md présent)"
else
  # Fichiers suivis modifiés localement dans les chemins déplacés : git pull les refuserait.
  mods=$(ga diff --name-only --diff-filter=M HEAD -- AGENTS.md bootstrap.py rules templates hooks kb bin)
  # Fichiers non suivis (non ignorés) dans les dossiers remplacés par un lien : idem.
  strays=$(ga ls-files --others --exclude-standard -- rules templates bin kb/importers kb/tests)
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    todo "modification locale $f : sauvegardée, puis réappliquée sur $(new_path "$f")"
  done <<EOF
$mods
EOF
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    todo "fichier non suivi $f : sauvegardé dans $SAVE/untracked/, puis replacé sur $(new_path "$f")"
  done <<EOF
$strays
EOF
  todo "git pull --ff-only dans $AGENTS_HOME"
  if [ "$MODE" = apply ]; then
    mkdir -p "$SAVE"
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      mkdir -p "$SAVE/mods/$(dirname "$f")"; cp -p "$AGENTS_HOME/$f" "$SAVE/mods/$f"; ga checkout HEAD -- "$f"
    done <<EOF
$mods
EOF
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      mkdir -p "$SAVE/untracked/$(dirname "$f")"; mv "$AGENTS_HOME/$f" "$SAVE/untracked/$f"
    done <<EOF
$strays
EOF
    restore() {
      while IFS= read -r f; do
        [ -n "$f" ] || continue
        cp -p "$SAVE/mods/$f" "$AGENTS_HOME/$f"
      done <<EOF
$mods
EOF
      while IFS= read -r f; do
        [ -n "$f" ] || continue
        mkdir -p "$AGENTS_HOME/$(dirname "$f")"; mv "$SAVE/untracked/$f" "$AGENTS_HOME/$f"
      done <<EOF
$strays
EOF
    }
    if ! ga pull --ff-only --no-stat; then
      say "git pull a échoué : remise en l'état initial"; restore; exit 1
    fi
    if [ ! -f "$NEW_CHARTER" ]; then
      say "pull fait mais agent-config/ absent : la branche suivie n'a pas la réorganisation ; fichiers locaux remis en place"
      restore; exit 1
    fi
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      n=$(new_path "$f"); cp -p "$SAVE/mods/$f" "$AGENTS_HOME/$n"; ok "modification réappliquée : $n"
    done <<EOF
$mods
EOF
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      n=$(new_path "$f")
      if [ -e "$AGENTS_HOME/$n" ]; then warn "$n existe déjà : $f reste dans $SAVE/untracked/"
      else mkdir -p "$AGENTS_HOME/$(dirname "$n")"; cp -p "$SAVE/untracked/$f" "$AGENTS_HOME/$n"; ok "fichier non suivi replacé : $n"; fi
    done <<EOF
$strays
EOF
  fi
fi

say "== 2. Charte globale : liens vers agent-config/AGENTS.md"
for l in "$CLAUDE_DIR/CLAUDE.md" "$CODEX_DIR/AGENTS.md"; do
  if [ -L "$l" ]; then
    cur=$(readlink "$l")
    if [ "$cur" = "$NEW_CHARTER" ]; then
      ok "$l"
    elif [ "$cur" = "$AGENTS_HOME/AGENTS.md" ]; then
      todo "$l : $cur -> $NEW_CHARTER"
      if [ "$MODE" = apply ]; then ln -sfn "$NEW_CHARTER" "$l"; fi
    else
      warn "$l pointe vers $cur (inattendu) : laissé tel quel"
    fi
  elif [ -e "$l" ]; then
    warn "$l est un vrai fichier : le remplacer à la main par un lien vers $NEW_CHARTER"
  else
    todo "$l absent : lien vers $NEW_CHARTER"
    if [ "$MODE" = apply ]; then mkdir -p "$(dirname "$l")"; ln -s "$NEW_CHARTER" "$l"; fi
  fi
done
for sk in "$CLAUDE_DIR/skills" "$CODEX_DIR/skills"; do
  if [ "$(readlink "$sk" 2>/dev/null || true)" = "$AGENTS_HOME/skills" ]; then
    ok "$sk -> $AGENTS_HOME/skills (inchangé)"
  elif [ -e "$sk" ] || [ -L "$sk" ]; then
    warn "$sk ne pointe pas vers $AGENTS_HOME/skills"
  fi
done

say "== 3. Ancrages et liens de compatibilité à la racine"
for p in AGENTS.md skills .skill-lock.json rules/subagent-model-routing.md templates/AGENTS.md.template \
         hooks/lifecycle.sh hooks/guard.py hooks/post_tool_format.py hooks/watch_courses.py hooks/import_chatgpt.py \
         hooks/auto_obsidian.py hooks/git_backup_vaults.sh kb/__main__.py kb/hook.py kb/config.json bin/kb; do
  if [ -e "$AGENTS_HOME/$p" ]; then ok "$p"; else warn "$p introuvable"; fi
done

say "== 4. Consommateurs hors dépôt (lecture seule)"
for f in "$CLAUDE_DIR/settings.json" "$CODEX_DIR/hooks.json" "$LAUNCH_DIR"/*.plist \
         "$CLAUDE_DIR"/agents/*.md "$CODEX_DIR"/agents/*.toml; do
  [ -f "$f" ] || continue
  for p in $(grep -o -E "(~|$HOME)/\.agents/[A-Za-z0-9._/-]+" "$f" | sort -u); do
    abs=$(printf '%s' "$p" | sed -e "s#^~#$HOME#" -e "s#^$HOME/\.agents#$AGENTS_HOME#")
    # Fichiers de log (StandardOutPath…) : créés par launchd, seul leur dossier doit exister.
    case $p in */logs/*) chk=$(dirname "$abs") ;; *) chk=$abs ;; esac
    if [ -e "$chk" ]; then ok "$(basename "$f") : $p"; else warn "$(basename "$f") : $p ne résout pas"; fi
  done
done

case $MODE in
  apply) say "== Bilan : $pending action(s) faite(s), $problems point(s) à vérifier." ;;
  *)     say "== Bilan : $pending action(s) à faire, $problems point(s) à vérifier. Relancer avec --apply pour agir." ;;
esac
if [ "$MODE" = check ] && [ $((pending + problems)) -gt 0 ]; then exit 1; fi
exit 0
