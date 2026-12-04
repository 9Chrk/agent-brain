#!/bin/sh
# Test de bout en bout de `brain` dans un HOME jetable : aucune écriture hors de ce HOME
# (le dépôt reçoit seulement build/, ignoré par git).
#   sh tests/smoke.sh
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d "${TMPDIR:-/tmp}/brain-smoke.XXXXXX")
trap 'rm -rf "$T"' EXIT
fails=0
pass() { printf '✓ %s\n' "$1"; }
fail() { printf '✗ %s\n' "$1" >&2; fails=$((fails + 1)); }
check() { if eval "$2"; then pass "$1"; else fail "$1"; fi; }

# PATH réduit : ni claude, ni codex, ni sy, pour ne rien toucher de réel.
BIN="$T/bin"
mkdir -p "$BIN"
for t in jq git sed awk grep find sort tr wc cut date mktemp readlink dirname basename cat cp mv rm ln mkdir ls head tail touch printf sh env; do
  p=$(command -v "$t" 2>/dev/null || true)
  [ -n "$p" ] && [ -x "$p" ] && ln -sf "$p" "$BIN/$t"
done
newhome() { H="$T/home$1"; mkdir -p "$H"; }
brain() { env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" sh "$ROOT/brain" "$@"; }

echo "── packs de skills"
missing=""
for d in "$ROOT"/skills/*/; do
  s=$(basename "$d")
  n=$(grep -v '^#' "$ROOT/modules/skill-packs.txt" | cut -d'|' -f3 | tr ' ' '\n' | grep -cx "$s" || true)
  [ "$n" = 1 ] || missing="$missing $s($n)"
done
check "chaque skill est dans exactement un pack" '[ -z "$missing" ] || { echo "  →$missing" >&2; false; }'

echo "── profil minimal, machine vierge"
newhome 1
brain apply --profile "$ROOT/profiles/minimal.conf" >"$T/out1" 2>&1 || { cat "$T/out1"; exit 1; }
check "CLAUDE.md relié à la charte générée" '[ "$(readlink "$H/.claude/CLAUDE.md")" = "$ROOT/build/AGENTS.md" ]'
check "charte de base : 6 sections numérotées" '[ "$(grep -c "^## [0-9]" "$ROOT/build/AGENTS.md")" = 6 ]'
check "aucune variable non rendue" '! grep -q "{{AGENTS_HOME}}\|{{AGENT_VAULT\|{{PERSONAL_VAULT\|{{CLIENTS" "$ROOT/build/AGENTS.md"'
check "skills reliées au sous-ensemble choisi" '[ "$(readlink "$H/.claude/skills")" = "$ROOT/build/skills" ] && [ -f "$H/.claude/skills/systematic-debugging/SKILL.md" ] && [ ! -e "$H/.claude/skills/design" ]'
check "Codex non touché" '[ ! -e "$H/.codex" ]'
check "pas de coffre créé" '[ ! -e "$H/Obsidian" ]'

echo "── profil complet (Claude + Codex, coffres neufs, Synapse, MCP)"
newhome 2
brain apply --profile "$ROOT/profiles/complet.conf" >"$T/out2" 2>&1 || { cat "$T/out2"; exit 1; }
check "charte complète : 11 sections" '[ "$(grep -c "^## [0-9]" "$ROOT/build/AGENTS.md")" = 11 ]'
check "chemin du coffre rendu dans la charte" 'grep -q "~/Obsidian/AgentVault" "$ROOT/build/AGENTS.md"'
check "Codex : AGENTS.md et skills (toutes)" '[ -L "$H/.codex/AGENTS.md" ] && [ "$(readlink "$H/.codex/skills")" = "$ROOT/skills" ]'
check "coffre technique créé depuis le gabarit" '[ -f "$H/Obsidian/AgentVault/00-Index/MEMORY.md" ] && [ -d "$H/Obsidian/AgentVault/03-Debug-Runbooks" ] && [ ! -e "$H/Obsidian/AgentVault/01-Projets/.gitkeep" ]'
check "coffre personnel créé" '[ -f "$H/Obsidian/PersonalVault/01-Cours/index-cours.md" ]'
check "hooks Claude : format + capture" 'jq -e ".hooks.PostToolUse and .hooks.Stop and .hooks.SessionEnd and .hooks.SessionStart" "$H/.claude/settings.json" >/dev/null'
check "sans sy, pas de garde-fou bloquant" '! jq -e ".hooks.PreToolUse" "$H/.claude/settings.json" >/dev/null'
check "hooks Codex" 'jq -e ".hooks.Stop[0].hooks[0].command | contains(\"--client codex\")" "$H/.codex/hooks.json" >/dev/null'
check "MCP Codex ajouté" 'grep -q "^\[mcp_servers.obsidian\]" "$H/.codex/config.toml" && grep -q "^\[mcp_servers.personal-vault\]" "$H/.codex/config.toml"'
check "avertissement sy affiché" 'grep -q "sy introuvable" "$T/out2"'

echo "── idempotence"
cp "$H/.claude/settings.json" "$T/s.before"
brain apply --profile "$ROOT/profiles/complet.conf" >"$T/out3" 2>&1
check "second passage sans changement" '! grep -q "^✓" "$T/out3" && cmp -s "$T/s.before" "$H/.claude/settings.json"'
check "MCP Codex non dupliqué" '[ "$(grep -c "^\[mcp_servers.obsidian\]" "$H/.codex/config.toml")" = 1 ]'

echo "── retour au minimal : ce qui n'est plus choisi est retiré, le reste est conservé"
jq '.hooks.Notification = [{"hooks":[{"type":"command","command":"echo perso"}]}] | .theme = "dark"' "$H/.claude/settings.json" >"$T/s" && mv "$T/s" "$H/.claude/settings.json"
brain apply --profile "$ROOT/profiles/minimal.conf" >"$T/out4" 2>&1
check "liens Codex retirés" '[ ! -e "$H/.codex/AGENTS.md" ] && [ ! -e "$H/.codex/skills" ]'
check "hooks brain retirés, hook et réglage perso gardés" '! jq -e ".hooks.Stop" "$H/.claude/settings.json" >/dev/null && jq -e ".hooks.Notification and .theme == \"dark\"" "$H/.claude/settings.json" >/dev/null'
check "coffres conservés" '[ -f "$H/Obsidian/AgentVault/00-Index/MEMORY.md" ]'

echo "── dossier skills existant avec une skill perso"
newhome 3
mkdir -p "$H/.claude/skills/ma-skill" && echo perso >"$H/.claude/skills/ma-skill/SKILL.md"
echo "perso" >"$H/.claude/CLAUDE.md"
brain apply --profile "$ROOT/profiles/minimal.conf" >"$T/out5" 2>&1
check "skill perso intacte, skills ajoutées une par une" '[ -f "$H/.claude/skills/ma-skill/SKILL.md" ] && [ -L "$H/.claude/skills/brainstorming" ] && [ ! -L "$H/.claude/skills" ]'
check "CLAUDE.md perso non écrasé sans --force" '[ ! -L "$H/.claude/CLAUDE.md" ] && grep -q "n.est pas géré par brain" "$T/out5"'
brain apply --force --profile "$ROOT/profiles/minimal.conf" >/dev/null 2>&1
check "--force sauvegarde puis relie" '[ -L "$H/.claude/CLAUDE.md" ] && ls "$H/.claude/" | grep -q "CLAUDE.md.bak-"'
brain uninstall >/dev/null 2>&1
check "uninstall retire les liens de brain, garde la skill perso" '[ ! -L "$H/.claude/CLAUDE.md" ] && [ ! -e "$H/.claude/skills/brainstorming" ] && [ -f "$H/.claude/skills/ma-skill/SKILL.md" ]'

echo "── ancienne installation (liens vers ~/.agents) migrée"
newhome 4
mkdir -p "$H/.claude"
ln -s "$H/.agents/AGENTS.md" "$H/.claude/CLAUDE.md"
ln -s "$H/.agents/skills" "$H/.claude/skills"
brain apply --profile "$ROOT/profiles/minimal.conf" >/dev/null 2>&1
check "liens repointés vers la nouvelle charte" '[ "$(readlink "$H/.claude/CLAUDE.md")" = "$ROOT/build/AGENTS.md" ]'

echo "── questionnaire interactif (réponses au clavier simulées)"
newhome 5
# clients=Claude, règles=1 (browser), mémoire=2 (agent), dossier, nom, git, extras, MCP=2 (non), Synapse=1 (non),
# packs=1 4, format=2 (non), confirmer=Entrée
printf '1\n1\n2\n\n\n\n\n2\n1\n1 4\n2\n\n' >"$T/answers"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_TTY="$T/answers" sh "$ROOT/brain" setup >"$T/out6" 2>&1 </dev/null || { tail -n 30 "$T/out6"; fail "setup interactif"; }
P="$H/.config/agent-brain/profile.conf"
check "profil écrit" '[ -f "$P" ]'
check "réponses retenues" 'grep -q "^MEMORY=.agent." "$P" && grep -q "^SKILLS=.method git web." "$P" && grep -q "^CHARTER=.core browser." "$P" && grep -q "^HOOKS=.." "$P"'
check "coffre créé par le questionnaire" '[ -f "$H/Obsidian/AgentVault/00-Index/MEMORY.md" ]'

echo "── setup --yes et --dry-run"
newhome 6
brain setup --yes --dry-run >"$T/out7" 2>&1
check "--dry-run n'écrit rien dans HOME" '[ -z "$(ls -A "$H")" ]'
brain setup --yes >/dev/null 2>&1
check "--yes applique les valeurs par défaut" '[ -L "$H/.claude/CLAUDE.md" ] && [ -f "$H/.config/agent-brain/profile.conf" ]'

echo
if [ "$fails" = 0 ]; then echo "tous les tests passent"; else echo "$fails échec(s)" >&2; exit 1; fi
