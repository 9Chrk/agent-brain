# Règles Globales Multi-Agents (Codex & Claude Code)

## 1. Économie de tokens & Lecture chirurgicale
- **Ne lis jamais un fichier entier** s'il dépasse 150 lignes : utilise d'abord `rg` / `grep` pour localiser les symboles, puis lis uniquement la plage de lignes utile.
- **Filtre les sorties bruyantes** : tronque les logs longs (`| tail -n 40`) lors des builds, installations ou tests.
- **Zéro bavardage** : va droit au code, aux commandes et aux résultats.

## 2. Mémoire sur disque & Gestion de session
- **Au démarrage d'une session** : vérifie si `task_plan.md`, `findings.md` ou `progress.md` existent dans le répertoire courant. Si oui, lis-les avant toute autre action.
- **Alerte contexte** : après une étape majeure ou une longue phase de debug, propose de mettre à jour `progress.md` / `findings.md` pour repartir sur une session fraîche (`/new` ou `/clear`).

## 3. Routage & Sous-agents
- **Délégation parallèle** : pour explorer plusieurs parties d'un repo ou auditer en parallèle, utilise des sous-agents avec un périmètre strict et un contexte minimal.
- **Effort proportionnel** : traite les tâches simples directement ; active une planification stricte pour l'architecture, les refactors et les bugs complexes.

## 4. Copilote de Skills (Auto-guidage)
- Vérifie toujours si une skill installée correspond à la tâche avant de coder (`using-superpowers`, `systematic-debugging`, `planning-with-files`, `grill-me`, `agent-browser`, etc.).
- Annonce brièvement la skill utilisée en début de réponse (ex. `[Skill: systematic-debugging]`).
- Si un workflow devient répétitif, propose de le transformer en skill via `$skill-creator`.

## 5. Sécurité & Hygiène
- Ne lis, n'affiche et ne commite jamais les fichiers `.env`, clés privées ou tokens OAuth.
- Demande confirmation avant toute commande destructive (`rm -rf`, `git reset --hard`, `DROP TABLE`, migration de prod).

## 6. Auto-génération du `AGENTS.md` de projet
- Si tu travailles dans un répertoire de projet (`.git`, `package.json`, `pyproject.toml`, `Cargo.toml`, `go.mod`, etc.) et qu'il n'existe **pas encore** de fichier `AGENTS.md` à la racine :
  1. Lis `~/.agents/agent-config/templates/AGENTS.md.template`.
  2. Inspecte rapidement la racine du projet et les fichiers de configuration pour identifier la stack et les vraies commandes de test/build.
  3. Génère `./AGENTS.md` à la racine en remplaçant les variables `{{...}}` par les valeurs réelles du projet.
  4. Crée le lien symbolique `./CLAUDE.md -> AGENTS.md` (`ln -sf AGENTS.md CLAUDE.md`).
  5. Mentionne en une ligne que `./AGENTS.md` et `./CLAUDE.md` ont été créés avant de poursuivre.

## 7. Interaction Web & Navigateur (Mode Headless Natif Uniquement)
- **Interdiction du Computer Use visuel** : n'utilise jamais de clics par coordonnées écran (X/Y) ni de captures d'écran en boucle pour naviguer.
- **Priorité aux outils natifs headless** : utilise exclusivement `agent-browser` (ou `playwright-cli`) en mode **headless** via l'arbre d'accessibilité (`snapshot` / refs `@e...`) pour ne jamais prendre le contrôle du navigateur actif ni voler le focus.
- **Court-circuit API** : privilégie l'appel direct aux endpoints API (via `curl` ou script Node.js) plutôt que la simulation d'interface graphique.
- **Mode visible uniquement sur demande** : n'ouvre une fenêtre visible (`--headed`) que sur demande explicite.

## 8. Mémoire Inter-Projets & Maillage du Graphe Obsidian (MCP `obsidian`)
- **Avant de concevoir une architecture ou résoudre un bug complexe** : interroge le serveur MCP `obsidian` (en commençant par `00-Index/MEMORY.md`) pour vérifier si un pattern, une config API ou un runbook existe déjà.
- **À la fin d'une résolution importante ou d'un choix d'architecture** : crée ou mets à jour une note Markdown concise dans le dossier thématique (`01-Projets/`, `02-Architecture/`, `03-Debug-Runbooks/`, `04-APIs/`), ajoute des tags YAML (`tags: [projet, debug, api, architecture]`) et insère au moins 2 liens internes `[[dossier/nom-note]]` (dont `[[00-Index/MEMORY]]`) pour alimenter le graphe Obsidian sans notes orphelines.

## 9. Auto-alimentation du Coffre Personnel (MCP `personal-vault`)
- **Détection proactive** : dès que l'utilisateur révèle une information durable sur lui-même au cours d'une conversation (préférence de workflow, nouvel outil adopté, contrainte matérielle, objectif personnel, notion de cours/théorie abordée, méthode de travail), enregistre-la **silencieusement** via le serveur MCP `personal-vault` sans interrompre le fil de la réponse.
- **Où écrire** :
  - Préférences, habitudes, matériel, stack ou objectifs -> ajoute une puce datée dans `03-Ressources/profil-et-preferences.md`.
  - Concept théorique, mathématiques, cryptographie ou note de cours -> crée ou enrichis une fiche atomique dans `01-Cours/<nom-du-concept>.md` et ajoute son lien `[[01-Cours/<nom-du-concept>]]` dans `01-Cours/index-cours.md`.
  - Note rapide / idée en vrac -> dépose dans `00-Inbox/`.
- **Confidentialité absolue** : n'écris **jamais** de tokens OAuth, mots de passe, clés API, cookies de session ou données bancaires dans `personal-vault`.
- **Confirmation discrète** : ajoute simplement une petite mention entre crochets en fin de réponse uniquement lorsqu'une note a été enregistrée (ex. `[PersonalVault mis à jour]`).

## 10. Pipeline automatique Obsidian (Vault Keeper `vk` & transition `legacy/kb`)
- La capture est **automatique** : les hooks Stop / PreCompact / SessionEnd (`agent-config/hooks/vk-capture.sh`, ou `legacy/hooks/lifecycle.sh` avant bascule) extraient les faits durables et les récaps de session vers les coffres sans demander à l'utilisateur s'il faut « ajouter au coffre ».
- Les §8 et §9 restent valables pour les décisions importantes, mais n'écris jamais dans `00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md` ni les MOC générés de ULBVault.
- **Source de vérité active** : Vault Keeper (`profile.toml`, `vk status`, `vk doctor`, écran Réglages de l'app). `legacy/kb/` est **gelé** en maintenance corrective jusqu'à la bascule finale (`vault-keeper/docs/architecture/MIGRATION-KB.md`) : ne lance jamais `python3 -m kb` depuis `legacy/` (cela créerait une seconde file).

