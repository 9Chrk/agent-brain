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
for t in jq git sed awk grep find sort tr wc cut date mktemp readlink dirname basename cat cp mv rm ln mkdir rmdir ls head tail touch printf sh env nice chmod sha256sum shasum openssl tar gzip uname cksum cmp; do
  p=$(command -v "$t" 2>/dev/null || true)
  [ -n "$p" ] && [ -x "$p" ] && ln -sf "$p" "$BIN/$t"
done
for _tp in /usr/bin/true /bin/true; do [ -x "$_tp" ] && ln -sf "$_tp" "$BIN/true" && break; done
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
# préréglage=4 (sur mesure), clients=Claude, règles=3 (browser), DA=2 (local-starter), mémoire=2 (agent), dossier, nom, git, extras,
# MCP=2 (non), Synapse=1 (non), packs=2 5 (method git), hooks=rien, confirmer=Entrée
printf '4\n1\n3\n2\n2\n\n\n\n\n2\n1\n2 5\nrien\n\n' >"$T/answers"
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
# préréglage=4 (sur mesure), clients=Claude, règles=4 (maison), DA=1 (repo), mémoire=aucune, packs=10 (other), hooks=rien, confirmer
printf '4\n1\n4\n1\n1\n10\nrien\n\n' >"$T/answers2"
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

echo "── appropriation du fork : brain setup sur un fork non personnalisé"
newhome 13
F13="$T/fork13"
mkdir -p "$F13"
for d in brain brain.conf .skill-lock.json lib charter modules skills templates rules hooks vault-templates profiles scripts; do cp -R "$ROOT/$d" "$F13/"; done
cat <<'EOS' >"$F13/brain.conf"
GITHUB_USER="9Chrk"
AUTHOR_NAME="Jawad"
HOUSE_SKILL_PREFIXES="9chrk-"
NEW_SKILL_PREFIX="9chrk-"
EXEMPT_PATHS="*/ULB/*:*/ulb-*:*/ULBVault/*"
EOS
git -C "$F13" init -q -b main && git -C "$F13" add -A
git -C "$F13" config user.email "alex@example.com"
git -C "$F13" config user.name "Alex Martin"
git -C "$F13" commit -q -m "seed fork"
git -C "$F13" remote add origin https://github.com/alex/agent-brain.git
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$F13" sh "$F13/brain" setup --yes --dry-run >"$T/out13dry" 2>&1 || { cat "$T/out13dry"; exit 1; }
check "fork --dry-run ne modifie pas brain.conf" 'grep -q "GITHUB_USER=\"9Chrk\"" "$F13/brain.conf"'
# 5 écrans fork (Entrée x4, 2=commit oui) + préréglage 4 (sur mesure) + minimal (Claude, core, repo, none, method, rien, confirmer)
printf '\n\n\n\n2\n4\n1\n1\n1\n1\n1\nrien\n\n' >"$T/answers13"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$F13" BRAIN_TTY="$T/answers13" sh "$F13/brain" setup >"$T/out13" 2>&1 || { cat "$T/out13"; exit 1; }
check "fork : GITHUB_USER et AUTHOR_NAME mis à jour" 'grep -q "^GITHUB_USER=\"alex\"" "$F13/brain.conf" && grep -q "^AUTHOR_NAME=\"Alex Martin\"" "$F13/brain.conf"'
check "fork : HOUSE_SKILL_PREFIXES garde 9chrk- + alex-" 'grep -q "^HOUSE_SKILL_PREFIXES=\"9chrk- alex-\"" "$F13/brain.conf" && grep -q "^NEW_SKILL_PREFIX=\"alex-\"" "$F13/brain.conf"'
check "fork : ULB absent des EXEMPT_PATHS" '! grep -q "ULB" "$F13/brain.conf"'
check "fork : commit local créé pour brain.conf" 'git -C "$F13" log -1 --pretty=%s | grep -q "chore: personnalise brain.conf pour alex"'
check "fork : audit des skills vert après personnalisation" 'AUDIT_ROOT="$F13" sh "$F13/scripts/skills-audit.sh" >/dev/null 2>&1'

echo "── brain upgrade : protection brain.conf et synchro upstream sans auto-fusion"
newhome 14
mkdir -p "$T/wt14"
for d in .gitattributes brain brain.conf lib charter modules skills templates rules hooks vault-templates profiles scripts; do cp -R "$ROOT/$d" "$T/wt14/"; done
git -C "$T/wt14" init -q -b main && git -C "$T/wt14" add -A
git -C "$T/wt14" -c user.email=u@e -c user.name=Upstream commit -q -m "base upstream"
git clone -q --bare "$T/wt14" "$T/upstream14.git"
git clone -q --bare "$T/wt14" "$T/fork-orig14.git"
git clone -q "$T/fork-orig14.git" "$H/.agents"
sed 's/^GITHUB_USER=.*/GITHUB_USER="alex"/' "$H/.agents/brain.conf" >"$H/.agents/brain.conf.tmp" && mv "$H/.agents/brain.conf.tmp" "$H/.agents/brain.conf"
git -C "$H/.agents" add brain.conf && git -C "$H/.agents" -c user.email=a@e -c user.name=Alex commit -q -m "fork brain.conf"
git -C "$H/.agents" push -q origin HEAD:main 2>/dev/null
git -C "$H/.agents" remote add upstream "$T/upstream14.git"
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='method'\nHOOKS='guards'\nMEMORY='none'\n" >"$T/up14.conf"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" sh "$H/.agents/brain" apply --profile "$T/up14.conf" >/dev/null 2>&1
check "merge.ours.driver=true configuré par apply" '[ "$(git -C "$H/.agents" config --get merge.ours.driver)" = true ]'
git clone -q "$T/upstream14.git" "$T/updev14"
printf '\n- Règle upstream T-008 : toujours tracer.\n' >>"$T/updev14/charter/10-core.md"
sed 's/^GITHUB_USER=.*/GITHUB_USER="upstream-mod"/' "$T/updev14/brain.conf" >"$T/updev14/brain.conf.tmp" && mv "$T/updev14/brain.conf.tmp" "$T/updev14/brain.conf"
git -C "$T/updev14" add charter/10-core.md brain.conf && git -C "$T/updev14" -c user.email=u@e -c user.name=Upstream commit -q -m "upstream rule + brain.conf"
git -C "$T/updev14" push -q origin main 2>/dev/null
ST14="$H/.local/state/agent-brain"
rm -f "$ST14/update-note"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up14.conf" sh "$H/.agents/brain" update >"$T/out14up" 2>&1
check "update signale upstream sans fusionner" 'grep -q "brain upgrade" "$ST14/update-note" && ! grep -q "Règle upstream T-008" "$H/.agents/charter/10-core.md"'
rm -f "$ST14/update-note"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up14.conf" sh "$H/.agents/brain" update >"$T/out14up2" 2>&1
check "notification upstream non dupliquée pour le même SHA" '[ ! -e "$ST14/update-note" ]'
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up14.conf" sh "$H/.agents/brain" upgrade --dry-run >"$T/out14dry" 2>&1
check "upgrade --dry-run liste le commit sans fusionner" 'grep -q "upstream rule + brain.conf" "$T/out14dry" && ! grep -q "Règle upstream T-008" "$H/.agents/charter/10-core.md"'
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 GIT_CONFIG_NOSYSTEM=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up14.conf" sh "$H/.agents/brain" upgrade >"$T/out14noid" 2>&1 || true
check "upgrade sans identité git refuse clairement sans fusionner" 'grep -q "identité git absente" "$T/out14noid" && ! grep -q "Règle upstream T-008" "$H/.agents/charter/10-core.md"'
git -C "$H/.agents" config user.email a@e && git -C "$H/.agents" config user.name Alex
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up14.conf" sh "$H/.agents/brain" upgrade >"$T/out14" 2>&1 || { cat "$T/out14"; exit 1; }
check "upgrade fusionne sans écraser brain.conf (merge=ours)" 'grep -q "^GITHUB_USER=\"alex\"" "$H/.agents/brain.conf"'
check "upgrade intègre la charte upstream et réapplique" 'grep -q "Règle upstream T-008" "$H/.agents/build/AGENTS.md"'

echo "── brain doctor : prérequis, absence de jq, JSON corrompu et alerte setup"
newhome 15
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='method'\nHOOKS='format'\nMEMORY='none'\n" >"$T/doc15.conf"
brain apply --profile "$T/doc15.conf" >/dev/null 2>&1
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_PROFILE="$T/doc15.conf" \
  sh "$ROOT/brain" doctor >"$T/out15ok" 2>&1
check "brain doctor sain sort en 0" 'grep -q "Diagnostic sain" "$T/out15ok"'

BIN_NOJQ="$T/bin-nojq"
mkdir -p "$BIN_NOJQ"
for _f in "$BIN"/*; do
  [ "$(basename "$_f")" = "jq" ] && continue
  ln -sf "$_f" "$BIN_NOJQ/$(basename "$_f")"
done
printf '#!/bin/sh\nexit 0\n' >"$BIN_NOJQ/apt-get" && chmod +x "$BIN_NOJQ/apt-get"
if env -i HOME="$H" PATH="$BIN_NOJQ" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_PROFILE="$T/doc15.conf" \
  sh "$ROOT/brain" doctor >"$T/out15nojq" 2>&1; then
  fail "brain doctor sans jq (hooks actifs) doit sortir en 1"
else
  check "brain doctor sans jq propose la commande d'installation" 'grep -q "sudo apt install jq" "$T/out15nojq"'
fi

printf '4\n1\n\n1\n1\n\nrien\n\n' >"$T/ans15"
env -i HOME="$H" PATH="$BIN_NOJQ" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_TTY="$T/ans15" \
  sh "$ROOT/brain" setup --dry-run >"$T/out15setup" 2>&1 </dev/null || true
check "brain setup sans jq affiche une alerte précoce" 'grep -q "jq absent" "$T/out15setup" && grep -q "sudo apt install jq" "$T/out15setup"'

printf '{json-invalide\n' >"$H/.claude/settings.json"
if env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_PROFILE="$T/doc15.conf" \
  sh "$ROOT/brain" doctor >"$T/out15badjson" 2>&1; then
  fail "brain doctor avec settings.json corrompu doit sortir en 1"
else
  check "brain doctor détecte settings.json corrompu" 'grep -q "JSON corrompu" "$T/out15badjson"'
fi

echo "── multi-clients étendu (Claude + Codex + Gemini + Cursor + agents)"
newhome 16
cat >"$T/mc.conf" <<'EOF'
CLIENTS='claude codex gemini cursor agents'
CHARTER='core'
SKILLS='method'
HOOKS=''
MEMORY='agent'
MCP='yes'
EOF
brain apply --profile "$T/mc.conf" >"$T/out16" 2>&1 || { cat "$T/out16"; exit 1; }
check "multi-clients : liens charte créés" '[ -L "$H/.gemini/GEMINI.md" ] && [ -L "$H/.cursor/rules/agent-brain.mdc" ] && [ -L "$H/.config/agents/AGENTS.md" ]'
check "multi-clients : liens skills créés" '[ -L "$H/.gemini/skills" ] && [ -L "$H/.cursor/skills" ] && [ -L "$H/.config/agents/skills" ]'
check "multi-clients : CLIENTS_LABEL contient Gemini CLI" 'grep -q "Gemini CLI" "$ROOT/build/AGENTS.md"'
check "multi-clients : MCP écrit pour Gemini et Cursor" 'jq -e ".mcpServers.obsidian.args[-1] == \"$H/Obsidian/AgentVault\"" "$H/.gemini/settings.json" >/dev/null && jq -e ".mcpServers.obsidian.args[-1] == \"$H/Obsidian/AgentVault\"" "$H/.cursor/mcp.json" >/dev/null'
cp "$H/.gemini/settings.json" "$T/gem.before"
brain apply --profile "$T/mc.conf" >"$T/out16b" 2>&1 || { cat "$T/out16b"; exit 1; }
check "multi-clients : idempotence au second passage" '! grep -q "^✓" "$T/out16b" && cmp -s "$T/gem.before" "$H/.gemini/settings.json"'
rm "$H/.gemini/GEMINI.md" && echo "perso" >"$H/.gemini/GEMINI.md"
brain apply --profile "$T/mc.conf" >"$T/out16c" 2>&1 || { cat "$T/out16c"; exit 1; }
check "multi-clients : GEMINI.md perso intact sans --force" '[ ! -L "$H/.gemini/GEMINI.md" ] && grep -q "n.est pas géré par brain" "$T/out16c"'
brain apply --force --profile "$T/mc.conf" >/dev/null 2>&1
check "multi-clients : --force sauvegarde puis relie GEMINI.md" '[ -L "$H/.gemini/GEMINI.md" ] && ls "$H/.gemini/" | grep -q "GEMINI\.md\.bak-"'
brain apply --profile "$ROOT/profiles/minimal.conf" >/dev/null 2>&1
check "multi-clients : retrait de gemini/cursor/agents débranche leurs liens" '[ ! -e "$H/.gemini/GEMINI.md" ] && [ ! -e "$H/.gemini/skills" ] && [ ! -e "$H/.cursor/rules/agent-brain.mdc" ] && [ ! -e "$H/.config/agents/AGENTS.md" ]'
brain apply --profile "$T/mc.conf" >/dev/null 2>&1
echo "perso-cursor" >"$H/.cursor/rules/autre.mdc"
brain uninstall >/dev/null 2>&1
check "multi-clients : uninstall retire uniquement les liens owned" '[ ! -e "$H/.gemini/GEMINI.md" ] && [ ! -e "$H/.cursor/rules/agent-brain.mdc" ] && [ ! -e "$H/.config/agents/AGENTS.md" ] && [ -f "$H/.cursor/rules/autre.mdc" ]'
newhome 17
mkdir -p "$H/.gemini"
brain setup --yes --dry-run >"$T/out17" 2>&1 || { cat "$T/out17"; exit 1; }
check "détection auto de gemini quand ~/.gemini existe" 'grep -q "Clients.*gemini" "$T/out17"'

echo "── brain skills (inventaire, intégrité, dérive, orphelines)"
R3="$T/repo-skills"
mkdir -p "$R3"
for d in brain brain.conf lib charter modules skills templates rules hooks vault-templates profiles scripts .skill-lock.json; do cp -R "$ROOT/$d" "$R3/"; done
newhome 18
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='all'\nHOOKS=''\nMEMORY='none'\n" >"$T/p-sk"
bsk() { env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 sh "$R3/brain" --profile "$T/p-sk" "$@"; }
bsk skills status >"$T/sk1" 2>&1 || { cat "$T/sk1"; exit 1; }
check "brain skills status : packs, maison et tierce listés" 'grep -q "maison" "$T/sk1" && grep -q "tierce" "$T/sk1" && grep -q "Bilan" "$T/sk1"'
check "brain skills verify sain : retourne 0" 'bsk skills verify >"$T/skv0" 2>&1'
check "brain skills audit sain : retourne 0" 'bsk skills audit >"$T/ska0" 2>&1'
check "brain skills diff sain : aucun écart" 'bsk skills diff >"$T/skd0" 2>&1 && grep -q "Aucun écart" "$T/skd0"'
cp "$R3/skills/brainstorming/SKILL.md" "$T/bs.orig"
printf '\n<!-- mod -->\n' >>"$R3/skills/brainstorming/SKILL.md"
check "empreinte altérée : verify échoue et signale brainstorming" '! bsk skills verify >"$T/skv1" 2>&1 && grep -q "brainstorming" "$T/skv1"'
check "empreinte altérée : diff signale la dérive" 'bsk skills diff >"$T/skd1" 2>&1 && grep -q "brainstorming" "$T/skd1"'
cp "$T/bs.orig" "$R3/skills/brainstorming/SKILL.md"
mkdir -p "$R3/skills/extra-tierce"
printf -- '---\nname: extra-tierce\ndescription: test\n---\n' >"$R3/skills/extra-tierce/SKILL.md"
check "skill tierce non verrouillée : verify échoue" '! bsk skills verify >"$T/skv2" 2>&1 && grep -q "extra-tierce" "$T/skv2"'
check "skill non classée : diff la signale" 'bsk skills diff >"$T/skd2" 2>&1 && grep -q "extra-tierce" "$T/skd2"'
rm -rf "$R3/skills/extra-tierce"
rm -rf "$R3/skills/grilling"
check "skill orpheline dans verrou : verify échoue" '! bsk skills verify >"$T/skv3" 2>&1 && grep -q "grilling" "$T/skv3" && grep -q "orpheline" "$T/skv3"'
check "skill orpheline dans verrou : status la signale" 'bsk skills status >"$T/sk4" 2>&1 && grep -q "grilling" "$T/sk4"'

echo "── brain project (check, exempt, skip)"
newhome 19
P1="$T/proj-ok"
mkdir -p "$P1/docs/plan" "$P1/docs/design" "$P1/src"
printf 'CMD_CHECK: `true`\n' >"$P1/AGENTS.md"
ln -s AGENTS.md "$P1/CLAUDE.md"
printf -- '---\nphase: 2\n---\n' >"$P1/docs/plan/phases.md"
printf -- '---\nstatus: validée\n---\n' >"$P1/docs/design/DA.md"
printf 'echo ok\n' >"$P1/src/run.sh"
check "project check : projet conforme sort en 0" 'brain project check "$P1" >"$T/pr1" 2>&1 && grep -q "Score : 5/5" "$T/pr1"'

P2="$T/proj-light"
mkdir -p "$P2/docs/plan"
printf 'CMD_CHECK=true\n' >"$P2/AGENTS.md"
ln -s AGENTS.md "$P2/CLAUDE.md"
printf -- '---\nphase: 1\nmode: leger\n---\n' >"$P2/docs/plan/phases.md"
check "project check : mode léger sans DA.md sort en 0" 'brain project check "$P2" >"$T/pr2" 2>&1 && grep -q "Score : 4/4" "$T/pr2"'

P3="$T/proj-bad"
mkdir -p "$P3"
awk 'BEGIN { for (i = 1; i <= 320; i++) print "echo line_" i }' >"$P3/big.sh"
check "project check : projet incomplet + >300 lignes échoue" '! brain project check "$P3" >"$T/pr3" 2>&1 && grep -q "AGENTS.md" "$T/pr3" && grep -q "big.sh" "$T/pr3"'
brain project exempt "prototype jetable" -C "$P3" >"$T/pr4" 2>&1
check "project exempt : crée .agent-brain/exempt et check passe" 'grep -q "prototype jetable" "$P3/.agent-brain/exempt" && brain project check "$P3" >"$T/pr4b" 2>&1'
brain project exempt --remove -C "$P3" >/dev/null 2>&1
check "project exempt --remove : retire le marqueur" '[ ! -e "$P3/.agent-brain/exempt" ]'
brain project skip size-guard "legacy temporaire" -C "$P3" >/dev/null 2>&1
check "project skip : ajoute dérogation avec date" 'grep -q "^size-guard : legacy temporaire  # " "$P3/.agent-brain/skip" && brain project skip --list -C "$P3" | grep -q "size-guard"'
check "project skip : refuse self-protect" '! brain project skip self-protect "non" -C "$P3" >/dev/null 2>&1'
brain project skip --clear size-guard -C "$P3" >/dev/null 2>&1
check "project skip --clear : retire la dérogation" '[ ! -e "$P3/.agent-brain/skip" ]'

echo "── brain install-sy et mise à jour release Synapse (T-010)"
mkdir -p "$T/fake-bin-src" "$T/fake-release"
printf '#!/bin/sh\necho "sy v1.0.0-test"\n' >"$T/fake-bin-src/sy"
chmod +x "$T/fake-bin-src/sy"
tar -czf "$T/fake-release/sy-linux-x86_64.tar.gz" -C "$T/fake-bin-src" sy
_sha20=$(if command -v sha256sum >/dev/null 2>&1; then sha256sum "$T/fake-release/sy-linux-x86_64.tar.gz" | awk '{print $1}'; else shasum -a 256 "$T/fake-release/sy-linux-x86_64.tar.gz" | awk '{print $1}'; fi)
printf '%s  %s\n' "$_sha20" "sy-linux-x86_64.tar.gz" >"$T/fake-release/SHA256SUMS"

newhome 20
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SYNAPSE_RELEASE_BASE_URL="file://$T/fake-release" SYNAPSE_PLATFORM="Linux:x86_64" \
  sh "$ROOT/brain" install-sy >"$T/out20a" 2>&1 || { cat "$T/out20a"; exit 1; }
check "install-sy : binaire installé et SHA-256 vérifié" '[ -x "$H/.local/bin/sy" ] && "$H/.local/bin/sy" | grep -q "sy v1.0.0-test" && grep -q "SHA-256 vérifié" "$T/out20a"'
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SYNAPSE_RELEASE_BASE_URL="file://$T/fake-release" SYNAPSE_PLATFORM="Linux:x86_64" \
  sh "$ROOT/brain" install-sy >"$T/out20a2" 2>&1 || { cat "$T/out20a2"; exit 1; }
check "install-sy : second passage idempotent" 'grep -q "déjà à jour" "$T/out20a2"'

printf '%064d  %s\n' 0 "sy-linux-x86_64.tar.gz" >"$T/fake-release/SHA256SUMS"
if env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SYNAPSE_RELEASE_BASE_URL="file://$T/fake-release" SYNAPSE_PLATFORM="Linux:x86_64" \
  sh "$ROOT/brain" install-sy >"$T/out20b" 2>&1; then
  fail "install-sy : doit refuser une empreinte SHA-256 invalide"
else
  check "install-sy : empreinte invalide refusée sans écraser l'existant" '"$H/.local/bin/sy" | grep -q "sy v1.0.0-test" && grep -q "SHA-256 invalide" "$T/out20b"'
fi

printf '%s  %s\n' "$_sha20" "sy-linux-x86_64.tar.gz" >"$T/fake-release/SHA256SUMS"
mkdir -p "$T/Synapse.app/Contents/MacOS"
printf '#!/bin/sh\necho "sy app-bundle"\n' >"$T/Synapse.app/Contents/MacOS/sy"
chmod +x "$T/Synapse.app/Contents/MacOS/sy"
printf '#!/bin/sh\necho "sy sentinel"\n' >"$H/.local/bin/sy"
chmod +x "$H/.local/bin/sy"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SYNAPSE_RELEASE_BASE_URL="file://$T/fake-release" SYNAPSE_PLATFORM="Linux:x86_64" \
  SYNAPSE_APP_DIR="$T/Synapse.app" \
  sh "$ROOT/brain" install-sy >"$T/out20c" 2>&1 || { cat "$T/out20c"; exit 1; }
check "install-sy : bundle .app respecté sans écrasement" '"$H/.local/bin/sy" | grep -q "sy sentinel" && "$T/Synapse.app/Contents/MacOS/sy" | grep -q "sy app-bundle" && grep -q "app desktop Synapse" "$T/out20c"'

printf '#!/bin/sh\necho "sy v2.0.0-test"\n' >"$T/fake-bin-src/sy"
chmod +x "$T/fake-bin-src/sy"
tar -czf "$T/fake-release/sy-linux-x86_64.tar.gz" -C "$T/fake-bin-src" sy
_sha20v2=$(if command -v sha256sum >/dev/null 2>&1; then sha256sum "$T/fake-release/sy-linux-x86_64.tar.gz" | awk '{print $1}'; else shasum -a 256 "$T/fake-release/sy-linux-x86_64.tar.gz" | awk '{print $1}'; fi)
printf '%s  %s\n' "$_sha20v2" "sy-linux-x86_64.tar.gz" >"$T/fake-release/SHA256SUMS"

newhome 20u
mkdir -p "$T/wt20"
for d in .gitattributes brain brain.conf lib charter modules skills templates rules hooks vault-templates profiles scripts; do cp -R "$ROOT/$d" "$T/wt20/"; done
git -C "$T/wt20" init -q -b main && git -C "$T/wt20" add -A
git -C "$T/wt20" -c user.email=u@e -c user.name=Test commit -q -m "seed update 20"
git clone -q --bare "$T/wt20" "$T/orig20.git"
git clone -q "$T/orig20.git" "$H/.agents"
printf "CLIENTS='claude'\nCHARTER='core'\nSKILLS='method'\nHOOKS='synapse'\nMEMORY='agent'\nSYNAPSE_SRC=''\nSYNAPSE_CHANNEL='auto'\n" >"$T/up20.conf"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" \
  sh "$H/.agents/brain" apply --profile "$T/up20.conf" >/dev/null 2>&1
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$H/.agents" BRAIN_PROFILE="$T/up20.conf" \
  SYNAPSE_RELEASE_BASE_URL="file://$T/fake-release" SYNAPSE_PLATFORM="Linux:x86_64" \
  sh "$H/.agents/brain" update >"$T/out20d" 2>&1 || { cat "$T/out20d"; exit 1; }
check "brain update : canal auto installe sy release quand SYNAPSE_SRC est vide" '[ -x "$H/.local/bin/sy" ] && "$H/.local/bin/sy" | grep -q "sy v2.0.0-test" && grep -q "SHA-256 vérifié" "$H/.local/state/agent-brain/update-note"'

echo "── bascule MCP vers sy mcp natif et repli mcp-obsidian (T-011)"
mkdir -p "$T/mock-mcp-bin" "$T/mock-old-sy"
cat >"$T/mock-mcp-bin/sy" <<'EOF'
#!/bin/sh
if [ "${1:-}" = "mcp" ] && [ "${2:-}" = "--help" ]; then exit 0; fi
exit 0
EOF
cat >"$T/mock-mcp-bin/claude" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"${MOCK_CLAUDE_LOG:-/dev/null}"
if [ "${1:-}" = "mcp" ] && [ "${2:-}" = "add" ]; then
  _name=$5 _cmd=$7 _arg=$8 _cur='{}'
  [ -f "$HOME/.claude.json" ] && _cur=$(cat "$HOME/.claude.json")
  printf '%s' "$_cur" | jq --arg n "$_name" --arg c "$_cmd" --arg a "$_arg" \
    '.mcpServers = ((.mcpServers // {}) + {($n): {command: $c, args: [$a]}})' >"$HOME/.claude.json.tmp" &&
    mv -f "$HOME/.claude.json.tmp" "$HOME/.claude.json"
fi
exit 0
EOF
cat >"$T/mock-old-sy/sy" <<'EOF'
#!/bin/sh
if [ "${1:-}" = "mcp" ]; then exit 1; fi
exit 0
EOF
chmod +x "$T/mock-mcp-bin/sy" "$T/mock-mcp-bin/claude" "$T/mock-old-sy/sy"

cat >"$T/mcp21.conf" <<'EOF'
CLIENTS='claude codex gemini cursor'
CHARTER='core'
SKILLS='method'
HOOKS=''
MEMORY='agent+personal'
MCP='yes'
EOF

newhome 21
env -i HOME="$H" PATH="$T/mock-mcp-bin:$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SY_BIN="$T/mock-mcp-bin/sy" MOCK_CLAUDE_LOG="$T/claude-mcp.log" \
  sh "$ROOT/brain" apply --profile "$T/mcp21.conf" >"$T/out21a" 2>&1 || { cat "$T/out21a"; exit 1; }
check "sy mcp natif : pas d'avertissement npx" '! grep -q "npx introuvable" "$T/out21a"'
check "sy mcp natif : claude mcp add synapse appelé" 'grep -q "mcp add -s user synapse -- $T/mock-mcp-bin/sy mcp" "$T/claude-mcp.log"'
check "sy mcp natif : Codex [mcp_servers.synapse] sans obsidian" 'grep -q "^\[mcp_servers\.synapse\]" "$H/.codex/config.toml" && grep -q "args = \[\"mcp\"\]" "$H/.codex/config.toml" && ! grep -q "^\[mcp_servers\.obsidian\]" "$H/.codex/config.toml"'
check "sy mcp natif : Gemini et Cursor configurés en synapse" 'jq -e ".mcpServers.synapse.command == \"$T/mock-mcp-bin/sy\" and .mcpServers.synapse.args == [\"mcp\"]" "$H/.gemini/settings.json" >/dev/null && jq -e ".mcpServers.synapse.args == [\"mcp\"]" "$H/.cursor/mcp.json" >/dev/null'
check "sy mcp natif : charte cite propose_note et search_memory" 'grep -q "propose_note" "$ROOT/build/AGENTS.md" && grep -q "search_memory" "$ROOT/build/AGENTS.md"'

env -i HOME="$H" PATH="$T/mock-mcp-bin:$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SY_BIN="$T/mock-mcp-bin/sy" MOCK_CLAUDE_LOG="$T/claude-mcp.log" \
  sh "$ROOT/brain" apply --profile "$T/mcp21.conf" >"$T/out21b" 2>&1 || { cat "$T/out21b"; exit 1; }
check "sy mcp natif : second passage idempotent" '! grep -q "^✓" "$T/out21b" && [ "$(grep -c "^\[mcp_servers\.synapse\]" "$H/.codex/config.toml")" = 1 ]'

newhome 21f
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" \
  SY_BIN="$T/mock-old-sy/sy" \
  sh "$ROOT/brain" apply --profile "$T/mcp21.conf" >"$T/out21f" 2>&1 || { cat "$T/out21f"; exit 1; }
check "sy mcp repli : sans sy mcp, mcp-obsidian reste actif" 'grep -q "^\[mcp_servers\.obsidian\]" "$H/.codex/config.toml" && grep -q "npx introuvable" "$T/out21f"'

echo "── préréglages de profil (T-019)"
newhome 22
for _pf in "$ROOT"/profiles/*.conf; do
  _pn=$(basename "$_pf" .conf)
  _prc=0
  brain apply --profile "$_pf" --dry-run >"$T/out22-$_pn" 2>&1 || _prc=$?
  check "préréglage $_pn : apply --dry-run sans erreur" '[ "$_prc" = 0 ] && ! grep -q "✗" "$T/out22-$_pn"'
done
brain profile list >"$T/out22list" 2>&1 || true
check "profile list montre les trois préréglages" 'grep -q "dev-complet" "$T/out22list" && grep -q "minimal" "$T/out22list" && grep -q " complet " "$T/out22list"'
# Premier lancement : Entrée partout = préréglage « Dev complet » puis valeurs pré-remplies.
printf '\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n' >"$T/ans22"
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_TTY="$T/ans22" sh "$ROOT/brain" setup --dry-run >"$T/out22setup" 2>&1 </dev/null || true
check "setup : préréglage Dev complet pré-remplit mémoire et Synapse" 'grep -q "Mémoire *: .*AgentVault" "$T/out22setup" && grep -qi "synapse" "$T/out22setup"'
brain profile use minimal >"$T/out22use" 2>&1 || cat "$T/out22use"
check "profile use écrit le préréglage dans le profil" 'grep -q "^PRESET=.minimal." "$H/.config/agent-brain/profile.conf" && grep -q "^MEMORY=.none." "$H/.config/agent-brain/profile.conf"'
brain profile use dev-complet --dry-run >"$T/out22dry" 2>&1 || cat "$T/out22dry"
check "profile use --dry-run ne touche pas au profil" 'grep -q "^PRESET=.minimal." "$H/.config/agent-brain/profile.conf"'
brain profile use complet >"$T/out22use2" 2>&1 || cat "$T/out22use2"
check "profile use sauvegarde l'ancien profil" 'ls "$H/.config/agent-brain/" | grep -q "profile.conf.bak-"'
brain profile show >"$T/out22show" 2>&1 || true
check "profile show indique le préréglage actif" 'grep -q "préréglage : complet" "$T/out22show"'
check "profile use refuse un nom inconnu" '! brain profile use inexistant >/dev/null 2>&1'

echo "── compteurs locaux des hooks (T-020)"
newhome 23
_st="$H/.local/state/agent-brain"
mkdir -p "$_st"
brain stats >"$T/out23empty" 2>&1 || true
check "stats sans journal : message clair" 'grep -q "aucun compteur" "$T/out23empty"'
_today=$(date -u +%Y-%m-%d)
{
  printf '%s hook=git-guard result=block\n' "$_today" "$_today"
  printf '%s hook=size-guard result=warn\n' "$_today" "$_today" "$_today"
  printf '2000-01-01 hook=secret-guard result=block\n'
} >"$_st/hooks-metrics.log"
brain stats >"$T/out23" 2>&1 || true
check "stats : blocages par hook" 'grep -Eq "git-guard +2 +0" "$T/out23"'
check "stats : avertissements par hook" 'grep -Eq "size-guard +0 +3" "$T/out23"'
check "stats : ignore les entrées hors période" '! grep -q "secret-guard" "$T/out23"'
brain stats --days 100000 >"$T/out23all" 2>&1 || true
check "stats --days élargit la période" 'grep -q "secret-guard" "$T/out23all"'
check "stats --days refuse une valeur invalide" '! brain stats --days abc >/dev/null 2>&1'

echo "── install.sh : clone complet et --repo (T-013)"
newhome 24
_src="$T/src24"
git clone -q "$ROOT" "$_src"
_dest="$T/dest24"
_irc=0
env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$_dest" AGENT_BRAIN_REPO="$T/inexistant" \
  sh -s -- --repo "$_src" --yes --dry-run <"$ROOT/install.sh" >"$T/out24" 2>&1 || _irc=$?
check "install.sh --repo clone le dépôt donné puis lance setup" '[ "$_irc" = 0 ] && [ -x "$_dest/brain" ]'
check "install.sh clone tout l'historique (pas de --depth 1)" '[ "$(git -C "$_dest" rev-parse --is-shallow-repository)" = false ]'
check "install.sh transmet les autres options à brain" 'grep -q "dry-run" "$T/out24"'
check "install.sh --repo sans URL refuse clairement" '! sh -s -- --repo <"$ROOT/install.sh" >/dev/null 2>&1'

echo "── copies gérées sans liens symboliques (T-016, Windows / Git Bash)"
newhome 25
brainc() { env -i HOME="$H" PATH="$BIN" TMPDIR="$T" NO_COLOR=1 AGENTS_HOME="$ROOT" BRAIN_LINK_MODE=copy sh "$ROOT/brain" "$@"; }
_cm="$H/.claude/CLAUDE.md"
brainc apply --profile "$ROOT/profiles/minimal.conf" >"$T/out25" 2>&1 || cat "$T/out25"
check "copie : CLAUDE.md est une copie, pas un lien" '[ -f "$_cm" ] && [ ! -L "$_cm" ] && cmp -s "$_cm" "$ROOT/build/AGENTS.md"'
check "copie : inscrite au manifeste" 'grep -q "$_cm" "$H/.local/state/agent-brain/managed-copies"'
check "copie : status la reconnaît" 'brainc status 2>&1 | grep -q "CLAUDE.md.*copie gérée"'
brainc apply --profile "$ROOT/profiles/minimal.conf" >"$T/out25b" 2>&1 || true
check "copie : réapplication idempotente" 'grep -q "déjà copié" "$T/out25b"'
printf '\n# ajout perso\n' >>"$_cm"
brainc apply --profile "$ROOT/profiles/minimal.conf" >"$T/out25c" 2>&1 || true
check "copie modifiée par l'utilisateur : jamais écrasée" 'grep -q "ajout perso" "$_cm" && grep -q "copie gérée modifiée" "$T/out25c"'
brainc uninstall >"$T/out25d" 2>&1 || true
check "copie modifiée : conservée par uninstall" '[ -f "$_cm" ]'
check "copie intacte des skills : retirée par uninstall" '[ ! -e "$H/.claude/skills" ]'
check "fins de ligne LF imposées sur les scripts" 'grep -q "^\*\.sh text eol=lf" "$ROOT/.gitattributes" && grep -q "^brain text eol=lf" "$ROOT/.gitattributes"'

echo
if [ "$fails" = 0 ]; then echo "tous les tests passent"; else echo "$fails échec(s)" >&2; exit 1; fi
