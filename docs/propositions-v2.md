# agent-brain v2 — Propositions & questions ouvertes

> Document de travail (2026-12-04). Rien n'est appliqué : chaque proposition attend ta décision.
> Réponds directement sous chaque question (`→ R :`), puis on implémente par lots.

---

## 0. Ce que j'ai compris de ta demande

Aujourd'hui agent-brain dit **comment travailler** (tokens, mémoire, sécurité, Obsidian), mais presque rien sur **quoi produire et dans quel ordre**. Tu veux qu'il devienne un cadre opinioné et strict :

1. **Ordre de construction imposé** : moteur / domaine → back-end → validation sans UI → DA → front-end. Jamais l'inverse.
2. **Architecture imposée** : modules (découpage par fonctionnalité) + MVC à l'intérieur de chaque module.
3. **DA de A à Z obligatoire avant toute ligne de front** : intention, 3 références réelles, palette, thèmes, typo, espacements, motion, composants, anti-patterns.
4. **Règles strictes** de programmation, d'UI et d'architecture, **appliquées par des hooks**, pas seulement écrites.
5. **Un template de README** dans la même DA que tes autres repos.
6. **Un ménage dans les skills** : doublons, cassées, inutiles, trop lourdes.

---

## 1. Audit des skills (37 installées)

### 1.1 Problèmes constatés (faits vérifiés)

| # | Constat | Preuve | Proposition |
|---|---|---|---|
| A1 | **`dev` est inutile** : maintenance interne du dépôt `microsoft/playwright-cli` (roll de dépendances, release) | `skills/dev/SKILL.md` | Supprimer |
| A2 | **`grill-me` est cassée** : elle se contente d'appeler une skill `grilling` qui n'est pas installée | `skills/grill-me/SKILL.md` (7 lignes) | Installer `grilling` (mattpocock/skills) ou réécrire grill-me en local |
| A3 | **`cv-builder` ne peut pas se déclencher** : sa `description` vaut littéralement `">"` | frontmatter | Corriger la description ou supprimer |
| A4 | **`banner-design` est un doublon exact** de `design` | `banner-sizes-and-styles.md` identique dans les deux | Supprimer `banner-design` |
| A5 | **`slides` duplique `design`** (slides intégrées) et `design-system` (données de slides) | `design/references/slides*.md`, `design-system/data/slide-*.csv` | Supprimer `slides` |
| A6 | **`codex-better-subagents` duplique `rules/subagent-model-routing.md`** : `ROUTING.md` est identique ligne pour ligne. La skill embarque aussi 34 fichiers de dépôt (CI, LICENSE, evals, CHANGELOG) et un `SKILL.md` imbriqué en double | `diff` vide ; `skills/codex-better-subagents/skills/codex-better-subagents/SKILL.md` | Garder **une seule** source : la règle, ou la skill (mais pas les deux) |
| A7 | **3 outils navigateur pour un seul besoin** : `agent-browser`, `playwright-cli`, `webapp-testing` (scripts Python Playwright) | §7 de `AGENTS.md` cite déjà agent-browser / playwright-cli | Garder 1 principal + 1 secours ; supprimer `webapp-testing` |
| A8 | **7 skills design de la même source** (`ui-ux-pro-max-skill`), ~265 fichiers, forts chevauchements : `design`, `design-system`, `ui-ux-pro-max`, `ui-styling`, `brand`, `banner-design`, `slides` | `.skill-lock.json` | Réduire à 3 (voir §1.3) + une skill maison `art-direction` |
| A9 | **Deux systèmes de plan concurrents** : `writing-plans`/`executing-plans` (superpowers, plans dans `docs/plans/`) vs `planning-with-files` (`task_plan.md`, `findings.md`, `progress.md`) | SKILL.md respectifs | Choisir un format canonique |
| A10 | **`planning-with-files` installe ses propres hooks** (UserPromptSubmit, PreToolUse sur Read/Glob/Grep/Bash/Write/Edit, PostToolUse, Stop, PreCompact) qui se superposent à `vk-session-start` / `vk-capture` | frontmatter `hooks:` | Désactiver ses hooks ou les fusionner dans nos hooks |
| A11 | **`handoff` recoupe** `progress.md` (§2 AGENTS) et la capture Synapse (§10) | — | Garder un seul mécanisme de reprise |
| A12 | **La charte cite `$skill-creator`** (§4) qui n'est pas installé ; l'équivalent présent est `writing-skills` | `AGENTS.md` §4 | Corriger la charte |
| A13 | **§8, §9 et §10 de la charte se recoupent** : écriture manuelle Obsidian + enregistrement « silencieux » dans personal-vault + capture automatique Synapse | `AGENTS.md` | Décider qui écrit quoi (Synapse seul ? agent seulement pour les ADR ?) |
| A14 | **`using-superpowers` impose l'invocation d'une skill avant TOUTE réponse**, y compris les questions de clarification : contradictoire avec « zéro bavardage / économie de tokens » (§1) | description | Garder mais encadrer, ou retirer |
| A15 | Le README annonce « 37 skills » en dur | `README.md` | Le générer / le vérifier en CI |

### 1.2 Verdict skill par skill

Légende : ✅ garder · 🔀 fusionner · 🗑️ supprimer · ❓ dépend de ta réponse

| Domaine | Skill | Verdict | Raison |
|---|---|---|---|
| Méthode | `brainstorming` | ✅ | Point d'entrée de la phase 0 (cadrage) |
| | `grill-me` | ❓ | Cassée (A2) ; utile si réparée — c'est l'outil idéal pour la phase 0 |
| | `writing-plans` | 🔀 | Avec `planning-with-files` → un seul format (A9) |
| | `executing-plans` | ✅ | Exécution inline, complémentaire de SDD |
| | `planning-with-files` | ❓ | Lourde (534 lignes + hooks) ; garder seulement si format canonique |
| | `handoff` | 🗑️/❓ | Redondant avec progress.md + Synapse (A11) |
| Qualité | `systematic-debugging` | ✅ | |
| | `test-driven-development` | ✅ | Devient obligatoire en phase moteur |
| | `verification-before-completion` | ✅ | Pilier de la « définition de terminé » |
| | `requesting-code-review` / `receiving-code-review` | ✅ | |
| Agents | `using-superpowers` | ❓ | A14 |
| | `dispatching-parallel-agents` | ✅ | |
| | `subagent-driven-development` | ✅ | |
| | `codex-better-subagents` | 🔀 | A6 |
| | `token-saver-codex` | ❓ | Utile seulement si tu atteins souvent les quotas Codex |
| | `diagnosing-superpowers` | ❓ | Niche ; 20 fichiers ; tu l'as déjà utilisée ? |
| Git | `using-git-worktrees`, `finishing-a-development-branch` | ✅ | |
| Navigateur | `agent-browser` | ✅ | Principal (§7) |
| | `playwright-cli` | ❓ | Secours ou doublon ? |
| | `webapp-testing` | 🗑️ | A7 |
| Design | `ui-ux-pro-max` | ✅ | Base de connaissances UI/UX (styles, palettes, règles) |
| | `design-system` | ✅ | Tokens 3 couches (primitive → sémantique → composant) |
| | `brand` | 🔀 | Dans la future skill `art-direction` |
| | `ui-styling` | ❓ | Utile seulement si shadcn/Tailwind est ta stack front par défaut |
| | `design` | ❓ | Logos/CIP/icônes via API Gemini : overkill si tu ne fais pas d'identité de marque |
| | `banner-design`, `slides` | 🗑️ | A4, A5 |
| Contenus | `9chrk-motion-design`, `stageshow` | ✅/❓ | Tes vidéos de présentation ; stageshow pèse 372 fichiers |
| | `cv-builder` | ❓ | A3 |
| | `ascii-terminal-animation-pack` | ❓ | Utilisée pour Synapse/Cortex ? sinon 🗑️ |
| Outillage | `find-skills`, `writing-skills` | ✅ | |
| | `mcp-builder` | ✅/❓ | Si tu construis des MCP |
| | `dev` | 🗑️ | A1 |

**Bilan si tout est appliqué** : 37 → ~24 skills, ~400 fichiers en moins, plus aucun doublon.

### 1.3 Skills maison à créer (propositions)

| Skill | Rôle |
|---|---|
| `project-bootstrap` | Démarre un projet : AGENTS.md + README depuis templates, arborescence modules/MVC, `docs/phases.md`, CI minimale |
| `phase-gate` | Vérifie qu'une phase est terminée (critères de sortie) avant de passer à la suivante |
| `art-direction` | Produit la DA complète A→Z (§5) avec les 3 références, palette, thèmes, tokens, et la fait valider |
| `module-scaffold` | Crée un module MVC conforme (model/controller/view/tests/index public) |
| `readme-writer` | Rédige / met à jour le README dans ta DA (§3) |
| `adr` | Écrit une Architecture Decision Record (`docs/adr/NNNN-titre.md`) et la relie à Obsidian |

---

## 2. Hooks supplémentaires

### 2.1 Existant

| Événement | Script | Claude | Codex |
|---|---|---|---|
| SessionStart | `vk-session-start.sh` | ✅ | ✅ |
| PreToolUse | `vk-guard.sh` | ✅ | ❌ |
| PostToolUse (Write/Edit) | `post-tool-format.sh` (ruff / prettier) | ✅ | ❌ |
| Stop / PreCompact / SessionEnd | `vk-capture.sh` | ✅ | Stop seulement |

### 2.2 Proposés

| Prio | Événement | Hook | Ce qu'il fait | Bloquant ? |
|---|---|---|---|---|
| P1 | PreToolUse (Write/Edit) | `phase-gate.sh` | **Interdit d'écrire du front** (`*.tsx`, `*.vue`, `*.svelte`, `*.css`, `components/`, `views/`, `ui/`…) tant que `docs/design/DA.md` n'existe pas avec `status: validée`, ou tant que `docs/phases.md` n'a pas coché la phase moteur | Oui (exit 2 + message) |
| P1 | PreToolUse (Write) | `arch-guard.sh` | Refuse la création de fichiers hors de l'arborescence autorisée (ex. nouveau dossier à la racine de `src/`, fichier dans `modules/x/` hors `model/ controller/ view/`) | Oui |
| P1 | PreToolUse (Bash) | `git-guard.sh` | Bloque `git push --force`, `--no-verify`, commit direct sur `main`, message de commit non conventionnel, `git add -A` qui inclurait `.env` | Oui |
| P1 | Stop | `done-gate.sh` | Si des fichiers de code ont changé et que la commande de check du projet (lue dans `AGENTS.md` : `CMD_CHECK`) n'a pas été lancée / échoue → empêche l'agent de s'arrêter et lui renvoie la sortie (avec garde anti-boucle `stop_hook_active`) | Oui |
| P1 | PostToolUse (Write/Edit) | `post-tool-format.sh` étendu | Ajoute rustfmt, gofmt, shfmt, prettier pour md/yaml/html/vue/svelte | Non |
| P2 | PostToolUse (Write/Edit) | `post-tool-lint.sh` | Lint / typecheck rapide **du fichier touché** (eslint, `tsc --noEmit` incrémental, ruff check, cargo check, shellcheck) ; renvoie les erreurs à l'agent | Retour d'info (exit 2) |
| P2 | PostToolUse (Write/Edit) | `size-guard.sh` | Alerte si un fichier dépasse N lignes (ex. 300) ou une fonction M lignes (ex. 50) → force la modularité | Avertissement |
| P2 | PostToolUse (Write/Edit front) | `token-guard.sh` | Détecte couleurs hex/rgb en dur, `px` magiques, valeurs Tailwind arbitraires (`bg-[#…]`), polices hors DA → doit passer par les tokens | Avertissement ou bloquant |
| P2 | PostToolUse (Write/Edit) | `layer-guard.sh` | Vérifie le sens des imports : `model` n'importe jamais `view`/`controller`/`infra` ; un module n'importe un autre que via son `index` public | Bloquant |
| P2 | UserPromptSubmit | `prompt-router.sh` | Détecte l'intention (front, UI, design, nouvelle feature, bug) et injecte le rappel pertinent : « phase actuelle = X », « DA absente », « lance systematic-debugging » | Contexte injecté |
| P2 | UserPromptSubmit | `prompt-secret-scan.sh` | Repère une clé API / token collé dans le prompt et prévient | Avertissement |
| P2 | SessionStart | `vk-session-start.sh` étendu | Ajoute : branche + `git status` court, phase courante (`docs/phases.md`), statut DA, présence des fichiers de suivi | Contexte |
| P3 | SessionStart | `brain-update.sh` | `git -C ~/.agents pull --ff-only` au plus une fois par jour, silencieux | Non |
| P3 | Notification | `notify.sh` | Notification système (macOS `osascript` / Linux `notify-send`) quand l'agent attend une réponse ou une permission | Non |
| P3 | SubagentStop | `subagent-log.sh` | Journalise modèle, effort, durée, verdict de chaque sous-agent (cf. `rules/subagent-model-routing.md`) | Non |
| P3 | Stop | `readme-drift.sh` | Compare la section « Structure du dépôt » du README à l'arbo réelle et signale la dérive | Avertissement |
| P3 | PreCompact | `progress-snapshot.sh` | Écrit un instantané dans `progress.md` avant compaction | Non |

### 2.3 Hygiène des hooks eux-mêmes

- Un **fichier de config unique** `hooks/hooks.conf` (seuils, dossiers front, motifs interdits) surchargé par projet via `.agents/hooks.conf` dans le dépôt du projet.
- Une **variable d'échappement** par hook (`AGENT_BRAIN_SKIP=phase-gate`) pour les cas légitimes, journalisée.
- **Tests des hooks** : fixtures JSON + `bats` (ou script sh) en CI.
- **Parité Codex** : vérifier quels événements ta version de Codex supporte réellement et générer les deux gabarits depuis une seule liste.
- **Dédoublonner** avec les hooks de `planning-with-files` (A10).

---

## 3. Template de README

### 3.1 DA observée dans tes README (déduite de celui-ci)

- `# nom-du-repo` seul, puis une ligne de **badges shields.io `flat-square`** aux couleurs sobres (`374151` gris, `4F46E5` indigo, `059669` vert).
- **Pitch d'un paragraphe**, mot clé en **gras**, « ce dépôt est / ne contient pas ».
- Paragraphe « comment il s'intègre » (où il est cloné, ce qu'il change).
- **Blockquote de contexte** : `> Dépôt personnel · …` avec lien vers le dépôt voisin.
- `---` puis **📖 Sommaire** avec ancres explicites `<a id="…"></a>` (ancres sans accents).
- **Titres H2 préfixés d'un emoji** : ✨ Contenu · 🧰 Prérequis · 📦 Installation · 🪝 Hooks · 🧠 Skills · 🧬 Fonctionnement · 📂 Structure du dépôt · 🧪 Vérifications · ❗ Problèmes fréquents · 🔗 Dépôts liés.
- **Typographie française soignée** : apostrophe `’`, guillemets « », tirets cadratins `—`, point médian `·`.
- **Tableaux** pour tout ce qui est liste à deux colonnes (lien → cible, événement → rôle).
- **Schéma ASCII** dans un bloc ```` ```text ```` pour le fonctionnement.
- **Arborescence** commentée, commentaires alignés en colonne.
- Section « Problèmes fréquents » en **H3 = symptôme**, paragraphe = cause + correctif.

### 3.2 Proposition : `templates/README.md.template`

```markdown
# {{NOM_REPO}}

{{BADGES}}  <!-- ex. ![Rust](https://img.shields.io/badge/Rust-1.8x-374151?style=flat-square) -->

{{NOM_REPO}} est **{{PITCH_EN_UNE_PHRASE}}**. {{CE_QUE_CA_FAIT_ET_NE_FAIT_PAS}}

{{COMMENT_IL_S_INTEGRE}}

> {{CONTEXTE}} · {{LIEN_DEPOT_VOISIN}}

{{CAPTURE_OU_GIF_OPTIONNEL}}

---

## 📖 Sommaire
…

## ✨ Fonctionnalités
## 🧰 Prérequis
## 📦 Installation
## 🚀 Utilisation
## 🧬 Architecture          <!-- schéma ASCII + modules + règles MVC -->
## 🎨 Direction artistique  <!-- projets avec front : palette, typo, lien vers docs/design/DA.md -->
## 📂 Structure du dépôt
## 🧪 Vérifications         <!-- commandes exactes test / lint / build -->
## 🗺️ Feuille de route      <!-- phases (docs/phases.md) -->
## ❗ Problèmes fréquents
## 🔗 Dépôts liés
```

- Variantes par type : **app desktop**, **app web**, **CLI**, **bibliothèque**, **dépôt de config / coffre**.
- Règles de rédaction dans `rules/readme.md` (longueur, ton, typo, ordre des sections, sections obligatoires vs optionnelles).
- Un hook `readme-drift.sh` (P3) + un check CI pour les compteurs et l'arborescence.

---

## 4. Architecture : modules + MVC + ordre de construction

### 4.1 Arborescence canonique proposée (à adapter par langage)

```text
src/
├── core/                    # Noyau partagé SANS I/O : types, erreurs, résultats, utilitaires purs
├── modules/
│   └── <fonctionnalité>/    # 1 module = 1 capacité métier (vertical slice)
│       ├── model/           # Entités, règles métier, invariants, interfaces de dépôt (ports)
│       ├── controller/      # Cas d'usage : orchestrent le model, aucune logique d'affichage
│       ├── view/            # Présentation : composants UI OU sérialisation API/CLI
│       ├── <module>.test.*  # Tests (unitaires model + intégration controller)
│       └── index.*          # API publique du module — SEUL point d'entrée autorisé
├── infra/                   # Adaptateurs : base de données, HTTP, système de fichiers, LLM
└── app/                     # Composition : câblage des modules, routing, point d'entrée
docs/
├── phases.md                # Phase courante + critères de sortie cochés
├── adr/                     # Décisions d'architecture
└── design/                  # DA.md, tokens.json, refs/ (captures des 3 références)
```

### 4.2 Règles strictes proposées

1. **Sens des dépendances** : `view → controller → model`. `model` n'importe **rien** d'autre que `core`. `infra` implémente les interfaces de `model`, jamais l'inverse.
2. **Isolation des modules** : un module n'importe un autre module **que via son `index`**. Pas d'import profond (`modules/a/model/x`). Pas de dépendance circulaire.
3. **Enforcement outillé**, pas seulement écrit : `eslint-plugin-boundaries` / `dependency-cruiser` (TS), `import-linter` (Python), crates séparées par module (Rust).
4. **Taille** : fichier ≤ 300 lignes, fonction ≤ 50 lignes, ≤ 4 paramètres, profondeur d'imbrication ≤ 3 (seuils à valider).
5. **Le moteur doit tourner sans UI** : chaque fonctionnalité est utilisable et testée via tests et/ou CLI avant d'avoir un écran.
6. **Toute décision structurante → ADR** (`docs/adr/NNNN-*.md`) + note Obsidian (§8).

### 4.3 Ordre de construction (phases verrouillées)

| Phase | Contenu | Critère de sortie (vérifié par `phase-gate`) |
|---|---|---|
| 0. Cadrage | brainstorming + grill-me, spec, périmètre, non-objectifs | `docs/spec.md` validé par toi |
| 1. Domaine / moteur | `model/` de chaque module, règles métier, **TDD** | Tests verts, couverture `model/` ≥ seuil |
| 2. Back-end | `controller/`, `infra/`, persistance, contrats d'API typés | Tests d'intégration verts, contrat API figé |
| 3. Validation headless | CLI ou scripts qui exercent tous les cas d'usage | Démo bout en bout sans UI |
| 4. Direction artistique | `docs/design/DA.md` + `tokens.json` (§5) | `status: validée` par toi |
| 5. Front-end | tokens → composants (tous états) → écrans | Captures 3 breakpoints × 2 thèmes, a11y OK |
| 6. Finition | perf, accessibilité, micro-interactions, i18n | Budgets perf / Lighthouse atteints |
| 7. Livraison | README, CHANGELOG, release | README à jour, CI verte |

---

## 5. Direction artistique « de A à Z » — règles strictes

### 5.1 Livrable obligatoire : `docs/design/DA.md` (+ `tokens.json`)

1. **Intention** : 3 adjectifs, l'émotion visée, le public, et **ce que ça n'est PAS** (3 anti-adjectifs).
2. **3 références réelles** (sites ou apps) : URL, capture dans `docs/design/refs/`, **ce qu'on prend** et **ce qu'on rejette** pour chacune.
3. **Moodboard** (captures, textures, photos).
4. **Palette** :
   - primitives en échelles 50 → 950 (neutre + accent + secondaire) ;
   - tokens sémantiques (`bg`, `surface`, `surface-raised`, `border`, `text`, `text-muted`, `accent`, `success`, `warning`, `danger`, `focus`) ;
   - **thèmes clair ET sombre** (+ autres thèmes éventuels) ;
   - **contrastes WCAG vérifiés** et notés (AA ≥ 4.5:1 texte, 3:1 UI) ;
   - règle de répartition (ex. 60 / 30 / 10).
5. **Typographie** : 1 à 2 familles max (avec justification), échelle modulaire (ratio), graisses, interlignage, chiffres tabulaires pour les données.
6. **Espacement & grille** : base 4 ou 8, échelle, breakpoints, largeurs max, grille.
7. **Formes** : rayons, bordures, ombres / élévation, z-index.
8. **Iconographie & illustration** : 1 seul jeu d'icônes, style, tailles.
9. **Motion** : durées, courbes d'easing, chorégraphie, `prefers-reduced-motion`.
10. **Composants** : liste + **tous les états** (défaut, survol, focus, actif, désactivé, chargement, vide, erreur).
11. **Voix & microcopy** : ton, tutoiement / vouvoiement, messages d'erreur types.
12. **Anti-patterns interdits** (liste explicite, voir 5.3).
13. **Définition de « terminé » visuelle**.

### 5.2 Règles d'implémentation front

- **Aucune couleur, taille, rayon, ombre ou durée en dur** : tout passe par les tokens (hook `token-guard`).
- Pas de valeurs Tailwind arbitraires (`[#…]`, `[13px]`).
- **Aucun nouveau token sans mise à jour de `DA.md`**.
- Chaque écran est **rendu et inspecté** (captures headless) à 3 breakpoints × 2 thèmes avant d'être déclaré fini.
- Accessibilité : navigation clavier complète, focus visible, labels, contrastes, `reduced-motion`.
- Composants d'abord (isolés, tous états), écrans ensuite.

### 5.3 Anti-patterns « IA générique » à bannir (proposition)

Dégradé violet/indigo par défaut · Inter partout sans raison · look shadcn par défaut non retravaillé · emojis en guise d'icônes dans l'UI · glassmorphism systématique · tout centré · cartes identiques en grille de 3 · ombres floues partout · hero « titre + sous-titre + 2 boutons » générique · textes lorem ipsum · icônes de tailles incohérentes.

---

## 6. Bonnes pratiques de programmation (règles proposées)

| Thème | Règle proposée |
|---|---|
| Typage | Mode strict partout (`strict: true`, mypy/pyright strict, `#![deny(warnings)]`) ; `any` / `unwrap()` interdits hors tests |
| Erreurs | Jamais de `catch` silencieux ; erreurs typées métier ; messages actionnables |
| Nommage | Code en anglais, noms explicites, pas d'abréviations ; booléens `is/has/can` |
| Constantes | Pas de nombres / chaînes magiques ; config centralisée et validée au démarrage |
| Commentaires | Expliquent le **pourquoi**, jamais le quoi ; pas de code commenté |
| Tests | TDD obligatoire sur `model/` ; un test par bug corrigé ; tests déterministes |
| Dépendances | Chaque nouvelle dépendance justifiée (taille, maintenance, licence) ; préférer la stdlib |
| Git | Conventional commits (`type(scope): …`), commits atomiques, jamais sur `main`, PR petites |
| Sécurité | Entrées validées à la frontière ; secrets via env, jamais loggés |
| Logs | Structurés, niveaux cohérents, jamais de données personnelles |
| Docs | README + ADR + CHANGELOG à jour à chaque livraison |
| Perf | Budgets définis par projet (taille bundle, temps de démarrage, FPS) |

---

## 7. Restructuration proposée du dépôt agent-brain

```text
agent-brain/
├── AGENTS.md                 # Charte COURTE (~80 lignes) = routeur vers rules/
├── rules/
│   ├── subagent-model-routing.md   (existant)
│   ├── workflow-phases.md          # Ordre moteur → back → DA → front + critères de sortie
│   ├── architecture.md             # Modules + MVC + sens des dépendances
│   ├── art-direction.md            # DA A→Z, règles front, anti-patterns
│   ├── code-quality.md             # §6
│   ├── git.md                      # Branches, commits, PR
│   ├── testing.md                  # TDD, couverture, définition de terminé
│   └── readme.md                   # DA des README
├── templates/
│   ├── AGENTS.md.template          (enrichi : phase, arbo, CMD_CHECK, DA)
│   ├── README.md.template          + variantes
│   ├── DA.md.template
│   ├── phases.md.template
│   ├── adr.md.template
│   └── spec.md.template
├── hooks/                    # + phase-gate, arch-guard, git-guard, done-gate, token-guard…
│   └── tests/                # fixtures + tests des hooks
├── skills/                   # ~24 skills tierces + skills maison
└── docs/
    └── propositions-v2.md    (ce document)
```

Pourquoi découper : la charte est chargée **à chaque session** ; y mettre 500 lignes de règles coûte des tokens partout. Claude Code sait importer des fichiers (`@rules/x.md`), Codex non → il faut choisir une stratégie (question C3).

---

## 8. Questions (à répondre plus tard)

### A. Vision & périmètre
- **A1.** Ces règles s'appliquent à **tous** tes projets, ou seulement aux nouveaux ? Que fait-on des projets existants (Synapse…) : migration, ou règles seulement pour le nouveau code ?
  → R :
- **A2.** Y a-t-il des types de projets exemptés (scripts jetables, cours universitaires, prototypes) ? Comment l'agent les reconnaît-il (fichier marqueur, dossier) ?
  → R :
- **A3.** Quelles sont tes stacks principales aujourd'hui ? (Rust/Tauri pour Synapse, TS/React, Python… ) Les règles doivent-elles être déclinées par langage ?
  → R :
- **A4.** Qui sont les utilisateurs de ce cerveau : toi seul, ou des collaborateurs / d'autres machines partagées ?
  → R :
- **A5.** Les règles doivent-elles être écrites en français (comme aujourd'hui) ou en anglais (souvent mieux suivies par les modèles) ?
  → R :

### B. Skills
- **B1.** Tu valides la suppression de `dev`, `banner-design`, `slides`, `webapp-testing` ?
  → R :
- **B2.** `grill-me` : on installe `grilling` (source mattpocock/skills) ou je réécris une version locale adaptée à tes phases ?
  → R :
- **B3.** `cv-builder` : tu l'utilises ? On corrige la description ou on supprime ?
  → R :
- **B4.** Format de plan canonique : `task_plan.md / findings.md / progress.md` (planning-with-files) **ou** plans superpowers dans `docs/plans/` ? Lequel gagne ?
  → R :
- **B5.** On garde les hooks internes de `planning-with-files` ou on les désactive au profit des nôtres ?
  → R :
- **B6.** Routage des sous-agents : source unique = `rules/subagent-model-routing.md` ou la skill `codex-better-subagents` ?
  → R :
- **B7.** Navigateur : `agent-browser` seul, ou `agent-browser` + `playwright-cli` en secours ?
  → R :
- **B8.** Design : tu fais réellement des logos / identités de marque / bannières ? Sinon on supprime `design` (génération via API Gemini).
  → R :
- **B9.** Ta stack front par défaut est-elle shadcn + Tailwind ? (conditionne `ui-styling`)
  → R :
- **B10.** `stageshow`, `ascii-terminal-animation-pack`, `diagnosing-superpowers`, `token-saver-codex`, `mcp-builder` : lesquelles as-tu réellement utilisées ces 2 derniers mois ?
  → R :
- **B11.** `using-superpowers` (skill obligatoire avant toute réponse) : on garde, on assouplit, on retire ?
  → R :
- **B12.** Quelles skills maison (§1.3) veux-tu en priorité ? Ordre ?
  → R :
- **B13.** Faut-il épingler des **versions** de skills et interdire les mises à jour automatiques ?
  → R :

### C. Charte (AGENTS.md)
- **C1.** OK pour réduire `AGENTS.md` à un routeur court et déplacer le détail dans `rules/` ?
  → R :
- **C2.** §8 / §9 / §10 : qui écrit dans Obsidian ? Synapse seul (automatique) ou l'agent aussi (ADR, décisions) ? On supprime §9 « enregistrement silencieux » ?
  → R (2026-12-06) : deux niveaux seulement, la mémoire native de l'agent et les coffres (simple stockage ; Synapse et le MCP Obsidian ne sont que deux accès au même contenu). Synapse capture, l'agent n'écrit que ce qui manque, jamais en silence. Appliqué : une seule section « Mémoire » dans la charte (`charter/40-obsidian.md`, complétée par `50-personal.md` et `60-synapse.md` selon le profil).
- **C3.** Chargement des règles : import automatique (`@rules/…`, Claude seulement), consigne « lis `rules/X.md` quand Y » (Claude + Codex), ou génération d'un AGENTS.md concaténé par script ?
  → R :
- **C4.** L'annonce `[Skill: …]` en début de réponse : utile pour toi ou bruit ?
  → R :

### D. Hooks
- **D1.** Parmi les hooks proposés (§2.2), lesquels veux-tu **bloquants** et lesquels en simple **avertissement** ?
  → R :
- **D2.** Le `done-gate` (empêcher l'agent de s'arrêter tant que les checks échouent) : tu le veux ? Risque : sessions plus longues.
  → R :
- **D3.** Seuils de taille : fichier 300 lignes / fonction 50 lignes, ça te va ? Différents par langage ?
  → R :
- **D4.** Faut-il une échappatoire (`AGENT_BRAIN_SKIP=…`) ou des règles absolument non contournables ?
  → R :
- **D5.** Les hooks doivent-ils rester **POSIX sh pur** (zéro dépendance) ou peut-on utiliser `jq`, `node`, ou le binaire `vk` (Rust) pour la logique complexe ? Ou intégrer ces gardes directement dans `vk guard` ?
  → R :
- **D6.** Notifications système quand l'agent attend : oui / non ? macOS, Linux, les deux ?
  → R :
- **D7.** Mise à jour automatique quotidienne de `~/.agents` : oui / non ?
  → R :
- **D8.** Quelle version de Codex utilises-tu ? (pour savoir quels événements de hooks il supporte et viser la parité)
  → R :

### E. README
- **E1.** Tous tes repos suivent la DA observée ici (badges flat-square, sommaire, emojis, typo française) ? Peux-tu me citer 2 repos dont le README est ta référence absolue ?
  → R :
- **E2.** Faut-il une **bannière / image d'en-tête** ou une capture / GIF en haut de chaque README ? Généré comment ?
  → R :
- **E3.** README en français toujours, ou anglais pour les repos publics ?
  → R :
- **E4.** Sections obligatoires vs optionnelles : lesquelles ne doivent jamais manquer ?
  → R :
- **E5.** Palette fixe des badges (gris `374151`, indigo `4F46E5`, vert `059669`) : c'est ta charte ou c'était ponctuel ?
  → R :
- **E6.** Licence, CHANGELOG, CONTRIBUTING : à inclure par défaut ?
  → R :

### F. Architecture
- **F1.** « MVC » : MVC strict, ou MVC « élargi » (model / controller / view + services + repositories / infra) ? Ou plutôt hexagonal (ports & adapters) qui s'y rapproche ?
  → R :
- **F2.** Que veux-tu dire précisément par « moteur » ? Le domaine pur (règles métier), ou tout le back-end, ou le cœur algorithmique (ex. l'extraction de Synapse) ?
  → R :
- **F3.** Découpage des modules : par fonctionnalité métier (vertical slice) — d'accord ? Ou par couche technique ?
  → R :
- **F4.** Projets desktop (Tauri / Electron) : le back Rust/Node et le front sont-ils deux arborescences séparées avec chacune son MVC ?
  → R :
- **F5.** Monorepo (workspaces) ou un repo par projet ?
  → R :
- **F6.** Faut-il une étape « contrat d'API figé » (OpenAPI, types partagés générés) obligatoire avant le front ?
  → R :
- **F7.** Couverture de tests minimale sur le moteur : 80 % ? 90 % ? Autre ?
  → R :
- **F8.** ADR obligatoires pour quelles décisions (nouvelle dépendance, nouveau module, changement de schéma…) ?
  → R :
- **F9.** Qui valide le passage d'une phase à l'autre : toi explicitement à chaque fois, ou l'agent si les critères sont verts ?
  → R :

### G. Direction artistique
- **G1.** La DA est-elle **par projet** uniquement, ou as-tu une « DA personnelle » commune (comme Synapse / Cortex) dont chaque projet dérive ?
  → R :
- **G2.** Les 3 références : c'est toi qui les fournis, l'agent qui les propose (et tu choisis parmi 6 ?), ou mixte ?
  → R :
- **G3.** Combien de thèmes : clair + sombre obligatoires ? Thème « contraste élevé » ? Thèmes personnalisables par l'utilisateur ?
  → R :
- **G4.** Faut-il des **maquettes** (Figma, HTML statique, artifact) validées avant le code front ? Quel outil ?
  → R :
- **G5.** Niveau d'accessibilité exigé : WCAG AA ou AAA ?
  → R :
- **G6.** Polices : contraintes (gratuites seulement, auto-hébergées, Google Fonts interdit…) ?
  → R :
- **G7.** Bibliothèque d'icônes imposée (Lucide, Phosphor, Tabler, maison) ?
  → R :
- **G8.** Motion : niveau d'ambition (sobre / expressif / « cinématique » comme tes vidéos) ? Bibliothèque imposée (Framer Motion, GSAP, CSS pur) ?
  → R :
- **G9.** Valides-tu la liste d'anti-patterns (§5.3) ? Lesquels ajouter / retirer ?
  → R :
- **G10.** Le hook `token-guard` doit-il **bloquer** toute couleur en dur, ou seulement avertir ?
  → R :
- **G11.** Faut-il des captures automatiques (3 breakpoints × 2 thèmes) jointes aux PR ?
  → R :

### H. Bonnes pratiques & workflow
- **H1.** Langue du code (anglais ?) vs commentaires / docs (français ?) vs messages de commit ? (ton historique mélange les deux)
  → R :
- **H2.** Commits : conventional commits obligatoires ? Scopes imposés ?
  → R :
- **H3.** Branches : toujours une branche + PR, même seul ? Squash ou merge ?
  → R :
- **H4.** Valides-tu le tableau §6 ? Règles à durcir / assouplir ?
  → R :
- **H5.** CI type à générer pour chaque nouveau projet (lint + typecheck + tests + build) ? GitHub Actions uniquement ?
  → R :
- **H6.** Gestionnaires imposés (pnpm vs npm, uv vs pip, just vs make) ?
  → R :
- **H7.** Politique de dépendances : liste blanche / noire ? Limite de nombre ?
  → R :

### I. Mise en œuvre
- **I1.** On implémente par lots ? Ordre proposé : (1) ménage skills + charte → (2) rules/ + templates → (3) hooks P1 → (4) skills maison → (5) hooks P2/P3.
  → R :
- **I2.** Veux-tu tester les nouveaux hooks d'abord en mode « avertissement seul » pendant une semaine avant de les rendre bloquants ?
  → R :
- **I3.** Faut-il un `install.sh` qui **fusionne** automatiquement les hooks dans `settings.json` (aujourd'hui il ne fait qu'afficher) ?
  → R :
- **I4.** La CI d'agent-brain doit-elle aussi vérifier les skills (frontmatter valide, description non vide, pas de doublons de fichiers) ?
  → R :
