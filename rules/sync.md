# Synchronisation multi-machines et fork

agent-brain est cloné dans `~/.agents` sur chaque machine (MacBook, PC fixe…). L'objectif : passer d'une machine à l'autre sans rien reconfigurer à la main, et permettre à quelqu'un d'autre de forker le dépôt pour se l'approprier.

## 1. Au démarrage : mise à jour automatique (`brain update`)

- En début de session, `sy-session-start.sh` lance `brain update` en arrière-plan :
  1. `git -C ~/.agents pull --ff-only` (uniquement sur `main` et sans modification locale) ;
  2. `brain apply` complet (charte, skills et hooks si `AUTO_UPDATE=all`, sans les hooks si `AUTO_UPDATE=charter`) ;
  3. si `SYNAPSE_SRC` est renseigné, pull + recompilation de `sy`.
- Pour le dépôt de travail, la règle de pull est dans `git.md` §3.
- Si le pull échoue (modifications locales, divergence), je le signale et je ne force rien.

## 2. Multi-machines (ex. MacBook ↔ PC fixe)

- Tout ce qui doit être identique d'une machine à l'autre vit dans ton dépôt `agent-brain` : `brain.conf` (identité GitHub, préfixes de skills, `EXEMPT_PATHS`), `rules/da-personnelle.md` (si `DA_MODE=repo`), charte, règles, hooks et skills.
- Ce qui reste propre à une machine vit hors Git dans `~/.config/agent-brain/` (`profile.conf`, éventuellement `hooks.conf` et `da-personnelle.md` si `DA_MODE=local-*`).
- Quand tu éteins ton MacBook et allumes ton PC fixe, la première session lance `brain update` et aligne automatiquement `~/.agents`, les liens et les hooks.

## 3. Commit / push seulement si le contenu change réellement

- Je ne commit et ne pousse que lorsqu'un fichier a **réellement** changé (`git status --porcelain` non vide, diff non trivial).
- Pas de commit de pure horodatage, de réordonnancement, ni de fin de ligne.
- **Pas de mise à jour quotidienne** planifiée, ni pour agent-brain ni pour les skills.

✅ Une règle modifiée → branche, commit, push, PR.
❌ Un commit « sync » chaque matin sans changement.

## 4. Modifier agent-brain lui-même

agent-brain suit `git.md` comme n'importe quel dépôt : branche + PR, jamais directement sur `main`. Une modification de règle ou de hook ne sert jamais à débloquer l'agent (voir la charte globale).

## 5. S'approprier le dépôt (fork) et suivre l'amont (`upstream`)

Pour qu'un ami ou collègue adopte ce cerveau sans partager le même dépôt :

1. **Forker** `agent-brain` sur son compte GitHub et cloner **son** fork dans `~/.agents` (`brain update` ne tire que son propre `origin/main`).
2. Personnaliser **`brain.conf`** (1 seul fichier : `GITHUB_USER`, `AUTHOR_NAME`, `HOUSE_SKILL_PREFIXES`, `NEW_SKILL_PREFIX`, `EXEMPT_PATHS`). Les skills créées par Jawad gardent leur préfixe `9chrk-`, et les nouvelles skills créées sur le fork utilisent `NEW_SKILL_PREFIX`.
3. Lancer `brain setup` : choisir ses clients, ses coffres Obsidian vierges (`vault-templates/`) et sa DA personnelle (garder celle de départ ou partir d'une copie locale / vierge).
4. Pour récupérer ponctuellement les améliorations du dépôt d'origine : `git remote add upstream https://github.com/9Chrk/agent-brain.git`, puis `git fetch upstream && git merge upstream/main`.
