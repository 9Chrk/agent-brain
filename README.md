# agent-brain

![Shell](https://img.shields.io/badge/Shell-POSIX%20sh-374151?style=flat-square) ![Agents](https://img.shields.io/badge/agents-Claude%20Code%20%C2%B7%20Codex-4F46E5?style=flat-square) ![Skills](https://img.shields.io/badge/skills-37-059669?style=flat-square)

agent-brain est le **cerveau partagé de mes agents de code**. Ce dépôt ne contient aucune application : seulement ce que Claude Code et Codex lisent ou déclenchent sur chaque machine — la charte globale, les règles, les modèles, les hooks et les skills.

Il est cloné tel quel dans `~/.agents`. La charte y est reliée comme `~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md`, les skills comme `~/.claude/skills` et `~/.codex/skills` : modifier un fichier ici change le comportement de tous les agents au prochain `git pull`.

> Dépôt personnel · l’application qui alimente les coffres Obsidian vit à part, dans [**synapse**](https://github.com/9Chrk/synapse).

---

## 📖 Sommaire

- [Contenu](#contenu)
- [Prérequis](#prerequis)
- [Installation](#installation)
- [Hooks](#hooks)
- [Skills](#skills)
- [Fonctionnement](#fonctionnement)
- [Structure du dépôt](#structure-du-depot)
- [Vérifications](#verifications)
- [Problèmes fréquents](#problemes-frequents)
- [Dépôts liés](#depots-lies)

<a id="contenu"></a>

## ✨ Contenu

- **Charte globale** (`AGENTS.md`) : économie de tokens, mémoire sur disque, routage des sous-agents, sécurité, génération des `AGENTS.md` de projet, navigation headless, mémoire Obsidian.
- **Règles** (`rules/`) : routage des sous-agents par niveau de modèle et d’effort, partagé par tous les agents.
- **Modèles** (`templates/`) : gabarit d’`AGENTS.md` de projet que les agents remplissent quand un dépôt n’en a pas.
- **Hooks** (`hooks/`) : petits scripts shell branchés sur Claude Code et Codex — garde-fou avant chaque outil, formatage après chaque écriture, capture des sessions vers Synapse.
- **Skills** (`skills/`) : 37 compétences installées avec l’outil `skills` et verrouillées par `.skill-lock.json`.
- **Installeur** (`install.sh`) : relie la charte et les skills, clone les coffres Obsidian absents. Idempotent, sans Python.

<a id="prerequis"></a>

## 🧰 Prérequis

- `git` et un shell POSIX (macOS, Linux ou WSL).
- [Claude Code](https://claude.com/claude-code) et / ou [Codex](https://github.com/openai/codex).
- Pour la capture des sessions et le garde-fou : la CLI `vk` de [Synapse](https://github.com/9Chrk/synapse) dans le `PATH`.
- Facultatif : `ruff` et `prettier` pour le formatage automatique après écriture.

<a id="installation"></a>

## 📦 Installation

```bash
git clone https://github.com/9Chrk/agent-brain.git ~/.agents
sh ~/.agents/install.sh
```

Le script crée les liens suivants s’ils n’existent pas encore, sans jamais remplacer un fichier présent :

| Lien | Cible |
|---|---|
| `~/.claude/CLAUDE.md` | `~/.agents/AGENTS.md` |
| `~/.codex/AGENTS.md` | `~/.agents/AGENTS.md` |
| `~/.claude/skills` | `~/.agents/skills` |
| `~/.codex/skills` | `~/.agents/skills` |

Il clone ensuite `AgentVault` et `PersonalVault` dans `~/Obsidian` s’ils sont absents, et crée `~/Obsidian/ULBVault`. Les variables `AGENTS_HOME`, `OBSIDIAN_HOME` et `GITHUB_USER` permettent de changer ces emplacements.

Mettre à jour une machine :

```bash
git -C ~/.agents pull
```

<a id="hooks"></a>

## 🪝 Hooks

Les hooks sont utilisés **en place** depuis `~/.agents/hooks/`. Aucun n’exige Python.

| Événement | Script | Rôle |
|---|---|---|
| `SessionStart` | `vk-session-start.sh` | injecte la mémoire du projet (`vk context --hook`) |
| `PreToolUse` | `vk-guard.sh` | bloque `.env`, clés privées et commandes destructives (`vk guard`, code 2) |
| `PostToolUse` (`Write` / `Edit`) | `post-tool-format.sh` | formate le fichier touché avec ruff ou prettier |
| `Stop`, `PreCompact`, `SessionEnd` | `vk-capture.sh` | met la session en file pour Synapse, en quelques millisecondes |

Pour les brancher, affichez les blocs à fusionner :

```bash
sh ~/.agents/hooks/install-vk-hooks.sh                  # Claude Code et Codex
sh ~/.agents/hooks/install-vk-hooks.sh --client claude  # ~/.claude/settings.json seul
sh ~/.agents/hooks/install-vk-hooks.sh --client codex   # ~/.codex/hooks.json seul
```

Le script vérifie la présence des hooks et de `vk`, puis imprime `claude-settings.vk.json` ou `codex-hooks.vk.json` ; il ne modifie aucun fichier. `vk-capture.sh` sort toujours avec le code 0 pour ne jamais bloquer l’agent ; les anomalies sont journalisées sans contenu de conversation.

<a id="skills"></a>

## 🧠 Skills

Les skills sont gérées par l’outil `skills` (`npx skills …`), qui les installe dans `~/.agents/skills` et inscrit leur source dans `.skill-lock.json`. Elles couvrent notamment :

| Domaine | Skills |
|---|---|
| Méthode | `brainstorming`, `writing-plans`, `executing-plans`, `planning-with-files`, `grill-me`, `handoff` |
| Qualité | `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `requesting-code-review`, `receiving-code-review` |
| Agents | `using-superpowers`, `dispatching-parallel-agents`, `subagent-driven-development`, `codex-better-subagents`, `token-saver-codex` |
| Git | `using-git-worktrees`, `finishing-a-development-branch` |
| Web et navigateur | `agent-browser`, `playwright-cli`, `webapp-testing` |
| Design | `design`, `design-system`, `ui-ux-pro-max`, `ui-styling`, `brand`, `banner-design`, `slides`, `stageshow` |
| Contenus | `9chrk-motion-design` (vidéos de présentation), `cv-builder` |
| Outillage | `find-skills`, `writing-skills`, `mcp-builder`, `dev`, `ascii-terminal-animation-pack` |

<a id="fonctionnement"></a>

## 🧬 Fonctionnement

```text
           ~/.agents  (ce dépôt)
   AGENTS.md · rules/ · templates/ · skills/
              │ liens symboliques
              ▼
   Claude Code / Codex ── hooks/ ──► vk (Synapse) ──► coffres Obsidian
   (~/.claude, ~/.codex)                                (AgentVault, PersonalVault, ULBVault)
                                                         └─ sauvegardés dans leurs propres dépôts git
```

Trois dépôts, trois rôles : **agent-brain** dit aux agents comment travailler, **synapse** transforme leurs sessions et vos fichiers en notes, et chaque **coffre** est un dépôt git de notes pures, sauvegardé par Synapse uniquement quand son contenu change.

<a id="structure-du-depot"></a>

## 📂 Structure du dépôt

```text
agent-brain/                       # cloné dans ~/.agents
├── AGENTS.md                      # Charte globale, source unique (→ CLAUDE.md, Codex AGENTS.md)
├── rules/
│   └── subagent-model-routing.md  # Routage des sous-agents par niveau
├── templates/
│   └── AGENTS.md.template         # Gabarit d’AGENTS.md de projet
├── hooks/
│   ├── vk-session-start.sh        # Mémoire du projet au démarrage
│   ├── vk-guard.sh                # Garde-fou PreToolUse
│   ├── vk-capture.sh              # Capture des sessions vers Synapse
│   ├── post-tool-format.sh        # Formatage ruff / prettier
│   ├── install-vk-hooks.sh        # Vérifie et affiche les blocs à fusionner
│   ├── claude-settings.vk.json    # Bloc pour ~/.claude/settings.json
│   └── codex-hooks.vk.json        # Bloc pour ~/.codex/hooks.json
├── skills/                        # Skills installées (outil `skills`) ; skills/synced/ (app Claude) ignoré
├── .skill-lock.json               # Sources et versions des skills
├── install.sh                     # Liens + clonage des coffres
└── README.md
```

<a id="verifications"></a>

## 🧪 Vérifications

La CI GitHub vérifie la syntaxe POSIX de tous les scripts, la validité des gabarits JSON et l’absence de chemin obsolète. La même chose en local :

```bash
for f in install.sh hooks/*.sh; do sh -n "$f"; done
for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done
```

Modifier `AGENTS.md` change le comportement de tous les agents sur toutes les machines : faites-en un commit séparé, au message explicite.

<a id="problemes-frequents"></a>

## ❗ Problèmes fréquents

### Le garde-fou ou la capture ne fait rien

Les hooks appellent `vk`. Vérifiez `which vk` ; sinon, compilez-le dans Synapse (`just cli`) et copiez `target/release/vk` dans `~/.local/bin`, ou indiquez son chemin avec `VK_BIN`.

### `install.sh` dit qu’un lien « existe déjà »

Le script ne remplace jamais un fichier présent. Si `~/.claude/CLAUDE.md` est un vrai fichier, déplacez-le puis relancez l’installation.

### Une skill a disparu après un `git pull`

Les skills installées hors du dépôt ne sont pas suivies tant qu’elles ne sont pas commitées avec leur entrée dans `.skill-lock.json`.

<a id="depots-lies"></a>

## 🔗 Dépôts liés

| Dépôt | Rôle |
|---|---|
| [synapse](https://github.com/9Chrk/synapse) | Application desktop et CLI `vk` : ingestion, capture des sessions, recherche, sauvegarde des coffres |
| [agent-memory-vault](https://github.com/9Chrk/agent-memory-vault) | Coffre Obsidian `AgentVault` : mémoire technique des projets |
| [personal-vault](https://github.com/9Chrk/personal-vault) | Coffre Obsidian `PersonalVault` : notes personnelles et de cours |
