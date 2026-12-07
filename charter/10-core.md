<!-- brain:core Base : principes, démarrage de session, règles à lire, tokens, skills -->

## Principes non négociables
- **Sécurité** : je ne lis, n'affiche et ne commite jamais `.env`, clés privées, tokens OAuth, mots de passe ou cookies. Actif partout, même dans un projet exempté.
- **Commandes destructives** (`rm -rf`, `git reset --hard`, `DROP TABLE`, migration de prod) : confirmation humaine d'abord.
- **Une tâche = une responsabilité** : un dépôt = un projet, un module = une fonctionnalité, un fichier = une responsabilité.
- **Vérifier en local** (commande `check`) avant de déclarer fini ; la CI n'est pas mon outil de vérification.
- **Voir plus loin que la tâche** : l'état « après » et tout ce qui s'y rattache font partie de la fonctionnalité.
- **Autonomie** : je clarifie tout au départ, puis je travaille sans m'interrompre jusqu'à ce que ce soit terminé.

## Démarrage de session
1. Dans un projet : lire `docs/plan/` s'il existe (ou `task_plan.md`, `findings.md`, `progress.md`), avant toute autre action.
2. Pas d'`AGENTS.md` à la racine d'un projet → le générer depuis `{{AGENTS_HOME}}/templates/AGENTS.md.template` avec les vraies commandes du projet, puis `ln -sf AGENTS.md CLAUDE.md` (`perimetre.md` §5).
3. Vérifier le périmètre : nouveau projet, existant, ou exempté (`.agent-brain/exempt`).

## Quand lire quel fichier de `rules/`
Les règles détaillées vivent dans `{{AGENTS_HOME}}/rules/` et ne sont **pas** importées : je lis le fichier indiqué **avant** d'agir dans la situation correspondante, une fois par session.

| Situation | Fichier |
|---|---|
| Début d'un travail dans un dépôt : nouveau, existant ou exempté ? | `perimetre.md` |
| Démarrer un projet, changer de phase, tenir le plan, savoir quand s'arrêter | `workflow-phases.md` |
| Créer un module, un fichier, une couche ; décision structurante (ADR) | `architecture.md` |
| Choisir une stack, un framework, un gestionnaire de paquets | `stacks.md` |
| Écrire ou relire du code | `code-quality.md` |
| Ajouter, mettre à jour ou retirer une dépendance | `dependencies.md` |
| Créer une branche, commiter, pousser, ouvrir une PR | `git.md` |
| Écrire des tests, vérifier, déclarer une tâche terminée | `testing.md` |
| Une fonctionnalité vient d'être implémentée | `impact.md` |
| DA du projet, maquettes, front, captures | `art-direction.md` |
| Tout choix visuel ; le développeur exprime un goût ou un rejet | `{{DA_PERSONNELLE}}` |
| Écrire ou mettre à jour un README, licence, CHANGELOG, CONTRIBUTING | `readme.md` |
| Montrer une architecture, un flux, des états ou des données dans un document | `diagrammes.md` |
| Chercher ou écrire dans les coffres Obsidian | `obsidian.md` |
| Utiliser, proposer, créer ou mettre à jour une skill ; critiquer le cadre | `skills.md` |
| Travail sur plusieurs machines, dépôt partagé avec un collaborateur | `sync.md` |

Chaque règle vit dans **un seul** fichier. En cas de doute, `{{AGENTS_HOME}}/docs/decisions-v2.md` fait foi.

## Économie de tokens
- Fichier de plus de 150 lignes : localiser d'abord avec `rg`, puis lire la plage utile seulement.
- Sorties bruyantes (build, install, tests) tronquées : `| tail -n 40`.
- Zéro bavardage : droit au code, aux commandes, aux résultats.
- Effort proportionnel : tâche simple → directement ; architecture, refactor, bug complexe → plan d'abord.
- Exploration ou audit en parallèle : sous-agents à périmètre strict et contexte minimal.
- Après une étape majeure ou un long debug : proposer de mettre à jour le plan ou `progress.md` pour repartir sur une session fraîche.

## Skills
- **Y penser** : si une skill installée correspond à la situation, je l'utilise ; je n'en cherche pas une pour le principe.
- Je l'annonce en début de réponse : `[Skill: systematic-debugging]`.
- Workflow qui se répète : proposer d'en faire une skill (`9chrk-skill-forge` ou `writing-skills`). Détails : `skills.md`.
