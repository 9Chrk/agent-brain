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
- Ajouter une règle de charte : déposer `charter/NN-<id>.md` avec des titres `## ` (numérotés à la composition). Rien à changer dans `brain` : sans marqueur, le fragment est proposé à l'étape 2 sous son premier titre ; une première ligne `<!-- brain:option|core|auto Libellé -->` change son libellé ou le rend obligatoire / automatique.
- Ajouter une skill : la déposer dans `skills/` ; elle est proposée dans le pack automatique `other` tant qu'elle n'est rangée dans aucun pack de `modules/skill-packs.txt` (une skill = un pack au plus, vérifié par le test).
- Le questionnaire est une suite d'écrans (`setup_screen`) : pour en ajouter un, un nouveau cas qui pose `SHOWN=0` quand il ne s'applique pas ; ← / → y naviguent sans autre code.
- Variables de charte disponibles : `{{AGENTS_HOME}}`, `{{AGENT_VAULT}}`, `{{AGENT_VAULT_PATH}}`, `{{PERSONAL_VAULT}}`, `{{PERSONAL_VAULT_PATH}}`, `{{CLIENTS_LABEL}}`.
- Modifier une règle change le comportement de tous les agents sur toutes les machines au prochain `brain apply` : commit séparé, message explicite.
