# agent-brain

![Shell](https://img.shields.io/badge/Shell-POSIX%20sh-374151?style=flat-square) ![Agents](https://img.shields.io/badge/agents-Claude%20Code%20%C2%B7%20Codex-4F46E5?style=flat-square) ![Skills](https://img.shields.io/badge/skills-37-059669?style=flat-square)

agent-brain est le **cerveau partagé des agents de code** : la charte globale, les règles, les hooks, les skills et la mémoire Obsidian que Claude Code et Codex lisent ou déclenchent sur chaque machine.

Tout s’installe **module par module** avec le CLI `brain` : on répond à quelques questions (comme l’onboarding de Synapse) et seul ce qui a été choisi est branché. Ça marche sur une machine vierge comme sur une machine déjà équipée, sans rien écraser.

> L’application qui alimente les coffres Obsidian vit à part, dans [**synapse**](https://github.com/9Chrk/synapse). Elle est facultative.

---

## 📖 Sommaire

- [Démarrage rapide](#demarrage)
- [Les modules](#modules)
- [Commandes](#commandes)
- [Le profil](#profil)
- [Ce que `brain` modifie](#modifications)
- [Hooks](#hooks)
- [Skills](#skills)
- [Structure du dépôt](#structure-du-depot)
- [Vérifications](#verifications)
- [Problèmes fréquents](#problemes-frequents)
- [Dépôts liés](#depots-lies)

<a id="demarrage"></a>

## 🚀 Démarrage rapide

Prérequis : `git` et un shell POSIX (macOS, Linux ou WSL). Tout le reste est facultatif et `brain` dit ce qui manque.

```bash
git clone https://github.com/9Chrk/agent-brain.git ~/.agents
~/.agents/brain setup
```

Ou, sans rien d’installé, en une ligne (le script clone le dépôt dans `~/.agents` puis lance le questionnaire) :

```bash
curl -fsSL https://raw.githubusercontent.com/9Chrk/agent-brain/main/install.sh | sh
```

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

1. **Agents** à configurer : Claude Code, Codex (détectés automatiquement).
2. **Règles** à ajouter à la charte de base : navigation web headless, routage des modèles de sous-agents.
3. **Mémoire Obsidian** : aucune, un coffre de mémoire technique, ou mémoire technique + coffre personnel. Pour chaque coffre : son nom, et l’URL git d’un coffre existant à cloner (sinon un coffre neuf est créé depuis un gabarit). Option : brancher les coffres aux agents via MCP (`mcp-obsidian`).
4. **Synapse** : capture automatique des sessions vers les coffres (proposé seulement si un coffre est choisi).
5. **Packs de skills** à installer.
6. **Formatage** automatique des fichiers écrits par l’agent (ruff, prettier).
7. **Récapitulatif** et confirmation : rien n’est écrit avant.

Pour voir ce qui serait fait sans rien toucher : `~/.agents/brain setup --dry-run`.

<a id="modules"></a>

## 🧩 Les modules

| Module | Ce qu’il apporte | Dépendances |
|---|---|---|
| `core` (toujours) | Charte : économie de tokens, fichiers de suivi, sous-agents, skills, sécurité, `AGENTS.md` de projet | aucune |
| `routing` | Charte : choix du modèle des sous-agents par niveau (`rules/subagent-model-routing.md`) | aucune |
| `browser` | Charte : navigation web headless uniquement ; ajoute le pack de skills `web` | `agent-browser` ou Playwright |
| `obsidian` | Coffre de mémoire technique + règles de maillage des notes | Obsidian (facultatif pour l’agent) |
| `personal` | Coffre personnel : préférences, cours, idées | idem |
| MCP | Serveurs `obsidian` et `personal-vault` (`mcp-obsidian`) dans Claude Code et Codex | Node.js (`npx`) |
| `synapse` | Hooks de capture, contexte au démarrage, garde-fou `sy guard` + règles du pipeline | la CLI `sy` de Synapse |
| `format` | Hook qui formate le fichier écrit (Python : ruff ; JS/TS/JSON/CSS : prettier) | ruff, prettier |
| Packs de skills | `method`, `quality`, `agents`, `git`, `web`, `design`, `content`, `tooling` (ou tout, ou rien) | selon la skill |

`./brain list` affiche le détail de chaque pack.

<a id="commandes"></a>

## ⌨️ Commandes

| Commande | Rôle |
|---|---|
| `brain setup` | Questionnaire → profil → application. Relancé, il repart des réponses précédentes. |
| `brain apply` | Réapplique le profil sans question (après un `git pull`, ou après avoir modifié le profil à la main). |
| `brain status` | Profil, liens, hooks posés et outils présents ou absents. |
| `brain list` | Modules, packs de skills et hooks disponibles. |
| `brain uninstall` | Retire les liens et hooks posés par `brain`. Les coffres et le profil sont conservés. |

Options : `--dry-run` (affiche sans écrire), `--yes` (setup avec les valeurs par défaut, sans question), `--profile FICHIER`, `--force` (sauvegarde un fichier existant en `.bak-<date>` puis le remplace par un lien).

Mettre à jour une machine :

```bash
git -C ~/.agents pull && ~/.agents/brain apply
```

<a id="profil"></a>

## 🗂️ Le profil

Les réponses sont enregistrées dans `~/.config/agent-brain/profile.conf`, **hors du dépôt** : le dépôt reste générique et chaque machine garde ses choix. Le fichier se modifie à la main, puis `brain apply` :

```sh
CLIENTS='claude codex'
CHARTER='core routing browser'
SKILLS='all'                     # all, none, ou des packs : method quality agents git web design content tooling
HOOKS='format synapse'
MEMORY='agent+personal'          # none | agent | agent+personal
OBSIDIAN_HOME='~/Obsidian'
AGENT_VAULT='AgentVault'
AGENT_VAULT_GIT='https://github.com/moi/mon-coffre.git'   # vide = coffre neuf
PERSONAL_VAULT='PersonalVault'
PERSONAL_VAULT_GIT=''
EXTRA_VAULTS='ULBVault'          # coffres vides supplémentaires
MCP='yes'
```

Deux exemples prêts à l’emploi : [`profiles/minimal.conf`](profiles/minimal.conf) et [`profiles/complet.conf`](profiles/complet.conf) (`brain apply --profile profiles/minimal.conf`).

Variables d’environnement : `AGENTS_HOME` (dossier du dépôt, par défaut celui de `brain`), `BRAIN_PROFILE`, `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `SY_BIN`.

<a id="modifications"></a>

## 🔧 Ce que `brain` modifie

| Emplacement | Contenu |
|---|---|
| `build/AGENTS.md` (dans le dépôt, ignoré par git) | Charte composée à partir des fragments `charter/` choisis |
| `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md` | Liens vers la charte composée |
| `~/.claude/skills`, `~/.codex/skills` | Lien vers les skills choisies ; si le dossier existe déjà (skills perso), un lien par skill y est ajouté sans toucher au reste |
| `~/.claude/settings.json`, `~/.codex/hooks.json` | Hooks choisis, fusionnés avec `jq` ; les autres réglages et hooks sont conservés, une sauvegarde `.bak-<date>` est faite |
| `~/.claude.json`, `~/.codex/config.toml` | Serveurs MCP `obsidian` / `personal-vault`, si demandés |
| `~/Obsidian/<coffre>` | Coffres clonés ou créés depuis `vault-templates/` ; jamais modifiés s’ils existent |

Règles de sécurité : un fichier qui n’est pas un lien posé par `brain` n’est jamais remplacé sans `--force` ; un module retiré du profil est débranché au prochain `apply` ; sans `jq`, `brain` affiche le bloc de hooks à fusionner au lieu d’écrire.

<a id="hooks"></a>

## 🪝 Hooks

Les hooks sont utilisés **en place** depuis `hooks/`. Aucun n’exige Python.

| Événement | Script | Module | Rôle |
|---|---|---|---|
| `PostToolUse` (`Write` / `Edit`) | `post-tool-format.sh` | `format` | formate le fichier touché avec ruff ou prettier |
| `SessionStart` | `sy-session-start.sh` | `synapse` | injecte la mémoire du projet (`sy context --hook`) |
| `PreToolUse` | `sy-guard.sh` | `synapse` | bloque `.env`, clés privées et commandes destructives (`sy guard`, code 2) ; branché seulement si `sy` est installé |
| `Stop`, `PreCompact`, `SessionEnd` | `sy-capture.sh` | `synapse` | met la session en file pour Synapse, en quelques millisecondes |

Codex reçoit `SessionStart` et `Stop`. `sy-capture.sh` sort toujours avec le code 0 pour ne jamais bloquer l’agent ; les anomalies sont journalisées sans contenu de conversation.

<a id="skills"></a>

## 🧠 Skills

Les skills sont gérées par l’outil `skills` (`npx skills …`), qui les installe dans `skills/` et inscrit leur source dans `.skill-lock.json`. Elles sont rangées en packs ([`modules/skill-packs.txt`](modules/skill-packs.txt)) :

| Pack | Skills |
|---|---|
| `method` | `brainstorming`, `writing-plans`, `executing-plans`, `planning-with-files`, `grill-me`, `handoff` |
| `quality` | `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `requesting-code-review`, `receiving-code-review` |
| `agents` | `using-superpowers`, `dispatching-parallel-agents`, `subagent-driven-development`, `codex-better-subagents`, `token-saver-codex`, `diagnosing-superpowers` |
| `git` | `using-git-worktrees`, `finishing-a-development-branch` |
| `web` | `agent-browser`, `playwright-cli`, `webapp-testing` |
| `design` | `design`, `design-system`, `ui-ux-pro-max`, `ui-styling`, `brand`, `banner-design`, `slides`, `stageshow` |
| `content` | `9chrk-motion-design` (vidéos de présentation), `cv-builder` |
| `tooling` | `find-skills`, `writing-skills`, `mcp-builder`, `dev`, `ascii-terminal-animation-pack` |

Une skill ajoutée dans `skills/` apparaît toute seule dans `brain setup` et `brain list`, sans toucher au script : tant qu’elle n’est rangée dans aucun pack, elle est proposée dans le pack automatique « Autres skills » (`other`). Pour la ranger, ajoutez son nom à un pack ; une skill ne doit être que dans un seul pack (le test le vérifie). Après un `git pull` qui apporte de nouvelles skills, `brain apply` les signale si le profil ne les couvre pas.

### Ajouter une règle de charte

Déposez un fichier `charter/NN-<id>.md` qui commence par un titre `## …` : il est proposé à l’étape 2 du questionnaire sous ce titre, et numéroté à sa place (selon `NN`) dans la charte composée. Une première ligne facultative change son comportement :

| Première ligne | Effet |
|---|---|
| *(aucune)* | proposée à l’étape 2 sous son premier titre |
| `<!-- brain:option Libellé -->` | proposée à l’étape 2 sous ce libellé |
| `<!-- brain:core Libellé -->` | toujours incluse |
| `<!-- brain:auto Libellé -->` | gérée par brain (mémoire, Synapse) |

Les variables `{{AGENTS_HOME}}`, `{{AGENT_VAULT}}`, `{{AGENT_VAULT_PATH}}`, `{{PERSONAL_VAULT}}`, `{{PERSONAL_VAULT_PATH}}` et `{{CLIENTS_LABEL}}` sont remplacées à la composition.

<a id="structure-du-depot"></a>

## 📂 Structure du dépôt

```text
agent-brain/                       # cloné dans ~/.agents (ou ailleurs)
├── brain                          # CLI : setup, apply, status, list, uninstall
├── install.sh                     # Point d’entrée machine vierge : clone si besoin, puis brain setup
├── charter/                       # Fragments de la charte (un par module), avec variables {{...}}
├── modules/skill-packs.txt        # Packs de skills proposés par le questionnaire
├── profiles/                      # Profils d’exemple (minimal, complet)
├── vault-templates/               # Squelettes des coffres neufs (agent, personal)
├── rules/
│   └── subagent-model-routing.md  # Routage des sous-agents par niveau (module routing)
├── templates/
│   └── AGENTS.md.template         # Gabarit d’AGENTS.md de projet
├── hooks/                         # Hooks shell utilisés en place
├── skills/                        # Skills installées (outil `skills`)
├── tests/smoke.sh                 # Test de bout en bout dans un HOME jetable
├── build/                         # Généré par brain (ignoré) : charte composée, sélection de skills
├── AGENTS.md                      # Instructions pour travailler DANS ce dépôt (pas la charte globale)
└── .skill-lock.json               # Sources et versions des skills
```

<a id="verifications"></a>

## 🧪 Vérifications

La CI vérifie la syntaxe POSIX des scripts, le JSON, l’absence de chemin obsolète et joue une installation complète dans un HOME jetable. La même chose en local :

```bash
for f in brain install.sh hooks/*.sh tests/*.sh; do sh -n "$f"; done
sh tests/smoke.sh
```

`tests/smoke.sh` couvre : machine vierge, profil complet, idempotence, retour en arrière d’un module, dossier de skills perso existant, `--force`, `uninstall`, migration d’une ancienne installation, questionnaire au clavier, `--yes` et `--dry-run`.

<a id="problemes-frequents"></a>

## ❗ Problèmes fréquents

### `brain` dit qu’un fichier « n’est pas géré par brain »

Un vrai fichier (par exemple un `~/.claude/CLAUDE.md` écrit à la main) n’est jamais remplacé. Relancez avec `--force` pour le sauvegarder en `.bak-<date>` et le remplacer par un lien.

### Le garde-fou ou la capture ne fait rien

Les hooks Synapse appellent `sy`. Vérifiez `which sy` ; sinon, compilez-le dans Synapse (`just cli`) et copiez `target/release/sy` dans `~/.local/bin`, ou indiquez son chemin avec `SY_BIN`, puis `brain apply` (le garde-fou n’est branché qu’une fois `sy` présent).

### Mes agents ne voient plus la charte après un `git pull`

Depuis le passage à `brain`, la charte est composée dans `build/`. Lancez `~/.agents/brain apply` (ou `brain setup` la première fois) : les anciens liens vers `~/.agents/AGENTS.md` sont repointés automatiquement.

### Une skill a disparu après un `git pull`

Les skills installées hors du dépôt ne sont pas suivies tant qu’elles ne sont pas commitées avec leur entrée dans `.skill-lock.json` et dans un pack.

<a id="depots-lies"></a>

## 🔗 Dépôts liés

| Dépôt | Rôle |
|---|---|
| [synapse](https://github.com/9Chrk/synapse) | Application desktop et CLI `sy` : ingestion, capture des sessions, recherche, sauvegarde des coffres |
