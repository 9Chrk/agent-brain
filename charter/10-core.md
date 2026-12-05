<!-- brain:core Base : tokens, sessions, sous-agents, skills, sécurité, AGENTS.md de projet -->

## Économie de tokens & Lecture chirurgicale
- **Ne lis jamais un fichier entier** s'il dépasse 150 lignes : utilise d'abord `rg` / `grep` pour localiser les symboles, puis lis uniquement la plage de lignes utile.
- **Filtre les sorties bruyantes** : tronque les logs longs (`| tail -n 40`) lors des builds, installations ou tests.
- **Zéro bavardage** : va droit au code, aux commandes et aux résultats.

## Mémoire sur disque & Gestion de session
- **Au démarrage d'une session** : vérifie si `task_plan.md`, `findings.md` ou `progress.md` existent dans le répertoire courant. Si oui, lis-les avant toute autre action.
- **Alerte contexte** : après une étape majeure ou une longue phase de debug, propose de mettre à jour `progress.md` / `findings.md` pour repartir sur une session fraîche (`/new` ou `/clear`).

## Routage & Sous-agents
- **Délégation parallèle** : pour explorer plusieurs parties d'un repo ou auditer en parallèle, utilise des sous-agents avec un périmètre strict et un contexte minimal.
- **Effort proportionnel** : traite les tâches simples directement ; active une planification stricte pour l'architecture, les refactors et les bugs complexes.

## Copilote de Skills (Auto-guidage)
- Vérifie toujours si une skill installée correspond à la tâche avant de coder (par exemple `using-superpowers`, `systematic-debugging`, `planning-with-files`, `grill-me`, quand elles sont installées).
- Annonce brièvement la skill utilisée en début de réponse (ex. `[Skill: systematic-debugging]`).
- Si un workflow devient répétitif, propose de le transformer en skill (`writing-skills` ou `skill-creator`).

## Sécurité & Hygiène
- Ne lis, n'affiche et ne commite jamais les fichiers `.env`, clés privées ou tokens OAuth.
- Demande confirmation avant toute commande destructive (`rm -rf`, `git reset --hard`, `DROP TABLE`, migration de prod).

## Auto-génération du `AGENTS.md` de projet
- Si tu travailles dans un répertoire de projet (`.git`, `package.json`, `pyproject.toml`, `Cargo.toml`, `go.mod`, etc.) et qu'il n'existe **pas encore** de fichier `AGENTS.md` à la racine :
  1. Lis `{{AGENTS_HOME}}/templates/AGENTS.md.template`.
  2. Inspecte rapidement la racine du projet et les fichiers de configuration pour identifier la stack et les vraies commandes de test/build.
  3. Génère `./AGENTS.md` à la racine en remplaçant les variables `{{...}}` par les valeurs réelles du projet.
  4. Crée le lien symbolique `./CLAUDE.md -> AGENTS.md` (`ln -sf AGENTS.md CLAUDE.md`).
  5. Mentionne en une ligne que `./AGENTS.md` et `./CLAUDE.md` ont été créés avant de poursuivre.
