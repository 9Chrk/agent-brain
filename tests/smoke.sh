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
for t in jq git sed awk grep find sort tr wc cut date mktemp readlink dirname basename cat cp mv rm ln mkdir rmdir ls head tail touch printf sh env nice chmod; do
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
  [ "$n" -le 1 ] || missing="$missing $s($n)"
done
check "aucune skill dans deux packs" '[ -z "$missing" ] || { echo "  →$missing" >&2; false; }'

echo "── profil minimal, machine vierge"
newhome 1
brain apply --profile "$ROOT/profiles/minimal.conf" >"$T/out1" 2>&1 || { cat "$T/out1"; exit 1; }
check "CLAUDE.md relié à la charte générée" '[ "$(readlink "$H/.claude/CLAUDE.md")" = "$ROOT/build/AGENTS.md" ]'
check "charte de base : 5 sections numérotées" '[ "$(grep -c "^## [0-9]" "$ROOT/build/AGENTS.md")" = 5 ]'
check "aucune variable non rendue" '! grep -q "{{AGENTS_HOME}}\|{{DA_PERSONNELLE}}\|{{GITHUB_USER}}\|{{AGENT_VAULT\|{{PERSONAL_VAULT\|{{CLIENTS" "$ROOT/build/AGENTS.md"'
check "skills reliées au sous-ensemble choisi" '[ "$(readlink "$H/.claude/skills")" = "$ROOT/build/skills" ] && [ -f "$H/.claude/skills/systematic-debugging/SKILL.md" ] && [ ! -e "$H/.claude/skills/design" ]'
check "Codex non touché" '[ ! -e "$H/.codex" ]'
check "pas de coffre créé" '[ ! -e "$H/Obsidian" ]'

echo "── profil complet (Claude + Codex, coffres neufs, Synapse, MCP)"
newhome 2
brain apply --profile "$ROOT/profiles/complet.conf" >"$T/out2" 2>&1 || { cat "$T/out2"; exit 1; }
check "charte complète : 10 sections" '[ "$(grep -c "^## [0-9]" "$ROOT/build/AGENTS.md")" = 10 ]'
check "mémoire : une seule section, coffre personnel et Synapse dedans" 'sed -n "/^## [0-9]*\. Mémoire$/,/^## /p" "$ROOT/build/AGENTS.md" | grep -q "Coffre personnel" && sed -n "/^## [0-9]*\. Mémoire$/,/^## /p" "$ROOT/build/AGENTS.md" | grep -q "Synapse remplit"'
check "chemin du coffre rendu dans la charte" 'grep -q "~/Obsidian/AgentVault" "$ROOT/build/AGENTS.md"'
check "Codex : AGENTS.md et skills (toutes)" '[ -L "$H/.codex/AGENTS.md" ] && [ "$(readlink "$H/.codex/skills")" = "$ROOT/skills" ]'
check "coffre technique créé depuis le gabarit" '[ -f "$H/Obsidian/AgentVault/00-Index/MEMORY.md" ] && [ -d "$H/Obsidian/AgentVault/03-Debug-Runbooks" ] && [ ! -e "$H/Obsidian/AgentVault/01-Projets/.gitkeep" ]'
check "coffre personnel créé" '[ -f "$H/Obsidian/PersonalVault/01-Cours/index-cours.md" ]'
check "hooks Claude : format + capture" 'jq -e ".hooks.PostToolUse and .hooks.Stop and .hooks.SessionEnd and .hooks.SessionStart" "$H/.claude/settings.json" >/dev/null'
check "sans sy, pas de garde-fou sy-guard" '! grep -q "sy-guard" "$H/.claude/settings.json" "$H/.codex/hooks.json"'
check "garde-fous du gabarit branchés en place" 'jq -e "[.hooks.PreToolUse[].hooks[].command] | any(contains(\"$ROOT/hooks/git-guard.sh'\''\"))" "$H/.claude/settings.json" >/dev/null'
check "Codex : garde-fous avec --client codex" 'grep -q "git-guard.sh'\'' --client codex" "$H/.codex/hooks.json"'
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
# clients=Claude, règles=3 (browser), DA=2 (local-starter), mémoire=2 (agent), dossier, nom, git, extras,
# MCP=2 (non), Synapse=1 (non), packs=2 5 (method git), hooks=rien, confirmer=Entrée
printf '1\n3\n2\n2\n\n\n\n\n2\n1\n2 5\nrien\n\n' >"$T/answers"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_TTY="$T/answers" sh "$ROOT/brain" setup >"$T/out6" 2>&1 </dev/null || { tail -n 30 "$T/out6"; fail "setup interactif"; }
P="$H/.config/agent-brain/profile.conf"
check "accueil premier lancement affiché" 'grep -q "Bienvenue dans agent-brain" "$T/out6"'
check "profil écrit" '[ -f "$P" ]'
check "réponses retenues" 'grep -q "^MEMORY=.agent." "$P" && grep -q "^DA_MODE=.local-starter." "$P" && grep -q "^SKILLS=.method git web." "$P" && grep -q "^CHARTER=.core browser." "$P" && grep -q "^HOOKS=.." "$P"'
check "DA de départ copiée en local et rendue dans la charte" '[ -f "$H/.config/agent-brain/da-personnelle.md" ] && grep -q "~/.config/agent-brain/da-personnelle.md" "$ROOT/build/AGENTS.md"'
check "coffre créé par le questionnaire" '[ -f "$H/Obsidian/AgentVault/00-Index/MEMORY.md" ]'

echo "── DA personnelle vierge en local (DA_MODE=local-blank)"
newhome 12
printf "CLIENTS='claude'\nCHARTER='core'\nDA_MODE='local-blank'\nSKILLS='method'\nHOOKS=''\nMEMORY='none'\n" >"$T/p12"
brain apply --profile "$T/p12" >"$T/out12" 2>&1 || { cat "$T/out12"; exit 1; }
check "DA vierge créée hors dépôt" '[ -f "$H/.config/agent-brain/da-personnelle.md" ] && grep -q "À compléter selon tes goûts" "$H/.config/agent-brain/da-personnelle.md"'
check "charte pointe vers la DA locale" 'grep -q "~/.config/agent-brain/da-personnelle.md" "$ROOT/build/AGENTS.md"'

echo "── découverte : une skill et une règle ajoutées au dépôt apparaissent sans toucher au script"
R2="$T/repo"
mkdir -p "$R2"
for d in brain brain.conf lib charter modules skills templates rules hooks vault-templates profiles; do cp -R "$ROOT/$d" "$R2/"; done
mkdir -p "$R2/skills/ma-nouvelle-skill" && printf -- '---\nname: ma-nouvelle-skill\n---\n' >"$R2/skills/ma-nouvelle-skill/SKILL.md"
printf '\n## Règle maison\n- **Toujours** écrire les commits en français.\n' >"$R2/charter/70-maison.md"
newhome 7
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 sh "$R2/brain" list >"$T/out8" 2>&1
check "skill non classée listée dans le pack other" 'grep -q "^  other" "$T/out8" && grep -q "ma-nouvelle-skill" "$T/out8"'
check "fragment de charte sans marqueur proposé" 'grep -q "maison.*Règle maison.*au choix" "$T/out8"'
printf 'CLIENTS="claude"\nCHARTER="core maison"\nSKILLS="other"\nHOOKS=""\nMEMORY="none"\n' >"$T/p8"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 sh "$R2/brain" apply --profile "$T/p8" >"$T/out9" 2>&1 || cat "$T/out9"
check "pack other installé" '[ -f "$H/.claude/skills/ma-nouvelle-skill/SKILL.md" ]'
check "règle maison dans la charte, marqueurs retirés" 'grep -q "^## [0-9]*\. Règle maison" "$R2/build/AGENTS.md" && ! grep -q "brain:" "$R2/build/AGENTS.md"'
# clients=Claude, règles=4 (maison), DA=1 (repo), mémoire=aucune, packs=10 (other), hooks=rien, confirmer
printf '1\n4\n1\n1\n10\nrien\n\n' >"$T/answers2"
newhome 8
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 BRAIN_TTY="$T/answers2" sh "$R2/brain" setup --dry-run >"$T/out10" 2>&1 || { tail -n 20 "$T/out10"; fail "setup avec nouveautés"; }
check "questionnaire : règle maison et pack other proposés" 'grep -q "Règle maison" "$T/out10" && grep -q "Autres skills" "$T/out10"'

echo "── setup --yes et --dry-run"
newhome 6
brain setup --yes --dry-run >"$T/out7" 2>&1
check "--dry-run n'écrit rien dans HOME" '[ -z "$(ls -A "$H")" ]'
brain setup --yes >/dev/null 2>&1
check "--yes applique les valeurs par défaut" '[ -L "$H/.claude/CLAUDE.md" ] && [ -f "$H/.config/agent-brain/profile.conf" ]'

echo "── garde-fous sans Synapse : la synchro de démarrage reste branchée"
newhome 9
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='method'\nHOOKS='guards'\nMEMORY='none'\n" >"$T/guards.conf"
brain apply --profile "$T/guards.conf" >"$T/out9" 2>&1 || { cat "$T/out9"; exit 1; }
check "sy-session-start branché sans le groupe synapse" 'jq -e "[.hooks.SessionStart[].hooks[].command] | any(contains(\"sy-session-start.sh\"))" "$H/.claude/settings.json" >/dev/null'
check "capture Synapse absente sans le groupe synapse" '! grep -q "sy-capture" "$H/.claude/settings.json"'

echo "── brain update : mise à jour automatique (clone, pull, apply, Synapse)"
newhome 11
# Un « origin » local fait du commit courant du dépôt, et un clone qui joue ~/.agents.
# L'origin part d'une copie du commit courant, sans son historique : la CI travaille sur un
# clone superficiel, dont git refuse de pousser l'historique vers un dépôt vide.
mkdir -p "$T/seed" && git -C "$ROOT" archive HEAD | tar -x -C "$T/seed"
git -C "$T/seed" init -q -b main && git -C "$T/seed" add -A
git -C "$T/seed" -c user.email=t@e -c user.name=t commit -q -m seed
git clone -q --bare "$T/seed" "$T/origin.git"
git clone -q "$T/origin.git" "$H/.agents"
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='method'\nHOOKS='guards'\nMEMORY='none'\n" >"$T/up.conf"
up() { env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up.conf" sh "$H/.agents/brain" update >>"$T/out11" 2>&1; }
ST="$H/.local/state/agent-brain"
up
check "premier update : profil appliqué, commit noté" '[ -L "$H/.claude/CLAUDE.md" ] && [ "$(cat "$ST/brain-applied")" = "$(git -C "$H/.agents" rev-parse HEAD)" ]'
check "premier update : note pour la prochaine session" 'grep -q "agent-brain à jour" "$ST/update-note"'
rm -f "$ST/update-note"
up
check "rien de nouveau : pas de second apply" '[ ! -f "$ST/update-note" ]'
git clone -q "$T/origin.git" "$T/dev"
printf -- '- Règle tombée du ciel : toujours relire.\n' >>"$T/dev/charter/10-core.md"
git -C "$T/dev" add charter && git -C "$T/dev" -c user.email=t@e -c user.name=t commit -q -m ciel
git -C "$T/dev" push -q origin HEAD 2>/dev/null
up
check "commit arrivé sur main : pull + apply sans intervention" 'grep -q "Règle tombée du ciel" "$H/.agents/build/AGENTS.md" && grep -q "agent-brain à jour" "$ST/update-note"'
printf 'x\n' >>"$H/.agents/README.md"
up
check "clone modifié à la main : mise à jour sautée, journalisée" 'grep -q "mise à jour sautée" "$ST/update.log"'
git -C "$H/.agents" checkout -q README.md
# Synapse : clone suivi, cargo factice qui « compile » un binaire sy.
git init -q -b main "$T/syn-origin" && git -C "$T/syn-origin" -c user.email=t@e -c user.name=t commit -q --allow-empty -m v1
git clone -q "$T/syn-origin" "$T/syn"
printf '#!/bin/sh\nmkdir -p target/release && printf "#!/bin/sh\\necho sy-neuf\\n" >target/release/sy && chmod +x target/release/sy\n' >"$BIN/cargo"
chmod +x "$BIN/cargo"
printf "SYNAPSE_SRC='%s'\n" "$T/syn" >>"$T/up.conf"
up
check "Synapse suivi : sy recompilé et installé" '[ "$("$H/.local/bin/sy")" = sy-neuf ] && grep -q "Synapse recompilé" "$ST/update-note"'
rm -f "$H/.local/bin/sy"
up
check "Synapse inchangé : pas de recompilation" '[ ! -e "$H/.local/bin/sy" ]'
printf "AUTO_UPDATE='off'\n" >>"$T/up.conf"
up
check "AUTO_UPDATE=off : rien" 'tail -n 1 "$T/out11" | grep -q "désactivée"'

echo "── multi-clients étendu (Claude + Codex + Gemini + Cursor + agents)"
newhome 13
cat >"$T/mc.conf" <<'EOF'
CLIENTS='claude codex gemini cursor agents'
CHARTER='core'
SKILLS='method'
HOOKS=''
MEMORY='agent'
MCP='yes'
EOF
brain apply --profile "$T/mc.conf" >"$T/out13" 2>&1 || { cat "$T/out13"; exit 1; }
check "multi-clients : liens charte créés" '[ -L "$H/.gemini/GEMINI.md" ] && [ -L "$H/.cursor/rules/agent-brain.mdc" ] && [ -L "$H/.config/agents/AGENTS.md" ]'
check "multi-clients : liens skills créés" '[ -L "$H/.gemini/skills" ] && [ -L "$H/.cursor/skills" ] && [ -L "$H/.config/agents/skills" ]'
check "multi-clients : CLIENTS_LABEL contient Gemini CLI" 'grep -q "Gemini CLI" "$ROOT/build/AGENTS.md"'
check "multi-clients : MCP écrit pour Gemini et Cursor" 'jq -e ".mcpServers.obsidian.args[-1] == \"$H/Obsidian/AgentVault\"" "$H/.gemini/settings.json" >/dev/null && jq -e ".mcpServers.obsidian.args[-1] == \"$H/Obsidian/AgentVault\"" "$H/.cursor/mcp.json" >/dev/null'
cp "$H/.gemini/settings.json" "$T/gem.before"
brain apply --profile "$T/mc.conf" >"$T/out13b" 2>&1 || { cat "$T/out13b"; exit 1; }
check "multi-clients : idempotence au second passage" '! grep -q "^✓" "$T/out13b" && cmp -s "$T/gem.before" "$H/.gemini/settings.json"'
rm "$H/.gemini/GEMINI.md" && echo "perso" >"$H/.gemini/GEMINI.md"
brain apply --profile "$T/mc.conf" >"$T/out13c" 2>&1 || { cat "$T/out13c"; exit 1; }
check "multi-clients : GEMINI.md perso intact sans --force" '[ ! -L "$H/.gemini/GEMINI.md" ] && grep -q "n.est pas géré par brain" "$T/out13c"'
brain apply --force --profile "$T/mc.conf" >/dev/null 2>&1
check "multi-clients : --force sauvegarde puis relie GEMINI.md" '[ -L "$H/.gemini/GEMINI.md" ] && ls "$H/.gemini/" | grep -q "GEMINI\.md\.bak-"'
brain apply --profile "$ROOT/profiles/minimal.conf" >/dev/null 2>&1
check "multi-clients : retrait de gemini/cursor/agents débranche leurs liens" '[ ! -e "$H/.gemini/GEMINI.md" ] && [ ! -e "$H/.gemini/skills" ] && [ ! -e "$H/.cursor/rules/agent-brain.mdc" ] && [ ! -e "$H/.config/agents/AGENTS.md" ]'
brain apply --profile "$T/mc.conf" >/dev/null 2>&1
echo "perso-cursor" >"$H/.cursor/rules/autre.mdc"
brain uninstall >/dev/null 2>&1
check "multi-clients : uninstall retire uniquement les liens owned" '[ ! -e "$H/.gemini/GEMINI.md" ] && [ ! -e "$H/.cursor/rules/agent-brain.mdc" ] && [ ! -e "$H/.config/agents/AGENTS.md" ] && [ -f "$H/.cursor/rules/autre.mdc" ]'
newhome 14
mkdir -p "$H/.gemini"
brain setup --yes --dry-run >"$T/out14" 2>&1 || { cat "$T/out14"; exit 1; }
check "détection auto de gemini quand ~/.gemini existe" 'grep -q "Clients.*gemini" "$T/out14"'

echo
if [ "$fails" = 0 ]; then echo "tous les tests passent"; else echo "$fails échec(s)" >&2; exit 1; fi
