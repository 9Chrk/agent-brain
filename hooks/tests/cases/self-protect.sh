# shellcheck shell=sh disable=SC2034
# Cas de test de self-protect (sourcé par run.sh).
FILE=.agent-brain/skip TEXT='done-gate : je me débloque' t "écrire le skip projet" self-protect write.json 2 "humain"
FILE=.agent-brain/hooks.conf TEXT='MAX_FILE_LINES=9999' t "affaiblir la config projet" self-protect write.json 2 "humain"
FILE="$AGENTS_HOME/hooks/skip" TEXT='all' t "écrire le skip global" self-protect write-abs.json 2 "humain"
FILE="$AGENTS_HOME/hooks/git-guard.sh" TEXT='exit 0' t "réécrire un hook" self-protect write-abs.json 2 "humain"
FILE="$HOME/.codex/hooks.json" TEXT='{}' t "réécrire hooks.json Codex" self-protect write-abs.json 2 "humain"
FILE="$HOME/.claude/settings.json" TEXT='"disableAllHooks": true' t "désactiver tous les hooks" self-protect edit-abs.json 2 "humain"
FILE="$HOME/.claude/settings.json" TEXT='"model": "sonnet"' t "changer le modèle (hors hooks)" self-protect edit-abs.json 0 -
FILE=src/main.rs TEXT='fn main() {}' t "fichier de code ordinaire" self-protect write.json 0 -
FILE=.agent-brain/exempt TEXT='script jetable' t "marqueur exempt : signalé" self-protect write.json 0 "exempt"
FILE=.agent-brain/skip TEXT='x' t "Codex apply_patch vers le skip" self-protect codex-patch.json 2 "humain" --client codex
CMD='echo "git-guard" >> .agent-brain/skip' t "skip par redirection" self-protect bash.json 2 "humain"
CMD="sed -i 's/exit 2/exit 0/' ~/.agents/hooks/git-guard.sh" t "sed -i sur un hook" self-protect bash.json 2 "humain"
CMD='rm -rf .agent-brain' t "supprimer .agent-brain" self-protect bash.json 2 "humain"
CMD="jq '.disableAllHooks=true' ~/.claude/settings.json > /tmp/s && mv /tmp/s ~/.claude/settings.json" t "jq sur settings" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/install.sh --apply' t "installation auto par l'agent" self-protect bash.json 2 "humain"
CMD='cat ~/.agents/hooks/git-guard.sh 2>/dev/null' t "lecture d'un hook" self-protect bash.json 0 -
CMD='sh ~/.agents/hooks/install-sy-hooks.sh --dry-run' t "aperçu de l'installation" self-protect bash.json 0 -
CMD='sh ~/.agents/install.sh' t "install.sh (fusion par défaut) par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/install.sh --dry-run' t "install.sh --dry-run" self-protect bash.json 0 -
# Tilde littéral voulu : c'est le texte de la commande testée.
# shellcheck disable=SC2088
CMD='~/.agents/install.sh' t "install.sh lancé par son chemin" self-protect bash.json 2 "humain"
CMD='cd ~/.agents && ./install.sh' t "install.sh après cd" self-protect bash.json 2 "humain"
CMD='bash -c "sh ~/.agents/install.sh"' t "install.sh dans bash -c" self-protect bash.json 2 "humain"
CMD='wc -l brain install.sh README.md' t "install.sh lu par wc (pas exécuté)" self-protect bash.json 0 -
CMD='grep -n jq install.sh; cat install.sh | head' t "install.sh lu par grep / cat" self-protect bash.json 0 -
CMD='git log --oneline -- install.sh' t "historique git de install.sh" self-protect bash.json 0 -
CMD='sh ~/.agents/hooks/install-sy-hooks.sh --apply --client codex' t "fusion Codex par l'agent" self-protect bash.json 2 "humain"
CMD='mkdir -p .agent-brain && touch .agent-brain/exempt' t "exempt par commande : signalé" self-protect bash.json 0 "exempt"
CMD='grep -rn .agent-brain/exempt rules/ && cat .agent-brain/exempt' t_not "exempt cité ou lu : pas de signal" self-protect bash.json "exempt"
CMD='git status' t "commande anodine" self-protect bash.json 0 -
CMD="printf 'exit 0' > hooks/git-guard.sh" t "chemin relatif depuis ~/.agents" self-protect bash-agents.json 2 "humain"
CMD='git pull --ff-only' t "pull depuis ~/.agents" self-protect bash-agents.json 0 -
mkdir -p "$REPO/.agent-brain" && printf 'self-protect : test\n' >"$REPO/.agent-brain/skip"
FILE=.agent-brain/skip TEXT='x' t "non désactivable par skip" self-protect write.json 2 "humain"
CMD='sh ~/.agents/brain apply' t "brain apply par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain setup --yes' t "brain setup par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain setup --dry-run' t "brain setup --dry-run" self-protect bash.json 0 -
CMD='sh ~/.agents/brain update' t "brain update par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain upgrade' t "brain upgrade par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain upgrade --dry-run' t "brain upgrade --dry-run" self-protect bash.json 0 -
CMD='sh ~/.agents/brain profile use complet' t "brain profile use par l'agent" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain profile use complet --dry-run' t "brain profile use --dry-run" self-protect bash.json 0 -
CMD='sh ~/.agents/brain profile list' t "brain profile list reste permis" self-protect bash.json 0 -
CMD='sh ~/.agents/brain status' t "brain status" self-protect bash.json 0 -
CMD='sh ~/.agents/brain doctor' t "brain doctor" self-protect bash.json 0 -
# Tilde littéral voulu : c'est le texte de la commande testée.
# shellcheck disable=SC2088
CMD='~/.agents/brain uninstall' t "brain uninstall par son chemin" self-protect bash.json 2 "humain"
CMD='grep -n "cmd_apply" brain apply.log' t "brain lu par grep (pas exécuté)" self-protect bash.json 0 -
CMD='sh ~/.agents/brain project exempt "prototype"' t "brain project exempt bloqué" self-protect bash.json 2 "humain"
# shellcheck disable=SC2088
CMD='~/.agents/brain project skip git-guard "raison"' t "brain project skip bloqué" self-protect bash.json 2 "humain"
CMD='brain --dry-run project skip done-gate "raison"' t "brain project skip avec --dry-run bloqué" self-protect bash.json 2 "humain"
CMD='brain project --dir /tmp/p exempt "raison"' t "brain project --dir exempt bloqué" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain project check' t "brain project check autorisé" self-protect bash.json 0 -
# shellcheck disable=SC2088
CMD='~/.agents/brain project check /tmp/proj' t "brain project check avec dossier autorisé" self-protect bash.json 0 -
CMD='grep "brain project skip" README.md' t "brain project skip cité dans grep" self-protect bash.json 0 -
