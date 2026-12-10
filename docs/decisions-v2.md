# agent-brain v2 — Décisions arrêtées

> Réponses aux questions de `docs/propositions-v2.md`. Ce document fait foi : en cas de doute, c'est lui qu'on suit.
> Rédigé à la première personne (auteur d'origine). Langue des règles : **français**.

---

## A. Vision & périmètre

- **A1 — Portée.** Le cadre s'applique d'office à tous les **nouveaux** projets. Pour un projet existant, l'agent **propose** une migration (liste concrète des écarts) et n'applique rien sans mon accord.
- **A2 — Exemptions.** Sont hors cadre, sauf indication contraire de ma part : projets universitaires / de cours, scripts jetables, petits scripts, prototypes. Le cadre complet (phases, architecture, DA, hooks bloquants de workflow) ne sert que quand on construit « un vrai truc ». Il faut un moyen explicite de marquer un projet comme exempté (fichier marqueur à la racine) et une détection raisonnable (dépôt de cours, script isolé). Les règles de **sécurité** restent actives partout.
- **A3 — Stacks par défaut.** Rust (back-end quasi systématique), React + TypeScript + Tailwind + shadcn/ui (front web), Python pour les parties simples, Tauri pour le desktop. L'agent propose **toujours** une alternative argumentée quand le projet a un besoin différent (ex. performance : éviter la couche web, partir sur du natif).
- **A4 — Utilisateurs.** Avant tout moi, sur plusieurs machines (MacBook, PC fixe) : le cerveau doit être à jour partout (pull au démarrage, commit + push quand le contenu change réellement). Cas secondaire à prévoir : un coffre / dépôt partagé avec un collaborateur qui utilise le même système et l'alimente avec moi.
- **A5 — Langue des règles.** Français.

## B. Skills

- **B1.** Suppression validée : `dev`, `banner-design`, `slides`, `webapp-testing`, `handoff`.
- **B2.** Installer `grilling` (mattpocock/skills) pour que `grill-me` fonctionne.
- **B3.** Supprimer `cv-builder`.
- **B4 — Plan canonique.** Un seul système, intégré au dossier `docs/` du projet, avec un sous-dossier `docs/plan/` : ce qu'il reste à faire, ce qui est fait, la progression, les constats. Plusieurs agents doivent pouvoir s'y retrouver sans refaire un travail déjà fait. On abandonne `task_plan.md / findings.md / progress.md` à la racine au profit de `docs/plan/`.
- **B5.** On n'utilise pas les hooks de `planning-with-files` : nos hooks maison seulement. (La skill elle-même est retirée, remplacée par notre skill de plan.)
- **B6.** Routage des sous-agents : notre règle `rules/subagent-model-routing.md` seule. `codex-better-subagents` est retirée.
- **B7.** Navigateur : `agent-browser` principal, `playwright-cli` en secours.
- **B8.** On garde `design` (logo, identité, bannières) même si je fais souvent ça moi-même ou via d'autres outils IA : ça dépend du projet.
- **B9.** Stack front confirmée (shadcn + Tailwind + React) : on garde `ui-styling`.
- **B10.** On garde `mcp-builder` et `ascii-terminal-animation-pack`. On supprime `token-saver-codex`, `stageshow` et `diagnosing-superpowers`.
- **B11 — Skills obligatoires ?** On assouplit : ce qui est obligatoire, c'est d'**y penser**. Si une skill correspond à la situation, on l'utilise ; on n'en cherche pas une pour le principe. `using-superpowers` (qui impose une skill avant toute réponse) est retirée au profit de cette règle dans la charte.
- **B12 — Skills maison.** Toutes préfixées `9chrk-`, écrites avec soin, avec scripts / code quand c'est utile. Règle permanente : quand un même problème revient (≈ 3 fois, ex. générer une vidéo de présentation), l'agent **propose** d'en faire une skill `9chrk-…`.
- **B13 — Versions.** Skills tierces **épinglées**, pas de mise à jour automatique. Un outil signale qu'une mise à jour existe et montre ce qui change ; on décide ensuite.

## C. Charte

- **C1.** `AGENTS.md` devient court ; le détail va dans `rules/`.
- **C2 — Obsidian.** Synapse écrit automatiquement (capture des sessions). L'agent peut aussi écrire (MCP ou outils `sy`) quand une information utile échappe à la capture automatique, mais **jamais en silence** : il dit qu'il écrit, où, et montre ce qu'il a écrit.
- **C3.** Libre choix de la stratégie de chargement des règles, tant que l'agent les respecte au maximum sans dégrader son travail (Claude Code **et** Codex).
- **C4.** On garde l'annonce `[Skill: …]` en début de réponse.

## D. Hooks

- **D1 — Bloquant ou avertissement.** Ce qui est **dangereux** est bloquant immédiatement : secrets / clés, `.env`, travail sur `main`, push forcé, contournement des vérifications, commandes destructives. Le reste (architecture, tailles, tokens de DA, phases) est un **avertissement** qui fait prendre conscience à l'agent qu'il dévie, sans l'arrêter.
- **D2 — Autonomie.** Oui au `done-gate` : l'agent ne s'arrête pas tant que ce n'est pas bon. On clarifie tout au départ, puis il implémente sans s'interrompre toutes les cinq minutes.
- **D3 — Tailles.** Fichier ≤ 300 lignes, fonction ≤ 50 lignes, quel que soit le langage. Sections courtes, jamais de fichiers immenses.
- **D4 — Échappatoire.** Oui, mais **réservée à moi**. L'agent ne doit jamais pouvoir se l'accorder lui-même ni modifier les règles / hooks pour se débloquer. Une désactivation ne vient que d'une action humaine explicite.
- **D5 — Technologie.** Pas forcément du `sh` : on peut s'appuyer sur nos outils (`sy` en Rust) ou d'autres dépendances si c'est justifié. Priorité à ce qui fonctionne sur plusieurs machines et plusieurs OS (macOS, Linux, Windows).
- **D6 — Notifications.** Oui, notification système quand l'agent a besoin de moi. En plus, prévoir un **canal téléphone** configurable (je travaille parfois à distance).
- **D7 — Mises à jour.** Pas de mise à jour quotidienne. On synchronise (pull au démarrage) et on ne commit / push que lorsque le contenu change réellement.
- **D8 — Codex.** Toujours la dernière version : viser la parité des hooks avec Claude Code autant que Codex le permet.

## E. README

- **E1 — DA des README.** Tous mes dépôts suivent la même DA. Références : le README d'agent-brain et les projets de référence du profil.
- **E2 — Visuel.** 99 % du temps : bannière / image d'en-tête + captures ou GIF. Si le projet est visuel, on le **montre**, on ne se contente pas de l'expliquer.
- **E3.** Toujours en français.
- **E4 — Sections.** Des sections **obligatoires** (présentes quel que soit le projet) et des sections **optionnelles** selon le projet (ex. « API » seulement s'il y a une API). Section DA avec la palette écrite dans un format figé, que l'agent ne modifie pas de lui-même.
- **E5.** (Palette des badges : à suivre d'après les dépôts de référence.)
- **E6.** Toujours une **licence** (MIT par défaut, l'agent peut en choisir une plus adaptée en le justifiant), toujours un **CHANGELOG**, toujours un **CONTRIBUTING**.

## F. Architecture

- **F1.** MVC, mais **pas strict** : on élargit la notion selon les besoins (services, dépôts, adaptateurs…).
- **F2 — « Moteur ».** Les règles métier et la logique métier de base, le pur back-end. Exemple Synapse : d'abord l'ingestion et l'extraction, avant toute drop zone ou interface.
- **F3.** Découpage vertical par fonctionnalité : un agent peut travailler sur un module sans casser les autres.
- **F4 — Desktop.** Tauri est bien mais pas toujours idéal : pour les projets exigeants en performance, éviter les modules web. Back-end quasi toujours en Rust (avec Node si besoin), front séparé, MVC des deux côtés.
- **F5 — Un dépôt = un projet.** Jamais de dépôt fourre-tout. Principe général et non négociable : **une tâche, une responsabilité** — un dépôt = un projet, un fichier = une responsabilité, un module = une fonctionnalité.
- **F6.** Contrat d'API : libre choix (recommandé quand front et back sont séparés).
- **F7.** Couverture du moteur **≥ 90 %**.
- **F8.** ADR obligatoires, et **tenus à jour**.
- **F9 — Passage de phase.** L'agent décide seul quand les critères sont verts et continue dans la direction donnée. Si besoin, je le relance.

## G. Direction artistique

- **G1 — Deux niveaux.**
  - **DA personnelle** (globale) : ce que j'aime et ce que je n'aime pas. Distinction capitale : « je n'aime pas X » s'applique à **tous** les projets ; « on ne fait pas X ici » ne vaut que pour le projet en cours. L'agent ne confond jamais les deux.
  - **DA par projet** : chaque projet véhicule autre chose (Synapse : cyberpunk, futuriste, outil de geek ; Shift Manager : corporate, propre, sobre).
- **G2 — Références.** C'est l'agent qui **propose** d'abord ; je valide, je sélectionne, j'ajoute les miennes. Ma DA personnelle : minimaliste, esprit Apple, avec une touche futuriste — sobriété et beauté. À éviter : effets « sloppy » (points lumineux, gloss partout), pages surchargées.
- **G3 — Thèmes.** L'agent propose selon l'outil. Logiciel professionnel destiné à des clients / entreprises (ex. Shift Manager) : **pas de dark mode**. Outil interne / geek (ex. Synapse) : dark mode OK.
- **G4 — Maquettes obligatoires.** Avant toute ligne de front, maquettes complètes (DA, placement des boutons, parcours) validées, sans toucher au code.
- **G5 — Accessibilité / compréhension.** En arrivant sur une page, on comprend à quoi elle sert sans explication : explicite mais de manière implicite, compréhension naturelle. (Plus les bases a11y techniques.)
- **G6 — Polices.** Selon la DA du projet ; éviter les polices sur-utilisées par les IA. Quelque chose de très propre.
- **G7 — Icônes.** Aucune bibliothèque imposée.
- **G8 — Motion.** Sobre, cinématique, effet « waouh » maîtrisé. Pas de sur-effets, pas de bruit visuel.
- **G9.** Liste d'anti-patterns validée ; libre de l'ajuster.
- **G10.** `token-guard` = avertissement (pas de risque de sécurité).
- **G11 — Captures automatiques.** Chaque projet a un dossier de captures (`docs/screenshots/`) où l'on voit directement les pages du logiciel, mis à jour automatiquement.

## H. Bonnes pratiques & workflow

- **H1 — Langue.** **Code toujours en anglais** (noms de variables, fonctions, types, fichiers). En français : commentaires, docstrings, documentation, messages de commit. Aucun code en français.
- **Docstrings & commentaires obligatoires.** Une docstring pour **chaque** fonction ; un commentaire dès qu'un passage est un peu complexe. Pour la maintenabilité, c'est non négociable.
- **H2 — Commits.** Pas de convention imposée, mais chaque message fait **une à deux phrases** en français, courtes et claires.
- **Commits fréquents.** Comme un vrai développeur : une fonction ou une sous-partie modifiée = un commit + push. Jamais de commit de 600 ou 1000 lignes. Pull souvent (d'autres agents peuvent travailler en parallèle).
- **H3 — Branches.** Toujours une branche + une pull request, puis merge. **Jamais d'implémentation directe sur `main`** ; on ne merge sur `main` que ce qui est sûr et carré.
- **Aucune attribution à une IA.** Interdit : `Co-Authored-By` Claude / Anthropic / Codex / OpenAI / Antigravity / tout agent, mentions « Generated with … » dans les commits, PR ou documents. Seuls des co-auteurs humains réels sont admis. L'agent écrit commits, PR et documents **en mon nom**, du point de vue d'un développeur, jamais du point de vue d'une IA. À faire respecter par un hook bloquant.
- **H4.** Tableau des bonnes pratiques : libre de l'ajuster.
- **H5 — Vérifications.** Chaque projet a des commandes **locales** pour tests, build, lint, typecheck : c'est là qu'on vérifie. La CI GitHub Actions existe (pas vide) mais n'est pas l'outil de vérification de l'agent (lent, coûteux en usage, l'agent attend). *Mise à jour 2026-12-10* : quota Actions épuisé → la CI de référence devient locale (`scripts/ci-local.sh`, hôte + conteneur Linux, statuts `local-ci/*` publiés sur le commit) ; les workflows passent en `workflow_dispatch`.
- **H6 — Gestionnaires.** Rien d'imposé (pnpm, npm, pip, just, make…), choix intelligent selon le besoin. **Pas `uv`.**
- **H7 — Dépendances.** Politique équilibrée, ni trop restrictive ni trop ouverte.

## I. Mise en œuvre

- **I1.** Par lots, étape par étape.
- **I2.** Pas de période d'essai : les hooks bloquants le sont d'emblée (uniquement pour le dangereux), les autres avertissent.
- **I3.** `install.sh` : à décider après lecture de sa version actuelle (hooks renommés `sy-*` depuis le renommage de Synapse).
- **I4 — Audit continu.** agent-brain vérifie aussi ses skills : vulnérabilités graves, redondances, frontmatter. Plus largement, on doit garder un regard critique sur le workflow, les skills, les règles et les hooks, et les faire évoluer (trop ou pas assez restrictif).

## J. Principe transversal : voir plus loin que la tâche

Quand j'implémente une fonctionnalité, je ne m'arrête pas à son périmètre strict : une fois faite, j'élargis pour vérifier **tout ce qui s'y rattache**.

- Exemple vécu (application de réservation) : l'annulation de réservation fonctionnait, mais l'écran après annulation était faux (données non rechargées). L'état « après » fait partie de la fonctionnalité.
- J'ajoute un bloc d'UI : existe-t-il déjà quelque chose de similaire ? Je reste cohérent avec l'existant.
- J'ajoute un bouton : à quoi sert-il, avec quoi interagit-il, où est-il placé, que se passe-t-il après le clic ?
- Objectif : travailler comme un ingénieur logiciel le ferait sans IA — structuré, cohérent, articulé avec le reste.

## K. Diagrammes obligatoires

Toute représentation d'architecture, de flux ou de relations dans un document (README, ADR, spec, DA, plan, règles) se fait avec de **vrais diagrammes**, jamais avec des schémas ASCII bricolés.

- Format : **Mermaid** dans des blocs ```` ```mermaid ```` (rendu natif sur GitHub et Obsidian).
- Choisir le bon type UML / diagramme :
  - architecture et modules → `flowchart` (ou `C4Context` / `C4Container`) ;
  - modèle MVC, entités, classes → `classDiagram` ;
  - parcours, appels entre couches, API → `sequenceDiagram` ;
  - cycle de vie, états d'un objet ou d'un écran → `stateDiagram-v2` ;
  - données / schéma de base → `erDiagram` ;
  - phases, planning → `gantt` ou `timeline`.
- L'arborescence de fichiers (`📂 Structure du dépôt`) peut rester un arbre texte, mais elle ne remplace jamais le diagramme d'architecture.
- Les diagrammes sont tenus à jour en même temps que le code qu'ils décrivent.

## L. À venir

- Une liste de « mini-règles » de choses que je n'aime pas sera ajoutée à la DA personnelle (`rules/da-personnelle.md`).
