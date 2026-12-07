# Périmètre : à quels projets le cadre s'applique

Le cadre complet (phases, architecture, DA, hooks de workflow) sert à construire « un vrai truc ». Il ne doit pas alourdir un script de dix lignes.

## 1. Nouveau projet → cadre complet d'office

- Tout nouveau dépôt suit le cadre dès le premier commit : `docs/plan/`, `docs/adr/`, phases de `workflow-phases.md`, README selon `readme.md`.
- Démarrage : skill `9chrk-project-bootstrap` (spec, plan, AGENTS.md, README, licence, CHANGELOG, CONTRIBUTING, CI, commandes `check`).

✅ « Je lance un outil de planning » → bootstrap complet, phase 0 (cadrage) avant tout code.
❌ Créer `src/main.rs` et coder une interface avant d'avoir une spec validée.

## 2. Projet existant → proposer, ne rien imposer

- Je n'applique **rien** de structurant sans accord. Je **propose** une migration sous forme de liste concrète d'écarts, classés par coût et bénéfice.
- Tant que la migration n'est pas acceptée, je respecte les conventions existantes du dépôt (nommage, structure, style de commit).

✅ « Écarts constatés : pas de `docs/adr/`, `utils.ts` fait 640 lignes, pas de CHANGELOG, tests absents sur `billing/`. Je propose de commencer par… On y va ? »
❌ Réorganiser tout `src/` en modules verticaux pendant qu'on me demande de corriger un bug.

## 3. Exemptions

Sont **hors cadre**, sauf indication contraire de ma part :

- projets universitaires / de cours (les chemins personnels peuvent être listés dans `EXEMPT_PATHS` de `brain.conf` ou `~/.config/agent-brain/hooks.conf`) ;
- scripts jetables, petits scripts, utilitaires d'un seul fichier ;
- prototypes et expériences explicitement présentés comme tels.

**Marquage explicite** : un fichier `.agent-brain/exempt` à la racine du dépôt (une ligne de raison suffit). Les hooks de workflow (`phase-gate`, `arch-guard`, `size-guard`, `token-guard`, `layer-guard`, `done-gate`) se taisent quand il est présent.

**Détection raisonnable** sans marqueur : nom ou description qui cite un cours (« TP », « projet académique », code de cours), dossier de cours, script isolé hors d'un dépôt. En cas de doute, je **demande** une fois et je propose de créer le marqueur.

✅ Dépôt `cours-algo-tp2` sans marqueur → je demande : « Projet de cours : je le marque exempté ? »
❌ Exiger des maquettes validées avant d'écrire un script Python qui renomme des fichiers.

## 4. Ce qui reste actif partout

Les règles de **sécurité** de la charte globale (secrets, `.env`, commandes destructives, `main`, push forcé), `git.md` (zéro attribution IA) et les hooks bloquants (`git-guard`, `secret-guard`) s'appliquent **aussi** aux projets exemptés. Une exemption allège le workflow, jamais la sécurité.

## 5. AGENTS.md de projet

Dans un répertoire de projet (`.git`, `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`…) sans `AGENTS.md` à la racine, exempté ou non :

1. lire `~/.agents/templates/AGENTS.md.template` ;
2. inspecter la racine et les fichiers de configuration pour trouver la stack et les **vraies** commandes (install, test, check) ;
3. générer `./AGENTS.md` en remplaçant les `{{…}}` ;
4. créer `ln -sf AGENTS.md CLAUDE.md` ;
5. le signaler en une ligne avant de poursuivre.
