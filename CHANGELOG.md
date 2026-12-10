# Journal des modifications

Toutes les évolutions notables d’agent-brain sont consignées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Non publié]

### Ajouté

- **README** : section « Démo terminal » avec les sorties réelles de `brain status` et `brain doctor` ; ancres et liens internes vérifiés.
- **Windows / Git Bash** : sans droit de créer des liens symboliques, `brain` pose des copies gérées (manifeste `managed-copies` avec empreinte ; une copie modifiée n'est jamais écrasée ni retirée), `BRAIN_LINK_MODE=copy` pour forcer ce mode ; `.gitattributes` impose LF sur les scripts ; workflow manuel avec jobs macOS et Windows Git Bash.
- **Suite adversariale des hooks** `hooks/tests/cases/adversarial.sh` : contournements de `self-protect`, `git-guard` et `secret-guard`, chemins hostiles (espaces, apostrophes, `--flag`, Unicode), faux positifs (lockfiles, dossiers générés) et budget de latence < 150 ms par appel (moteurs jq et sed).
- **Guide « Démarrer en 5 minutes »** `docs/demarrage-rapide.md` : fork, préréglage, Synapse et `sy`, vérification, mises à jour, deuxième machine ; mis en avant en tête du README.
- `install.sh --repo <url>` (ou `--repo=<url>`) pour installer depuis un fork ; les autres options passent à `brain`.
- **`brain stats [--days N]`** : compteurs locaux des hooks (blocages, avertissements par hook) dans `hooks-metrics.log`, sans contenu ni chemin, bornés à 2000 lignes ; `AGENT_BRAIN_NO_METRICS=1` les coupe. Les journaux des hooks passent dans `hooks/lib/journal.sh`.
- **Préréglages de profil** : profils `minimal` (Découverte), `dev-complet` (recommandé) et `complet` (Tout inclus) ; écran « Par où commencer ? » au premier `brain setup` qui pré-remplit les écrans suivants ; commande `brain profile list|show|use <nom>` (refusée aux agents par `self-protect`, sauf `--dry-run`).
- **CI locale** `scripts/ci-local.sh` : rejoue la CI sur le poste et dans un conteneur Linux (Docker / Colima), sur un clone propre du commit, et publie les statuts `local-ci/*` sur GitHub (`--report`) ; gabarits `templates/ci-local/` pour les autres projets. Les workflows GitHub passent en déclenchement manuel.

### Corrigé

- `self-protect` : une barre doublée (`.agent-brain//skip`, `~/.agents//hooks`) ne contourne plus la protection.
- `size-guard` ignore les dossiers générés (`GENERATED_DIRS` : `dist`, `build`, `target`, `node_modules`…).
- Hooks plus rapides : la lecture JSON n'est plus lancée pour un champ absent de la charge utile (`ab_has_key`), soit environ deux fois moins d'appels à jq par garde.
- `install.sh` clone désormais tout l’historique (plus de `--depth 1`) : `brain upgrade` peut fusionner l’amont dès l’installation (C-003).
- Tests isolés du `sy` installé sur le poste ; `brain upgrade` refuse clairement sans identité git ; `readme-drift` accepte les chemins imbriqués (`.github/workflows/`).

### Ajouté (socle)

- Mode **fork-friendly** et multi-machines : `brain.conf` centralise l’identité du fork (`GITHUB_USER`, `AUTHOR_NAME`, `HOUSE_SKILL_PREFIXES`, `NEW_SKILL_PREFIX`, `EXEMPT_PATHS`), synchronisé entre toutes les machines (MacBook, PC fixe…).
- Accueil concret de premier lancement dans `brain setup` expliquant l’apport des règles, hooks, skills et mémoire Obsidian.
- Choix de direction artistique personnelle dans `brain setup` (`DA_MODE` : garder la DA de départ du dépôt, la copier en local ou partir du gabarit vierge `templates/da-personnelle.blank.md`).
- Surcharge locale optionnelle des hooks dans `~/.config/agent-brain/hooks.conf` et nouveaux gabarits d’ingénierie (`templates/editorconfig`, `templates/env.example`, `templates/github/pull_request_template.md`, `templates/github/SECURITY.md`).
- Règles détaillées dans `rules/` : phases de travail, architecture modules + MVC, DA de projet et DA personnelle, qualité du code, Git, tests, impact, diagrammes Mermaid, stacks, dépendances, README, Obsidian, skills, synchronisation.
- Gabarits de projet : README (5 variantes), DA et tokens, maquettes, plan multi-agents `docs/plan/`, ADR, spec, licence, CHANGELOG, CONTRIBUTING, vérification locale, CI, arborescences types.
- Hooks bloquants (`git-guard`, `secret-guard`, `self-protect`, `done-gate`) et d’avertissement (`phase-gate`, `arch-guard`, `layer-guard`, `size-guard`, `token-guard`, `post-tool-lint`, `readme-drift`), avec leurs tests.
- Notifications système et téléphone (`notify`), journal des sous-agents, routage des prompts.
- Skills maison `9chrk-*` : bootstrap de projet, plan, passage de phase, DA, maquettes, module, README, ADR, revue d’impact, forge de skills, diagrammes Mermaid (choix du type et validation).
- Audit des skills (`scripts/skills-audit.sh`) et épinglage des versions dans `.skill-lock.json`.
- Skill `grilling`, dont dépend `grill-me`.
- CLI `brain` : questionnaire plein écran (flèches, retour arrière), profil par machine hors du dépôt, installation module par module (charte, skills, hooks, coffres Obsidian, MCP) ; règles de charte, skills et hooks ajoutés au dépôt proposés sans toucher au script.

### Modifié

- La charte courte qui renvoie vers `rules/` est composée par `brain` à partir de `charter/` ; `AGENTS.md` décrit désormais le travail dans ce dépôt.
- `install.sh` clone le dépôt si besoin puis lance `brain setup` (`--dry-run`, `--no-hooks` transmis).
- Le hook de démarrage `sy-session-start` passe dans le groupe `guards` (la synchro de `~/.agents` et le contexte projet servent aussi sans Synapse) et relance `brain apply --no-hooks` quand le pull a ramené des commits.
- `sy-session-start` met à jour `~/.agents` au démarrage et injecte le contexte du projet.

### Supprimé

- Skills redondantes ou inutilisées : `dev`, `banner-design`, `slides`, `webapp-testing`, `handoff`, `cv-builder`, `token-saver-codex`, `stageshow`, `diagnosing-superpowers`, `codex-better-subagents`, `planning-with-files`, `using-superpowers`.
