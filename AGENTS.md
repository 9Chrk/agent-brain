# agent-brain : instructions pour travailler dans ce dépôt

> Si tu lis ce fichier comme **charte globale** (via `~/.claude/CLAUDE.md` ou `~/.codex/AGENTS.md`), la machine n'a pas encore relancé la configuration depuis le passage au CLI `brain` : propose à l'utilisateur de lancer `~/.agents/brain apply` (ou `~/.agents/brain setup` s'il n'a pas de profil), puis de redémarrer la session.

## Ce qu'est ce dépôt
- Aucune application : la configuration partagée des agents de code (Claude Code, Codex), installée module par module par le CLI `brain` (POSIX sh).
- La charte globale n'est **pas** ce fichier : elle est composée par `brain apply` à partir de `charter/*.md` dans `build/AGENTS.md` (ignoré par git), puis reliée à `~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md`.
- Le profil de chaque machine vit hors du dépôt (`~/.config/agent-brain/profile.conf`) : rien de personnel n'est commité.

## Commandes
- Test de bout en bout (HOME jetable, ne touche pas à la machine) : `sh tests/smoke.sh`
- Syntaxe : `for f in brain install.sh hooks/*.sh tests/*.sh; do sh -n "$f"; done`
- Aperçu sans écrire : `./brain apply --dry-run`

## Conventions
- Scripts en POSIX sh, sans Python ni bash ; `jq` reste facultatif (sans lui, `brain` affiche le bloc de hooks à fusionner).
- Rien d'écrasé : un fichier qui n'est pas un lien posé par `brain` est laissé en place, sauf `--force` (sauvegarde `.bak-<date>`).
- Ajouter une règle de charte : un fragment `charter/NN-<module>.md` dont les titres commencent par `## ` (numérotés à la composition), puis l'ajouter à la boucle de `build_charter`, à la question 2 de `cmd_setup` et à `cmd_list`.
- Ajouter une skill : l'inscrire dans un pack de `modules/skill-packs.txt` (le test vérifie que chaque skill est dans exactement un pack).
- Variables de charte disponibles : `{{AGENTS_HOME}}`, `{{AGENT_VAULT}}`, `{{AGENT_VAULT_PATH}}`, `{{PERSONAL_VAULT}}`, `{{PERSONAL_VAULT_PATH}}`, `{{CLIENTS_LABEL}}`.
- Modifier une règle change le comportement de tous les agents sur toutes les machines au prochain `brain apply` : commit séparé, message explicite.
