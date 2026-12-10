# agent-brain : instructions pour travailler dans ce dépôt

> Si tu lis ce fichier comme **charte globale** (via `~/.claude/CLAUDE.md` ou `~/.codex/AGENTS.md`), la machine n'a pas encore relancé la configuration depuis le passage au CLI `brain` : propose à l'utilisateur de lancer `~/.agents/brain apply` (ou `~/.agents/brain setup` s'il n'a pas de profil), puis de redémarrer la session.

## Ce qu'est ce dépôt
- Aucune application : la configuration partagée des agents de code (Claude Code, Codex) — charte, règles (`rules/`), gabarits de projet (`templates/`), hooks, skills —, installée module par module par le CLI `brain` (POSIX sh).
- La charte globale n'est **pas** ce fichier : elle est composée par `brain apply` à partir de `charter/*.md` dans `build/AGENTS.md` (ignoré par git), puis reliée à `~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md`.
- Le profil de chaque machine vit hors du dépôt (`~/.config/agent-brain/profile.conf`) : rien de personnel n'est commité.

## Commandes
- CI locale complète avant merge (hôte + conteneur Linux, statuts `local-ci/*` sur le commit) : `sh scripts/ci-local.sh --report` (Docker via Colima, voir `docs/ci-locale.md`)
- Test de bout en bout de `brain` (HOME jetable, ne touche pas à la machine) : `sh tests/smoke.sh`
- Tests des hooks : `sh hooks/tests/run.sh` (shellcheck obligatoire : `brew install shellcheck` ; sinon échec, sauf `ALLOW_NO_SHELLCHECK=1` en connaissance de cause) ; audit des skills : `sh scripts/skills-audit.sh`
- Syntaxe : `for f in brain lib/brain/*.sh install.sh hooks/*.sh tests/*.sh; do sh -n "$f"; done` ; JSON : `for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done`
- Aperçu sans écrire : `./brain apply --dry-run`

## Conventions
- Scripts en POSIX sh, sans Python ni bash ; `jq` reste facultatif (sans lui, `brain` ne fusionne pas les hooks et le signale).
- Rien d'écrasé : un fichier qui n'est pas un lien posé par `brain` est laissé en place, sauf `--force` (sauvegarde `.bak-<date>`).
- Ajouter une règle de charte : déposer `charter/NN-<id>.md` avec des titres `## ` (numérotés à la composition). Rien à changer dans `brain` : sans marqueur, le fragment est proposé à l'étape 2 sous son premier titre ; une première ligne `<!-- brain:option|core|auto Libellé -->` change son libellé ou le rend obligatoire / automatique.
- Ajouter une skill : la déposer dans `skills/` ; elle est proposée dans le pack automatique `other` tant qu'elle n'est rangée dans aucun pack de `modules/skill-packs.txt` (une skill = un pack au plus, vérifié par le test).
- Le questionnaire est une suite d'écrans (`setup_screen`) : pour en ajouter un, un nouveau cas qui pose `SHOWN=0` quand il ne s'applique pas ; ← / → y naviguent sans autre code.
- Hooks : les gabarits `hooks/claude-settings.sy.json` et `hooks/codex-hooks.sy.json` font foi ; `brain` en garde les groupes choisis (`format` = post-tool-format, `synapse` = sy-* sauf sy-session-start, `guards` = tous les autres). Un hook ajouté au gabarit est donc proposé sans toucher à `brain`.
- Variables de charte disponibles : `{{AGENTS_HOME}}`, `{{DA_PERSONNELLE}}`, `{{GITHUB_USER}}`, `{{AGENT_VAULT}}`, `{{AGENT_VAULT_PATH}}`, `{{PERSONAL_VAULT}}`, `{{PERSONAL_VAULT_PATH}}`, `{{CLIENTS_LABEL}}`.
- Identité du dépôt (pour un fork) : `brain.conf` (`GITHUB_USER`, `AUTHOR_NAME`, `HOUSE_SKILL_PREFIXES`, `NEW_SKILL_PREFIX`, `EXEMPT_PATHS`).
- Modifier une règle change le comportement de tous les agents sur toutes les machines au prochain `brain apply` : commit séparé, message explicite.
