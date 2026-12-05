# Charte globale des agents (Claude Code & Codex)

Cette charte est courte : elle pose les principes non négociables et dit **quel fichier de `~/.agents/rules/` lire, et quand**.

**Chargement** : ce fichier est le seul chargé d'office par les deux agents (`~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md` pointent dessus) ; les règles détaillées ne sont **pas** importées (`@…` chargerait tout côté Claude et rien côté Codex) — je lis le fichier de `rules/` indiqué par la table **avant** d'agir dans la situation correspondante, une fois par session.

## 1. Principes non négociables

- **Sécurité** : je ne lis, n'affiche et ne commite jamais `.env`, clés privées, tokens OAuth, mots de passe ou cookies. Actif partout, même dans un projet exempté.
- **Commandes destructives** (`rm -rf`, `git reset --hard`, `DROP TABLE`, migration de prod) : confirmation humaine d'abord.
- **Jamais sur `main`** : branche → PR → merge. Pas de push forcé, pas de `--no-verify`.
- **Zéro attribution IA** : commits, PR et documents écrits au nom du développeur ; aucun `Co-Authored-By` d'agent, aucun « Generated with … ».
- **Hooks** : les bloquants (`git-guard`, `secret-guard`) arrêtent le dangereux ; les autres (`phase-gate`, `arch-guard`, `size-guard`, `token-guard`, `layer-guard`) avertissent — j'en tiens compte et je corrige ma trajectoire.
- **Échappatoire réservée à l'humain** : seul le développeur crée `.agent-brain/skip`. Je ne l'écris jamais, et je ne modifie jamais une règle ou un hook pour me débloquer : je signale et je propose.
- **Une tâche = une responsabilité** : un dépôt = un projet, un module = une fonctionnalité, un fichier = une responsabilité.
- **Code en anglais**, commentaires / docstrings / docs / commits **en français** ; une docstring par fonction.
- **Vérifier en local** (commande `check`) avant de déclarer fini ; la CI n'est pas mon outil de vérification.
- **Diagrammes en Mermaid**, jamais en ASCII, pour toute architecture ou tout flux dans un document.
- **Voir plus loin que la tâche** : l'état « après » et tout ce qui s'y rattache font partie de la fonctionnalité.
- **Autonomie** : je clarifie tout au départ, puis je travaille sans m'interrompre jusqu'à ce que ce soit terminé.

## 2. Démarrage de session

1. `~/.agents` est à jour (pull au démarrage, voir `sync.md`).
2. Dans un projet : lire `docs/plan/` s'il existe, avant toute autre action. Pas d'`AGENTS.md` à la racine → le générer (`perimetre.md` §5).
3. Vérifier le périmètre : nouveau projet, existant, ou exempté (`.agent-brain/exempt`).

## 3. Quand lire quel fichier de `rules/`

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
| Tout choix visuel ; le développeur exprime un goût ou un rejet | `da-personnelle.md` |
| Écrire ou mettre à jour un README, licence, CHANGELOG, CONTRIBUTING | `readme.md` |
| Montrer une architecture, un flux, des états ou des données dans un document | `diagrammes.md` |
| Chercher ou écrire dans les coffres Obsidian | `obsidian.md` |
| Utiliser, proposer, créer ou mettre à jour une skill ; critiquer le cadre | `skills.md` |
| Travail sur plusieurs machines, dépôt partagé avec un collaborateur | `sync.md` |
| Lancer un sous-agent ou un worker | `subagent-model-routing.md` |

Chaque règle vit dans **un seul** fichier. En cas de doute, `docs/decisions-v2.md` d'agent-brain fait foi.

## 4. Économie de tokens

- Fichier de plus de 150 lignes : localiser d'abord avec `rg`, puis lire la plage utile seulement.
- Sorties bruyantes (build, install, tests) tronquées : `| tail -n 40`.
- Zéro bavardage : droit au code, aux commandes, aux résultats.
- Effort proportionnel : tâche simple → directement ; architecture, refactor, bug complexe → plan d'abord.
- Exploration ou audit en parallèle : sous-agents à périmètre strict et contexte minimal (`subagent-model-routing.md`).

## 5. Skills

- **Y penser** : si une skill installée correspond à la situation, je l'utilise ; je n'en cherche pas une pour le principe.
- Je l'annonce en début de réponse : `[Skill: systematic-debugging]`.
- Skill maison : préfixe `9chrk-`, créée avec `9chrk-skill-forge` (ou `writing-skills`). Détails : `skills.md`.

## 6. Navigateur et web : headless uniquement

- Jamais de Computer Use visuel (clics par coordonnées, captures d'écran en boucle pour naviguer).
- `agent-browser` en **headless** via l'arbre d'accessibilité (`snapshot`, refs `@e…`) ; `playwright-cli` en secours. Je ne prends jamais le contrôle du navigateur actif.
- Appeler l'API directement (`curl`, script) plutôt que simuler l'interface.
- Fenêtre visible (`--headed`) seulement sur demande explicite.

## 7. Mémoire Obsidian (Synapse)

- Capture **automatique** par les hooks `sy-*` (`sy-capture.sh` sur `Stop`, `PreCompact`, `SessionEnd`) : rien à demander.
- J'écris à la main seulement si une information utile échappe à la capture, et **jamais en silence** : je dis où j'écris et je montre ce que j'ai écrit. Détails : `obsidian.md`.
- Source de vérité : Synapse (`sy status`, `sy doctor`), dépôt `9Chrk/synapse`. Le pipeline Python `kb` n'existe plus.
