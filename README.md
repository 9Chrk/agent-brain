# agent-brain

![Shell](https://img.shields.io/badge/Shell-POSIX%20sh-374151?style=flat-square) ![Agents](https://img.shields.io/badge/agents-Claude%20Code%20%C2%B7%20Codex-4F46E5?style=flat-square) ![Skills](https://img.shields.io/badge/skills-37-059669?style=flat-square)

agent-brain est le **cerveau partagé des agents de code**. Ce dépôt ne contient aucune application : seulement ce que Claude Code et Codex lisent ou déclenchent sur chaque machine — la charte, les règles, les gabarits de projet, les hooks, les skills et la mémoire Obsidian.

Tout s’installe **module par module** avec le CLI `brain` : on répond à quelques questions (comme l’onboarding de Synapse) et seul ce qui a été choisi est branché. Ça marche sur une machine vierge comme sur une machine déjà équipée, sans rien écraser.

> L’application qui alimente les coffres Obsidian vit à part, dans [**synapse**](https://github.com/9Chrk/synapse). Elle est facultative.

---

<a id="demo"></a>

## 🖥️ Démo terminal

Sorties réelles sur une machine neuve, après `brain apply --profile profiles/minimal.conf` (sans couleurs, chemins ramenés à `~`). `brain setup` ouvre ensuite un questionnaire plein écran, une étape par écran.

`brain status` : liens posés, mise à jour automatique, outils trouvés.

```text
$ brain status
État
✓ ~/.claude/CLAUDE.md → ~/.agents/build/AGENTS.md
✓ ~/.claude/skills → ~/.agents/build/skills
· ~/.codex/AGENTS.md absent
· ~/.codex/skills absent

Mise à jour automatique
  mode : all (all : charte, skills et hooks · charter : sans les hooks · off)
  Synapse : canal auto
  aucun événement journalisé

Outils
✓ git
✓ jq
· claude absent
· codex absent
· gemini absent
· sy absent
✓ npx
· ruff absent
· prettier absent
· agent-browser absent
```

`brain doctor` : prérequis, formateurs et liens, avec la commande d’installation de ce qui manque.

```text
$ brain doctor
agent-brain doctor · Darwin arm64 · paquet : brew · profil : aucun (lance brain setup)

Prérequis
✓ git : git version 2.50.1 (Apple Git-155)
✓ jq : jq-1.7.1-apple
· client claude : absent du PATH
✓ npx / Node : v26.13.0
· formateur ruff : absent — brew install ruff
· formateur prettier : absent — npm install -g prettier
· formateur rustfmt : absent — rustup component add rustfmt
· formateur shfmt : absent — brew install shfmt
✓ shellcheck : /opt/homebrew/bin/shellcheck

Synapse, liens et hooks
· sy : non installé (optionnel tant que synapse est désactivé)
✓ lien : ~/.claude/CLAUDE.md
✓ lien : ~/.claude/skills
✓ journal hooks Synapse : aucune erreur récente
✓ Diagnostic sain
```

---

## 📖 Sommaire

- [Démo terminal](#demo)
- [Démarrage rapide](#demarrage)
- [Les modules](#modules)
- [Commandes](#commandes)
- [Le profil](#profil)
- [Ce que `brain` modifie](#modifications)
- [Fonctionnement](#fonctionnement)
- [Règles](#regles)
- [Hooks](#hooks)
- [Skills](#skills)
- [Gabarits de projet](#gabarits)
- [Structure du dépôt](#structure-du-depot)
- [Vérifications](#verifications)
- [Problèmes fréquents](#problemes-frequents)
- [Dépôts liés](#depots-lies)
- [Contribuer](#contribuer)
- [Licence](#licence)

<a id="demarrage"></a>

## 🚀 Démarrage rapide

> **Parcours complet en 5 minutes** (fork, `agent-brain`, Synapse et `sy`, vérification, mises à jour, deuxième machine) : [`docs/demarrage-rapide.md`](docs/demarrage-rapide.md).

Prérequis : `git` et un shell POSIX (macOS, Linux, ou Git Bash / WSL sous Windows). Tout le reste est facultatif et `brain` dit ce qui manque.

Sous Windows sans droit de créer des liens symboliques (Git Bash par défaut), `brain` pose des **copies gérées** à la place des liens. Elles sont inscrites dans `~/.local/state/agent-brain/managed-copies` avec leur empreinte. Une copie que tu as modifiée n’est jamais écrasée ni retirée. `BRAIN_LINK_MODE=copy` force ce mode.

```bash
git clone https://github.com/9Chrk/agent-brain.git ~/.agents
~/.agents/brain setup
```

Ou, sans rien d’installé, en une ligne (le script clone le dépôt dans `~/.agents` puis lance le questionnaire) :

```bash
curl -fsSL https://raw.githubusercontent.com/9Chrk/agent-brain/main/install.sh | sh
```

Depuis ton fork, ajoute `sh -s -- --repo https://github.com/<toi>/agent-brain.git`. Le clone garde tout l’historique, pour que `brain upgrade` puisse fusionner l’amont.

Le questionnaire pose 7 questions, chacune avec une valeur par défaut (Entrée).

Dans un terminal, il s’affiche en plein écran, un écran par étape avec une barre de progression :

- **↑ ↓** (ou **j k**) pour se déplacer ;
- **Espace** pour cocher ou décocher ;
- **a** pour tout cocher ou tout décocher ;
- **Entrée** ou **→** pour valider et passer à l’écran suivant ;
- **←** pour revenir à l’écran précédent (dans un champ texte vide) ;
- **q** pour quitter sans rien changer.

Sans terminal interactif (`TERM=dumb`, tests), ou avec `BRAIN_PLAIN=1`, il bascule sur des questions numérotées.

Les étapes :

1. **Agents** à configurer : Claude Code, Codex, Gemini CLI (détectés automatiquement), Cursor ou cible générique `agents` (`~/.config/agents/`).
2. **Règles** à ajouter à la charte de base : conventions de projet, routage des modèles de sous-agents, navigation web headless (et toute règle déposée dans `charter/`).
3. **Mémoire Obsidian** : aucune, un coffre de mémoire technique, ou mémoire technique + coffre personnel. Pour chaque coffre : son nom, et l’URL git d’un coffre existant à cloner (sinon un coffre neuf est créé depuis un gabarit). Option : brancher les coffres aux agents via MCP (`mcp-obsidian`).
4. **Synapse** : capture automatique des sessions vers les coffres (proposé seulement si un coffre est choisi).
5. **Packs de skills** à installer.
6. **Hooks** : formatage du fichier écrit, garde-fous (git, secrets, phases, tailles, architecture, done-gate…).
7. **Récapitulatif** et confirmation : rien n’est écrit avant.

Pour voir ce qui serait fait sans rien toucher : `~/.agents/brain setup --dry-run`.

### S’approprier le dépôt (fork) et multi-machines

`agent-brain` est conçu pour être **forké** : chacun possède son propre cerveau et ses agents ne tirent que son propre `origin/main` via `brain update`.

1. **Forker** ce dépôt sur ton compte GitHub, puis cloner **ton** fork dans `~/.agents` :
   ```bash
   git clone https://github.com/<ton-pseudo>/agent-brain.git ~/.agents
   ~/.agents/brain setup
   ```
   *(Lors du tout premier lancement, `brain setup` présente ce que le cadre t’apporte concrètement, puis te propose soit de garder la DA minimaliste de départ, soit d’en créer une copie locale ou vierge.)*
2. **Personnaliser un seul fichier** — `brain.conf` à la racine de ton fork :
   - `GITHUB_USER` et `AUTHOR_NAME` (remplissent automatiquement les liens et licences dans `templates/`) ;
   - `HOUSE_SKILL_PREFIXES` et `NEW_SKILL_PREFIX` (les skills d’origine gardent `9chrk-` ; tes propres créations portent ton préfixe, sans casser `skills-audit.sh`) ;
   - `EXEMPT_PATHS` (dossiers de cours/prototypes exemptés du cadre sur toutes tes machines).
3. **Passer d’une machine à l’autre (ex. MacBook ↔ PC fixe)** : clone ton fork dans `~/.agents` sur chaque machine et lance `brain setup` une fois. Ensuite, tout ce qui vit dans ton dépôt (`brain.conf`, règles, hooks, skills, `rules/da-personnelle.md`) se synchronise automatiquement au démarrage des sessions via `brain update`.
4. **Récupérer les futures améliorations du dépôt d’origine** (optionnel) :
   ```bash
   git -C ~/.agents remote add upstream https://github.com/9Chrk/agent-brain.git
   git -C ~/.agents fetch upstream && git -C ~/.agents merge upstream/main
   ```

<a id="modules"></a>

## 🧩 Les modules

| Module | Ce qu’il apporte | Dépendances |
|---|---|---|
| `core` (toujours) | Charte : principes non négociables, démarrage de session, table « quelle règle lire, et quand », tokens, skills | aucune |
| `conventions` | Charte : jamais sur `main`, zéro attribution IA, code en anglais et docs en français, diagrammes Mermaid | aucune |
| `routing` | Charte : choix du modèle des sous-agents par niveau (`rules/subagent-model-routing.md`) | aucune |
| `browser` | Charte : navigation web headless uniquement ; ajoute le pack de skills `web` | `agent-browser` ou Playwright |
| `obsidian` | Coffre de mémoire technique + règles de maillage des notes | Obsidian (facultatif pour l’agent) |
| `personal` | Coffre personnel : préférences, cours, idées | idem |
| MCP | Serveurs `obsidian` et `personal-vault` (`mcp-obsidian`) dans Claude Code, Codex, Gemini CLI et Cursor | Node.js (`npx`) |
| Hooks `format` | Formate le fichier écrit (ruff, prettier, rustfmt, gofmt, shfmt) | les formateurs voulus |
| Hooks `guards` | Garde-fous v2, synchro de `~/.agents` et contexte projet au démarrage + la règle de charte qui les explique | `jq` |
| Hooks `synapse` | Garde-fou `sy guard`, capture des sessions + règles du pipeline (la fiche Synapse s’ajoute au contexte de démarrage si `sy` est là) | la CLI `sy` de Synapse |
| Packs de skills | `projet`, `method`, `quality`, `agents`, `git`, `web`, `design`, `content`, `tooling` (ou tout, ou rien) | selon la skill |

`./brain list` affiche le détail de chaque module, pack et groupe de hooks.

<a id="commandes"></a>

## ⌨️ Commandes

| Commande | Rôle |
|---|---|
| `brain setup` | Questionnaire → profil → application. Relancé, il repart des réponses précédentes. |
| `brain apply` | Réapplique le profil sans question (après avoir modifié le profil). Inutile après un merge : la mise à jour automatique le relance seule. |
| `brain update` | Mise à jour automatique, lancée en arrière-plan au démarrage de chaque session : voir plus bas. |
| `brain upgrade` | Récupère `upstream/main` sur un fork, préserve `brain.conf`, fusionne et réapplique le profil. |
| `brain status` | Profil, liens, hooks posés et outils présents ou absents. |
| `brain doctor` | Vérifie les prérequis (OS, `git`, `jq`, `sy`, formateurs), les liens, les JSON et les erreurs hooks. |
| `brain install-sy` | Installe ou met à jour la CLI `sy` de Synapse (binaire vérifié par SHA-256) dans `~/.local/bin`. Avec `sy mcp` disponible, les coffres sont branchés aux agents par le serveur MCP natif de Synapse, sans Node.js. |
| `brain list` | Modules, packs de skills et hooks disponibles. |
| `brain project check\|exempt\|skip` | Audite la conformité d’un projet au cadre (`check`, lecture seule) ou gère `.agent-brain/exempt` et `.agent-brain/skip` (humain uniquement). |
| `brain profile [list\|show\|use <nom>]` | Préréglages de `profiles/` (Découverte, Dev complet, Tout inclus) : liste, profil actif, bascule (ancien profil sauvegardé) puis réapplication. Le premier `brain setup` propose les mêmes préréglages en écran 0. |
| `brain stats [--days N]` | Blocages et avertissements par hook sur les N derniers jours (30 par défaut), lus dans `~/.local/state/agent-brain/hooks-metrics.log` : compteurs locaux (date, hook, résultat ; ni contenu ni chemin), 2000 lignes au plus, coupés par `AGENT_BRAIN_NO_METRICS=1`. |
| `brain skills [status\|verify\|audit\|diff]` | Inventaire par pack (maison vs tierces), intégrité SHA-256 contre `.skill-lock.json`, audit complet et dérives. |
| `brain uninstall` | Retire les liens et hooks posés par `brain`. Les coffres et le profil sont conservés. |

Options : `--dry-run` (affiche sans écrire), `--yes` (setup avec les valeurs par défaut, sans question), `--profile FICHIER`, `--force` (sauvegarde un fichier existant en `.bak-<date>` puis le remplace par un lien), `--no-hooks` (ne touche pas aux réglages de hooks).

`brain setup`, `apply`, `uninstall`, `update`, `upgrade`, `brain profile use` et `brain project exempt|skip` réécrivent les hooks ou dérogations : un agent ne peut pas les lancer, le hook `self-protect` le refuse (sauf `--dry-run` / `--no-hooks` hors `exempt|skip` ; `brain project check` reste toujours permis).

### Mise à jour automatique

Rien à lancer après un merge. À chaque démarrage de session, le hook `sy-session-start` lance `brain update` en arrière-plan :

1. **agent-brain** : `git pull --ff-only` de `~/.agents` (seulement s’il est sur `main` et sans modification, et sans jamais demander d’identifiants). Ensuite, `brain apply` si le commit en place n’a pas encore été appliqué : charte, skills **et hooks**.
2. **Synapse** (si `SYNAPSE_SRC` pointe vers un clone) : pull, puis `cargo build --release -p sy-cli` et remplacement du binaire `sy` quand le code a changé.
3. Ce qui a changé est dit une fois au début de la session suivante. Le journal complet est dans `~/.local/state/agent-brain/update.log`, et `brain status` montre le dernier événement.

Les hooks étant exécutés depuis `~/.agents`, un correctif de hook agit dès le pull. Seul du code relu et mergé sur `main` arrive ainsi ; une copie modifiée à la main n’est jamais écrasée.

Réglage dans le profil : `AUTO_UPDATE='all'` (défaut), `'charter'` (sans toucher aux hooks) ou `'off'`, et `SYNAPSE_SRC='~/chemin/du/clone'` (vide : Synapse non suivi).

<a id="profil"></a>

## 🗂️ Le profil

Les réponses sont enregistrées dans `~/.config/agent-brain/profile.conf`, **hors du dépôt** : le dépôt reste générique et chaque machine garde ses choix. Le fichier se modifie à la main, puis `brain apply` :

```sh
CLIENTS='claude codex'           # claude codex gemini cursor agents
CHARTER='core conventions routing browser'
SKILLS='all'                     # all, none, ou des packs : projet method quality agents git web design content tooling
HOOKS='format guards synapse'
MEMORY='agent+personal'          # none | agent | agent+personal
OBSIDIAN_HOME='~/Obsidian'
AGENT_VAULT='AgentVault'
AGENT_VAULT_GIT='https://github.com/moi/mon-coffre.git'   # vide = coffre neuf
PERSONAL_VAULT='PersonalVault'
PERSONAL_VAULT_GIT=''
EXTRA_VAULTS='CoursVault'          # coffres vides supplémentaires
MCP='yes'
```

Deux exemples prêts à l’emploi : [`profiles/minimal.conf`](profiles/minimal.conf) et [`profiles/complet.conf`](profiles/complet.conf) (`brain apply --profile profiles/minimal.conf`).

Variables d’environnement : `AGENTS_HOME` (dossier du dépôt, par défaut celui de `brain`), `BRAIN_PROFILE`, `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_HOME`, `CURSOR_DIR`, `AGENTS_DIR`, `SY_BIN`.

<a id="modifications"></a>

## 🔧 Ce que `brain` modifie

| Emplacement | Contenu |
|---|---|
| `build/AGENTS.md` (dans le dépôt, ignoré par git) | Charte composée à partir des fragments `charter/` choisis |
| `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.gemini/GEMINI.md`, `~/.cursor/rules/agent-brain.mdc`, `~/.config/agents/AGENTS.md` | Liens vers la charte composée (selon les clients choisis) |
| `~/.claude/skills`, `~/.codex/skills`, `~/.gemini/skills`, `~/.cursor/skills`, `~/.config/agents/skills` | Lien vers les skills choisies ; si le dossier existe déjà (skills perso), un lien par skill y est ajouté sans toucher au reste |
| `~/.claude/settings.json`, `~/.codex/hooks.json` | Hooks choisis, fusionnés avec `jq` ; les autres réglages et hooks sont conservés, une sauvegarde `.bak-<date>` est faite |
| `~/.claude.json`, `~/.codex/config.toml`, `~/.gemini/settings.json`, `~/.cursor/mcp.json` | Serveurs MCP `obsidian` / `personal-vault`, si demandés |
| `~/Obsidian/<coffre>` | Coffres clonés ou créés depuis `vault-templates/` ; jamais modifiés s’ils existent |

Règles de sécurité : un fichier qui n’est pas un lien posé par `brain` n’est jamais remplacé sans `--force` ; un module retiré du profil est débranché au prochain `apply` ; sans `jq`, les hooks ne sont pas fusionnés et `brain` le signale.

<a id="fonctionnement"></a>

## 🧬 Fonctionnement

```mermaid
flowchart LR
    subgraph brain["~/.agents · agent-brain"]
        cli["brain<br/>questionnaire + profil"]
        charter["charter/<br/>fragments de charte"]
        rules["rules/<br/>règles détaillées"]
        templates["templates/<br/>gabarits de projet"]
        skills["skills/<br/>37 skills"]
        hooks["hooks/<br/>gardes et contexte"]
    end

    subgraph agents["Agents"]
        claude["Claude Code<br/>~/.claude"]
        codex["Codex<br/>~/.codex"]
    end

    projet["Projet<br/>docs/plan · docs/design · docs/adr"]
    sy["sy · Synapse"]
    coffres[("Coffres Obsidian")]

    cli -->|compose| charter
    cli -->|relie charte et skills| claude & codex
    cli -->|fusionne les hooks choisis| claude & codex
    charter -. "renvoie vers" .-> rules
    claude & codex -->|événements| hooks
    hooks -->|bloque / avertit| claude & codex
    claude & codex -->|"génèrent depuis"| templates
    templates --> projet
    hooks -->|lit phase, DA, CMD_CHECK| projet
    hooks -->|capture des sessions| sy
    sy --> coffres
```

Dans un projet, le travail suit toujours le même ordre, dont les étapes sont lues par les hooks dans `docs/plan/phases.md` :

```mermaid
flowchart LR
    p0["0 · Cadrage<br/>spec validée"] --> p1["1 · Moteur<br/>règles métier, TDD,<br/>couverture ≥ 90 %"]
    p1 --> p2["2 · Back-end<br/>contrat d’API"]
    p2 --> p3["3 · Validation<br/>sans interface"]
    p3 --> p4["4 · DA + maquettes<br/>validées"]
    p4 --> p5["5 · Front"]
    p5 --> p6["6 · Finition"]
    p6 --> p7["7 · Livraison"]
```

<a id="regles"></a>

## 📏 Règles

La charte ne contient que les principes ; l’agent lit le fichier de `rules/` adapté à la situation avant d’agir.

| Fichier | Ce qu’il fixe |
|---|---|
| `perimetre.md` | Nouveaux projets, migration proposée des existants, projets exemptés (`.agent-brain/exempt`) |
| `workflow-phases.md` | Les huit phases, leurs critères de sortie, le plan dans `docs/plan/` et l’autonomie de l’agent |
| `architecture.md` | Modules verticaux, MVC élargi, sens des dépendances, une tâche = une responsabilité, ADR |
| `stacks.md` | Stack par défaut (Rust, React + TS + Tailwind + shadcn, Python, Tauri) et alternative argumentée |
| `code-quality.md` | Code en anglais, docstrings et commentaires en français, fichier ≤ 300 lignes, fonction ≤ 50 |
| `dependencies.md` | Justification, maintenance, licence, sécurité et épinglage des dépendances |
| `git.md` | Branche + PR, petits commits en français, pull fréquent, zéro attribution IA |
| `testing.md` | TDD sur le moteur, vérification locale d’abord, définition de « terminé » |
| `impact.md` | Voir plus loin que la tâche : état après action, cohérence, liaisons |
| `art-direction.md` | DA de projet avant le front, références, thèmes, maquettes, palette figée, captures |
| `da-personnelle.md` | Goûts du développeur : ce qu’il aime, ce qu’il n’aime pas, et ce qui ne vaut que pour un projet |
| `diagrammes.md` | Mermaid obligatoire, avec le bon type UML selon le sujet |
| `readme.md` | DA des README, sections obligatoires et optionnelles, visuels |
| `obsidian.md` | Capture Synapse automatique, écriture manuelle toujours annoncée et montrée |
| `skills.md` | Y penser sans obligation, préfixe `9chrk-`, versions épinglées, regard critique |
| `sync.md` | Plusieurs machines, cas du collaborateur |
| `subagent-model-routing.md` | Choix du modèle et de l’effort des sous-agents |

### Ajouter une règle de charte

Déposez un fichier `charter/NN-<id>.md` qui commence par un titre `## …` : il est proposé à l’étape 2 du questionnaire sous ce titre, et numéroté à sa place (selon `NN`) dans la charte composée. Une première ligne facultative change son comportement :

| Première ligne | Effet |
|---|---|
| *(aucune)* | proposée à l’étape 2 sous son premier titre |
| `<!-- brain:option Libellé -->` | proposée à l’étape 2 sous ce libellé |
| `<!-- brain:core Libellé -->` | toujours incluse |
| `<!-- brain:auto Libellé -->` | gérée par brain (mémoire, Synapse, garde-fous) |

Les variables `{{AGENTS_HOME}}`, `{{AGENT_VAULT}}`, `{{AGENT_VAULT_PATH}}`, `{{PERSONAL_VAULT}}`, `{{PERSONAL_VAULT_PATH}}` et `{{CLIENTS_LABEL}}` sont remplacées à la composition.

<a id="hooks"></a>

## 🪝 Hooks

Les hooks sont utilisés **en place** depuis `hooks/`, sans Python. Les gabarits `claude-settings.sy.json` et `codex-hooks.sy.json` font foi : `brain` n’en garde que les groupes choisis. Un hook ajouté au gabarit rejoint le groupe `guards` sans toucher au script.

Ce qui est dangereux est **bloqué** (code 2) ; le reste **avertit** l’agent pour qu’il corrige sa trajectoire sans être arrêté. Dans un projet exempté, seuls les gardes de sécurité restent actifs.

| Événement | Hook | Groupe | Rôle | Effet |
|---|---|---|---|---|
| `SessionStart` | `sy-session-start.sh` | `guards` | `brain update` en arrière-plan (pull, apply, Synapse) et notes de la mise à jour précédente, fiche Synapse si `sy` est là, branche, phase, statut de la DA | contexte |
| `UserPromptSubmit` | `prompt-router.sh` | `guards` | rappel adapté à l’intention (front, fonctionnalité, bug…), secret collé | contexte |
| `PreToolUse` | `sy-guard.sh` | `synapse` | `.env`, clés privées, commandes destructives ; branché seulement si `sy` est installé | **bloquant** |
| `PreToolUse` | `git-guard.sh` | `guards` | `main`, push forcé, `--no-verify`, toute attribution IA | **bloquant** |
| `PreToolUse` | `secret-guard.sh` | `guards` | clés et tokens dans un contenu écrit ou une commande | **bloquant** |
| `PreToolUse` | `self-protect.sh` | `guards` | l’agent ne touche ni à l’échappatoire, ni aux hooks, ni à leurs réglages, ni à `brain apply` | **bloquant** |
| `PreToolUse` | `phase-gate.sh` | `guards` | front écrit avant la fin du moteur, sans DA validée ou sans maquettes | avertissement |
| `PostToolUse` | `post-tool-format.sh` | `format` | ruff, prettier, rustfmt, gofmt, shfmt sur le fichier touché | — |
| `PostToolUse` | `post-tool-lint.sh` | `guards` | lint du seul fichier touché, erreurs renvoyées à l’agent | avertissement |
| `PostToolUse` | `size-guard.sh` | `guards` | fichier ou fonction trop long, docstring absente, identifiant en français | avertissement |
| `PostToolUse` | `arch-guard.sh` · `layer-guard.sh` | `guards` | hors arborescence modules/MVC, imports interdits | avertissement |
| `PostToolUse` | `token-guard.sh` | `guards` | couleurs, `px` et valeurs Tailwind en dur hors tokens | avertissement |
| `Stop` | `done-gate.sh` | `guards` | empêche l’arrêt tant que `CMD_CHECK` échoue (3 relances max) | **bloquant** |
| `Stop` | `readme-drift.sh` | `guards` | README qui ne correspond plus au dépôt | avertissement |
| `Notification` | `notify.sh` | `guards` | notification système, et téléphone via ntfy si configuré | — |
| `SubagentStop` | `subagent-log.sh` | `guards` | journal local des sous-agents, sans contenu | — |
| `Stop`, `PreCompact`, `SessionEnd` | `sy-capture.sh` | `synapse` | met la session en file pour Synapse | — |

- **Configuration** : seuils et motifs dans `hooks/hooks.conf`, surchargeables par projet dans `.agent-brain/hooks.conf`.
- **Échappatoire** : `.agent-brain/skip` (noms de hooks, avec une raison), que **seul le développeur** peut créer ; chaque usage est journalisé.
- **Téléphone** : `AGENT_BRAIN_NTFY_TOPIC` (et au besoin `AGENT_BRAIN_NTFY_SERVER`, `AGENT_BRAIN_NTFY_TOKEN`) ; seul un texte générique est envoyé.
- **Codex** : mêmes hooks via `codex-hooks.sy.json` ; `PermissionRequest` y remplace `Notification`.
- **Sans `brain`** : `sh hooks/install-sy-hooks.sh --apply` fusionne tous les hooks des gabarits d’un coup.

<a id="skills"></a>

## 🧠 Skills

Les skills tierces sont installées avec l’outil `skills` et **épinglées** dans `.skill-lock.json` (commit amont et empreinte de contenu) : aucune mise à jour n’est appliquée sans relecture. Les skills maison portent le préfixe `9chrk-`. Elles sont rangées en packs ([`modules/skill-packs.txt`](modules/skill-packs.txt)) :

| Pack | Skills |
|---|---|
| `projet` | `9chrk-project-bootstrap`, `9chrk-plan`, `9chrk-phase-gate`, `9chrk-art-direction`, `9chrk-mockups`, `9chrk-module-scaffold`, `9chrk-readme-writer`, `9chrk-adr`, `9chrk-impact-review`, `9chrk-diagrams` |
| `method` | `brainstorming`, `grill-me`, `grilling`, `writing-plans`, `executing-plans` |
| `quality` | `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `requesting-code-review`, `receiving-code-review` |
| `agents` | `dispatching-parallel-agents`, `subagent-driven-development` |
| `git` | `using-git-worktrees`, `finishing-a-development-branch` |
| `web` | `agent-browser` (principal), `playwright-cli` (secours) |
| `design` | `design`, `design-system`, `ui-ux-pro-max`, `ui-styling`, `brand` |
| `content` | `9chrk-motion-design` (vidéos de présentation) |
| `tooling` | `find-skills`, `writing-skills`, `9chrk-skill-forge`, `mcp-builder`, `ascii-terminal-animation-pack` |

Une skill ajoutée dans `skills/` apparaît toute seule dans `brain setup` et `brain list`, sans toucher au script : tant qu’elle n’est rangée dans aucun pack, elle est proposée dans le pack automatique « Autres skills » (`other`). Pour la ranger, ajoutez son nom à un pack ; une skill ne doit être que dans un seul pack (le test le vérifie). Un nom de pack qui ne correspond à aucune skill présente est ignoré. Après un `git pull` qui apporte de nouvelles skills, `brain apply` les signale si le profil ne les couvre pas.

<a id="gabarits"></a>

## 🧱 Gabarits de projet

`9chrk-project-bootstrap` copie et remplit ces gabarits au démarrage d’un vrai projet :

| Gabarit | Devient |
|---|---|
| `AGENTS.md.template` | `AGENTS.md` du projet (stack, commandes, `CMD_CHECK`, phase, architecture) + lien `CLAUDE.md` |
| `README.md.template`, `readme/*` | `README.md` (app desktop, app web, CLI, bibliothèque, dépôt de config) |
| `DA.md.template`, `da-personnelle.blank.md`, `design/tokens.json` | `docs/design/DA.md`, gabarit vierge de DA personnelle et tokens |
| `mockups/` | `docs/design/maquettes/` |
| `plan/` | `docs/plan/` : phases, à faire, fait, progression, constats |
| `adr.md.template`, `spec.md.template` | `docs/adr/NNNN-*.md`, `docs/spec.md` |
| `LICENSE.MIT`, `CHANGELOG.md.template`, `CONTRIBUTING.md.template`, `editorconfig`, `env.example`, `github/` | fichiers racine d’ingénierie (`.editorconfig`, `.env.example`, PR template, `SECURITY.md`) |
| `check/`, `ci/`, `ci-local/` | commande de vérification locale unique, workflow GitHub Actions (manuel) et CI locale Docker |
| `arborescence/` | arborescences types Rust, React, Tauri, Python |

<a id="structure-du-depot"></a>

## 📂 Structure du dépôt

```text
agent-brain/                       # cloné dans ~/.agents (ou ailleurs)
├── brain                          # CLI : setup, apply, status, list, uninstall, update
├── brain.conf                     # Identité du fork (GitHub, préfixes skills, exemptions)
├── lib/                           # brain/ : modules sourcés par brain (questionnaire, étapes, hooks, mise à jour)
├── install.sh                     # Point d’entrée machine vierge : clone complet (--repo pour un fork), puis setup
├── charter/                       # Fragments de la charte globale, avec variables {{...}}
├── modules/                       # skill-packs.txt : packs de skills du questionnaire
├── profiles/                      # Profils d’exemple (minimal, complet)
├── vault-templates/               # Squelettes des coffres neufs (agent, personal)
├── rules/                         # Règles détaillées, une par sujet
├── templates/                     # Gabarits de projet
├── hooks/                         # Hooks shell, gabarits *.sy.json, hooks.conf, lib/, tests/
├── scripts/                       # skills-audit.sh (audit des skills), ci-local.sh (CI locale)
├── ci/                            # Recette de la CI locale : local.conf, steps.sh, Dockerfile
├── skills/                        # Skills (tierces épinglées + maison 9chrk-*)
├── docs/                          # Guide « Démarrer en 5 minutes », CI locale, plan (plan/), décisions de la v2
├── tests/                         # smoke.sh : test de bout en bout de brain dans un HOME jetable
├── AGENTS.md                      # Instructions pour travailler DANS ce dépôt (pas la charte globale)
├── CLAUDE.md                      # Lien vers AGENTS.md
├── CHANGELOG.md                   # Journal des modifications
├── CONTRIBUTING.md                # Guide de contribution
├── LICENSE                        # Licence MIT
└── README.md
```

`brain` écrit aussi dans `build/` (ignoré par git) : la charte composée et la sélection de skills.

<a id="verifications"></a>

## 🧪 Vérifications

Tout se vérifie en local. La **CI locale** rejoue l'ensemble sur le poste et dans un conteneur Linux (Docker / Colima), sans dépendre du quota GitHub Actions, et peut publier le résultat sur la PR ([docs/ci-locale.md](docs/ci-locale.md)) :

```bash
sh scripts/ci-local.sh --report          # hôte + Linux, statuts local-ci/* sur le commit
```

Les workflows GitHub (`ci.yml`, `hooks-tests.yml`, `skills-audit.yml`) restent disponibles en déclenchement manuel. Les commandes unitaires :

```bash
for f in brain lib/brain/*.sh install.sh hooks/*.sh tests/*.sh; do sh -n "$f"; done
for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done
sh tests/smoke.sh                        # brain de bout en bout dans un HOME jetable
sh hooks/tests/run.sh                    # shellcheck (obligatoire) + tests de tous les hooks
sh scripts/skills-audit.sh               # frontmatter, doublons, verrou, motifs dangereux
```

`tests/smoke.sh` couvre : machine vierge, profil complet, idempotence, retour en arrière d’un module, dossier de skills perso existant, `--force`, `uninstall`, migration d’une ancienne installation, questionnaire au clavier, découverte d’une skill et d’une règle ajoutées, `--yes` et `--dry-run`.

Modifier une règle de charte, une règle ou un hook change le comportement de tous les agents sur toutes les machines : faites-en un commit séparé, au message explicite. Les hooks en place se modifient depuis un autre clone ou un worktree, jamais directement dans `~/.agents`.

<a id="problemes-frequents"></a>

## ❗ Problèmes fréquents

### `brain` dit qu’un fichier « n’est pas géré par brain »

Un vrai fichier (par exemple un `~/.claude/CLAUDE.md` écrit à la main) n’est jamais remplacé. Relancez avec `--force` pour le sauvegarder en `.bak-<date>` et le remplacer par un lien.

### Le garde-fou ou la capture ne fait rien

Les hooks Synapse appellent `sy`. Vérifiez `which sy` ; sinon, compilez-le dans Synapse (`just cli`) et copiez `target/release/sy` dans `~/.local/bin`, ou indiquez son chemin avec `SY_BIN`, puis `brain apply` (le garde-fou n’est branché qu’une fois `sy` présent).

### L’agent refuse de s’arrêter

`done-gate` relance l’agent tant que la commande de vérification du projet échoue, trois fois au plus par tour. La commande est lue sur la ligne `CMD_CHECK:` de l’`AGENTS.md` du projet, sinon `just check`, `make check` ou `scripts/check.sh`.

### Un hook bloque à tort

Ajoutez son nom et une raison dans `.agent-brain/skip` à la racine du projet. Ce fichier ne peut être créé que par vous : un agent qui essaie est bloqué.

### Mes agents ne voient plus la charte après un `git pull`

Depuis le passage à `brain`, la charte est composée dans `build/`. Lancez `~/.agents/brain apply` (ou `brain setup` la première fois) : les anciens liens vers `~/.agents/AGENTS.md` sont repointés automatiquement.

### Une skill a disparu après un `git pull`

Les skills installées hors du dépôt ne sont pas suivies tant qu’elles ne sont pas commitées avec leur entrée dans `.skill-lock.json`. `sh scripts/skills-audit.sh` signale tout écart.

<a id="depots-lies"></a>

## 🔗 Dépôts liés

| Dépôt | Rôle |
|---|---|
| [synapse](https://github.com/9Chrk/synapse) | Application desktop et CLI `sy` : ingestion, capture des sessions, recherche, sauvegarde des coffres |
| [agent-memory-vault](https://github.com/9Chrk/agent-memory-vault) | Exemple de coffre `AgentVault` : mémoire technique des projets |
| [personal-vault](https://github.com/9Chrk/personal-vault) | Exemple de coffre `PersonalVault` : notes personnelles et de cours |

<a id="contribuer"></a>

## 🤝 Contribuer

Voir [`CONTRIBUTING.md`](CONTRIBUTING.md) et [`CHANGELOG.md`](CHANGELOG.md).

<a id="licence"></a>

## 📜 Licence

Ce dépôt est distribué sous licence [MIT](LICENSE).
