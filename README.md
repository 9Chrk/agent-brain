# agent-brain

![Shell](https://img.shields.io/badge/Shell-POSIX%20sh-374151?style=flat-square) ![Agents](https://img.shields.io/badge/agents-Claude%20Code%20%C2%B7%20Codex-4F46E5?style=flat-square) ![Skills](https://img.shields.io/badge/skills-37-059669?style=flat-square)

agent-brain est le **cerveau partagé de mes agents de code**. Ce dépôt ne contient aucune application : seulement ce que Claude Code et Codex lisent ou déclenchent sur chaque machine — la charte, les règles, les gabarits de projet, les hooks et les skills.

Il est cloné tel quel dans `~/.agents`. La charte y est reliée comme `~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md`, les skills comme `~/.claude/skills` et `~/.codex/skills`, et les hooks sont branchés dans les réglages des deux agents : modifier un fichier ici change le comportement de tous mes agents, sur toutes mes machines, au prochain démarrage de session.

> Dépôt personnel · l’application qui alimente les coffres Obsidian vit à part, dans [**synapse**](https://github.com/9Chrk/synapse).

---

## 📖 Sommaire

- [Contenu](#contenu)
- [Prérequis](#prerequis)
- [Installation](#installation)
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

<a id="contenu"></a>

## ✨ Contenu

- **Charte** (`AGENTS.md`) : principes non négociables et table « quelle règle lire, et quand ». Courte, car chargée à chaque session.
- **Règles** (`rules/`) : le détail — phases de travail, architecture modules + MVC, DA de projet et DA personnelle, qualité du code, Git, tests, impact, diagrammes, stacks, dépendances, README, Obsidian, skills, synchronisation, routage des sous-agents.
- **Gabarits** (`templates/`) : tout ce qu’un nouveau projet reçoit — `AGENTS.md`, README (5 variantes), DA, tokens de design, maquettes, plan multi-agents, ADR, spec, licence, CHANGELOG, CONTRIBUTING, commande de vérification locale, CI, arborescences types.
- **Hooks** (`hooks/`) : bloquent ce qui est dangereux, avertissent quand l’agent dévie, injectent le contexte du projet, notifient quand l’agent a besoin de moi, et capturent les sessions pour Synapse.
- **Skills** (`skills/`) : 37 compétences, dont 12 maison préfixées `9chrk-`, les tierces étant épinglées dans `.skill-lock.json`.
- **Scripts** (`scripts/`) : audit des skills (frontmatter, doublons, épinglage, motifs dangereux, mises à jour disponibles).
- **Installeur** (`install.sh`) : relie charte et skills, clone les coffres absents et fusionne les hooks. Idempotent, sans Python.

<a id="prerequis"></a>

## 🧰 Prérequis

- `git` et un shell POSIX (macOS, Linux, ou Git Bash / WSL sous Windows).
- [Claude Code](https://claude.com/claude-code) et / ou [Codex](https://github.com/openai/codex).
- `jq`, pour fusionner les hooks dans les réglages et pour l’audit des skills.
- La CLI `sy` de [Synapse](https://github.com/9Chrk/synapse) dans le `PATH`, pour la capture des sessions et le garde-fou des chemins sensibles.
- Facultatif : `ruff`, `prettier`, `rustfmt`, `shfmt`, `shellcheck` pour le formatage et le lint après écriture.

<a id="installation"></a>

## 📦 Installation

```bash
git clone https://github.com/9Chrk/agent-brain.git ~/.agents
sh ~/.agents/install.sh             # liens, coffres et hooks
sh ~/.agents/install.sh --dry-run   # aperçu de la fusion des hooks, sans rien écrire
sh ~/.agents/install.sh --no-hooks  # liens et coffres seulement
```

Le script crée les liens suivants s’ils n’existent pas encore, sans jamais remplacer un fichier présent :

| Lien | Cible |
|---|---|
| `~/.claude/CLAUDE.md` | `~/.agents/AGENTS.md` |
| `~/.codex/AGENTS.md` | `~/.agents/AGENTS.md` |
| `~/.claude/skills` | `~/.agents/skills` |
| `~/.codex/skills` | `~/.agents/skills` |

Il clone ensuite `AgentVault` et `PersonalVault` dans `~/Obsidian` s’ils sont absents, crée `~/Obsidian/ULBVault`, puis fusionne les hooks dans `~/.claude/settings.json` et `~/.codex/hooks.json`. La fusion ne remplace que les entrées qui pointent vers `~/.agents/hooks/` : mes autres hooks et réglages restent en place, une sauvegarde est faite avant d’écrire, et relancer le script ne change rien. Les variables `AGENTS_HOME`, `OBSIDIAN_HOME` et `GITHUB_USER` changent les emplacements.

La mise à jour est automatique : chaque démarrage de session fait un `git pull --ff-only` silencieux de `~/.agents`. Rien n’est commité ni poussé tant que le contenu ne change pas réellement.

<a id="fonctionnement"></a>

## 🧬 Fonctionnement

```mermaid
flowchart LR
    subgraph brain["~/.agents · agent-brain"]
        charte["AGENTS.md<br/>charte"]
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
    coffres[("Coffres Obsidian<br/>AgentVault · PersonalVault · ULBVault")]
    tel["Téléphone<br/>ntfy (optionnel)"]

    charte -->|lien symbolique| claude & codex
    skills -->|lien symbolique| claude & codex
    charte -. "renvoie vers" .-> rules
    claude & codex -->|événements| hooks
    hooks -->|bloque / avertit| claude & codex
    claude & codex -->|"génèrent depuis"| templates
    templates --> projet
    hooks -->|lit phase, DA, CMD_CHECK| projet
    hooks -->|capture des sessions| sy
    sy --> coffres
    hooks -->|notification| tel
```

Trois dépôts, trois rôles : **agent-brain** dit aux agents comment travailler, **synapse** transforme leurs sessions et mes fichiers en notes, et chaque **coffre** est un dépôt git de notes pures, sauvegardé uniquement quand son contenu change.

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
| `da-personnelle.md` | Mes goûts : ce que j’aime, ce que je n’aime pas, et ce qui ne vaut que pour un projet |
| `diagrammes.md` | Mermaid obligatoire, avec le bon type UML selon le sujet |
| `readme.md` | DA des README, sections obligatoires et optionnelles, visuels |
| `obsidian.md` | Capture Synapse automatique, écriture manuelle toujours annoncée et montrée |
| `skills.md` | Y penser sans obligation, préfixe `9chrk-`, versions épinglées, regard critique |
| `sync.md` | Plusieurs machines, cas du collaborateur |
| `subagent-model-routing.md` | Choix du modèle et de l’effort des sous-agents |

<a id="hooks"></a>

## 🪝 Hooks

Ce qui est dangereux est **bloqué** (code 2) ; le reste **avertit** l’agent pour qu’il corrige sa trajectoire sans être arrêté. Dans un projet exempté, seuls les gardes de sécurité restent actifs.

| Événement | Hook | Rôle | Effet |
|---|---|---|---|
| `SessionStart` | `sy-session-start.sh` | pull de `~/.agents`, fiche Synapse, branche, phase, statut de la DA | contexte |
| `UserPromptSubmit` | `prompt-router.sh` | rappel adapté à l’intention (front, fonctionnalité, bug…), secret collé | contexte |
| `PreToolUse` | `sy-guard.sh` | `.env`, clés privées, commandes destructives | **bloquant** |
| `PreToolUse` | `git-guard.sh` | `main`, push forcé, `--no-verify`, toute attribution IA | **bloquant** |
| `PreToolUse` | `secret-guard.sh` | clés et tokens dans un contenu écrit ou une commande | **bloquant** |
| `PreToolUse` | `self-protect.sh` | l’agent ne touche ni à l’échappatoire, ni aux hooks, ni à leurs réglages | **bloquant** |
| `PreToolUse` | `phase-gate.sh` | front écrit avant la fin du moteur, sans DA validée ou sans maquettes | avertissement |
| `PostToolUse` | `post-tool-format.sh` | ruff, prettier, rustfmt, gofmt, shfmt sur le fichier touché | — |
| `PostToolUse` | `post-tool-lint.sh` | lint du seul fichier touché, erreurs renvoyées à l’agent | avertissement |
| `PostToolUse` | `size-guard.sh` | fichier ou fonction trop long, docstring absente, identifiant en français | avertissement |
| `PostToolUse` | `arch-guard.sh` · `layer-guard.sh` | hors arborescence modules/MVC, imports interdits | avertissement |
| `PostToolUse` | `token-guard.sh` | couleurs, `px` et valeurs Tailwind en dur hors tokens | avertissement |
| `Stop` | `done-gate.sh` | empêche l’arrêt tant que `CMD_CHECK` échoue (3 relances max) | **bloquant** |
| `Stop` | `readme-drift.sh` | README qui ne correspond plus au dépôt | avertissement |
| `Notification` | `notify.sh` | notification système, et téléphone via ntfy si configuré | — |
| `SubagentStop` | `subagent-log.sh` | journal local des sous-agents, sans contenu | — |
| `Stop`, `PreCompact`, `SessionEnd` | `sy-capture.sh` | met la session en file pour Synapse | — |

- **Configuration** : seuils et motifs dans `hooks/hooks.conf`, surchargeables par projet dans `.agent-brain/hooks.conf`.
- **Échappatoire** : `.agent-brain/skip` (noms de hooks, avec une raison), que **seul moi** peux créer ; chaque usage est journalisé.
- **Téléphone** : `AGENT_BRAIN_NTFY_TOPIC` (et au besoin `AGENT_BRAIN_NTFY_SERVER`, `AGENT_BRAIN_NTFY_TOKEN`) ; seul un texte générique est envoyé.
- **Codex** : mêmes hooks via `codex-hooks.sy.json` ; `PermissionRequest` y remplace `Notification`.

<a id="skills"></a>

## 🧠 Skills

Les skills tierces sont installées avec l’outil `skills` et **épinglées** dans `.skill-lock.json` (commit amont et empreinte de contenu) : aucune mise à jour n’est appliquée sans que je l’aie lue. Les skills maison portent le préfixe `9chrk-`.

| Domaine | Skills |
|---|---|
| Maison | `9chrk-project-bootstrap`, `9chrk-plan`, `9chrk-phase-gate`, `9chrk-art-direction`, `9chrk-mockups`, `9chrk-module-scaffold`, `9chrk-readme-writer`, `9chrk-adr`, `9chrk-impact-review`, `9chrk-skill-forge`, `9chrk-diagrams`, `9chrk-motion-design` |
| Méthode | `brainstorming`, `grill-me`, `grilling`, `writing-plans`, `executing-plans` |
| Qualité | `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `requesting-code-review`, `receiving-code-review` |
| Agents | `dispatching-parallel-agents`, `subagent-driven-development` |
| Git | `using-git-worktrees`, `finishing-a-development-branch` |
| Navigateur | `agent-browser` (principal), `playwright-cli` (secours) |
| Design | `ui-ux-pro-max`, `design-system`, `ui-styling`, `brand`, `design` |
| Outillage | `find-skills`, `writing-skills`, `mcp-builder`, `ascii-terminal-animation-pack` |

<a id="gabarits"></a>

## 🧱 Gabarits de projet

`9chrk-project-bootstrap` copie et remplit ces gabarits au démarrage d’un vrai projet :

| Gabarit | Devient |
|---|---|
| `AGENTS.md.template` | `AGENTS.md` du projet (stack, commandes, `CMD_CHECK`, phase, architecture) + lien `CLAUDE.md` |
| `README.md.template`, `readme/*` | `README.md` dans ma DA (app desktop, app web, CLI, bibliothèque, dépôt de config) |
| `DA.md.template`, `design/tokens.json` | `docs/design/DA.md` et ses tokens |
| `mockups/` | `docs/design/maquettes/` |
| `plan/` | `docs/plan/` : phases, à faire, fait, progression, constats |
| `adr.md.template`, `spec.md.template` | `docs/adr/NNNN-*.md`, `docs/spec.md` |
| `LICENSE.MIT`, `CHANGELOG.md.template`, `CONTRIBUTING.md.template` | fichiers racine, toujours présents |
| `check/`, `ci/` | commande de vérification locale unique et workflow GitHub Actions qui l’appelle |
| `arborescence/` | arborescences types Rust, React, Tauri, Python |

<a id="structure-du-depot"></a>

## 📂 Structure du dépôt

```text
agent-brain/                       # cloné dans ~/.agents
├── AGENTS.md                      # Charte courte (→ CLAUDE.md, Codex AGENTS.md)
├── rules/                         # Règles détaillées, une par sujet
├── templates/                     # Gabarits de projet
├── hooks/
│   ├── *.sh                       # Gardes, contexte, notifications, capture Synapse
│   ├── lib/                       # Bibliothèque commune (JSON, échappatoire, config)
│   ├── hooks.conf                 # Seuils et motifs
│   ├── claude-settings.sy.json    # Bloc pour ~/.claude/settings.json
│   ├── codex-hooks.sy.json        # Bloc pour ~/.codex/hooks.json
│   ├── install-sy-hooks.sh        # Fusion des hooks dans les réglages
│   └── tests/                     # Fixtures et lanceur des tests
├── scripts/
│   └── skills-audit.sh            # Audit des skills
├── skills/                        # Skills (tierces épinglées + maison 9chrk-*)
├── docs/                          # Propositions et décisions de la v2
├── .skill-lock.json               # Sources, révisions et empreintes des skills
├── install.sh                     # Liens, coffres, hooks
├── CHANGELOG.md                   # Journal des modifications
├── CONTRIBUTING.md                # Guide de contribution
├── LICENSE                        # Licence MIT
└── README.md
```

<a id="verifications"></a>

## 🧪 Vérifications

Tout se vérifie en local ; la CI GitHub (`ci.yml`, `hooks-tests.yml`, `skills-audit.yml`) relance les mêmes commandes.

```bash
sh hooks/tests/run.sh                    # shellcheck + tests de tous les hooks
sh scripts/skills-audit.sh               # frontmatter, doublons, verrou, motifs dangereux
sh scripts/skills-audit.sh --check-updates   # mises à jour amont disponibles (n’installe rien)
for f in install.sh hooks/*.sh; do sh -n "$f"; done
for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done
```

Modifier `AGENTS.md`, une règle ou un hook change le comportement de tous les agents sur toutes les machines : faites-en un commit séparé, au message explicite. Les hooks en place se modifient depuis un autre clone ou un worktree, jamais directement dans `~/.agents`.

<a id="problemes-frequents"></a>

## ❗ Problèmes fréquents

### Le garde-fou ou la capture ne fait rien

Les hooks appellent `sy`. Vérifiez `which sy` ; sinon, compilez-le dans Synapse et copiez le binaire dans `~/.local/bin`, ou indiquez son chemin avec `SY_BIN`.

### L’agent refuse de s’arrêter

`done-gate` relance l’agent tant que la commande de vérification du projet échoue, trois fois au plus par tour. La commande est lue sur la ligne `CMD_CHECK:` de l’`AGENTS.md` du projet, sinon `just check`, `make check` ou `scripts/check.sh`.

### Un hook bloque à tort

Ajoutez son nom et une raison dans `.agent-brain/skip` à la racine du projet. Ce fichier ne peut être créé que par vous : un agent qui essaie est bloqué.

### `install.sh` dit qu’un lien « existe déjà »

Le script ne remplace jamais un fichier présent. Si `~/.claude/CLAUDE.md` est un vrai fichier, déplacez-le puis relancez l’installation.

### Une skill a disparu après un `git pull`

Les skills installées hors du dépôt ne sont pas suivies tant qu’elles ne sont pas commitées avec leur entrée dans `.skill-lock.json`. `sh scripts/skills-audit.sh` signale tout écart.

<a id="depots-lies"></a>

## 🔗 Dépôts liés

| Dépôt | Rôle |
|---|---|
| [synapse](https://github.com/9Chrk/synapse) | Application desktop et CLI `sy` : ingestion, capture des sessions, recherche, sauvegarde des coffres |
| [agent-memory-vault](https://github.com/9Chrk/agent-memory-vault) | Coffre Obsidian `AgentVault` : mémoire technique des projets |
| [personal-vault](https://github.com/9Chrk/personal-vault) | Coffre Obsidian `PersonalVault` : notes personnelles et de cours |

<a id="contribuer"></a>

## 🤝 Contribuer

Voir [`CONTRIBUTING.md`](CONTRIBUTING.md) et [`CHANGELOG.md`](CHANGELOG.md).

<a id="licence"></a>

## 📜 Licence

Ce dépôt est distribué sous licence [MIT](LICENSE).
