---
phase: 0
nom: Cadrage
depuis: {{DATE}}
---

<!--
  Phases du projet → docs/plan/phases.md. Ordre et critères : rules/workflow-phases.md.
  Placeholders : {{DATE}} (AAAA-MM-JJ), {{NOM_PROJET}}.

  FORMAT LU PAR LES HOOKS (ne pas le casser) :
    - front matter : `phase: <entier 0-7>` = phase courante, `nom:` son nom, `depuis:` sa date de début ;
    - une section par phase, titre exact `## Phase <n> — <nom>` ;
    - critères = lignes `- [ ] …` (à faire) ou `- [x] …` (rempli), une par ligne, sans imbrication ;
    - une phase est sortable quand toutes ses cases sont `[x]`.
  L’agent passe seul à la phase suivante quand tous les critères sont cochés (mise à jour du
  front matter + entrée dans progression.md). Un critère sans objet se coche avec la mention « (sans objet : raison) ».
  Pour un projet sans interface, les phases 4 et 5 se cochent « sans objet ».
  Petit projet (script, prototype, outil interne) : ajouter `mode: leger` au front matter ; parcours
  0 → 1 → 7, sans DA ni maquettes (rules/workflow-phases.md §5).
-->

# Phases — {{NOM_PROJET}}

<!-- Vue d’ensemble, tenue à jour au passage de phase (dates réelles, pas d’estimation figée). Les hooks lisent
     le front matter et les cases à cocher, pas ce diagramme. -->

```mermaid
timeline
    title {{NOM_PROJET}}
    {{DATE}} : Phase 0 — Cadrage
    à venir : Phase 1 — Moteur
            : Phase 2 — Back-end
            : Phase 3 — Validation headless
            : Phase 4 — DA et maquettes
            : Phase 5 — Front-end
            : Phase 6 — Finition
            : Phase 7 — Livraison
```

## Phase 0 — Cadrage

- [ ] Brainstorming et séance de questions (grill-me) menés, réponses consignées
- [ ] `docs/spec.md` rédigé : objectifs, non-objectifs, périmètre, cas d’usage
- [ ] `docs/spec.md` validé par moi (`status: validée`)
- [ ] Stack choisie, alternative argumentée notée dans un ADR
- [ ] Arborescence modules + MVC posée, commande `check` locale et CI en place

## Phase 1 — Domaine / moteur

- [ ] `model/` de chaque module du périmètre écrit en TDD
- [ ] Règles métier et invariants couverts par des tests
- [ ] Couverture du moteur ≥ 90 %
- [ ] Commande `check` verte

## Phase 2 — Back-end

- [ ] `controller/` et `infra/` implémentés (persistance, réseau, fichiers)
- [ ] Contrat d’API typé et figé (si front séparé)
- [ ] Tests d’intégration verts

## Phase 3 — Validation headless

- [ ] Chaque cas d’usage de la spec exécutable via CLI ou script, sans interface
- [ ] Démo de bout en bout rejouable consignée dans `progression.md`

## Phase 4 — Direction artistique

- [ ] `docs/design/DA.md` complet, références proposées et sélectionnées
- [ ] `docs/design/tokens.json` aligné sur la DA
- [ ] DA validée par moi (`status: validée`)
- [ ] Maquettes de tous les écrans validées (`docs/design/maquettes/`)

## Phase 5 — Front-end

- [ ] Composants implémentés dans tous leurs états, tokens uniquement
- [ ] Écrans conformes aux maquettes
- [ ] Captures 3 breakpoints × thèmes retenus dans `docs/screenshots/`
- [ ] Accessibilité vérifiée (clavier, focus, labels, contrastes, mouvement réduit)

## Phase 6 — Finition

- [ ] Budgets de performance du projet atteints
- [ ] Micro-interactions et états « après action » vérifiés sur chaque parcours
- [ ] Aucun constat bloquant ouvert dans `constats.md`

## Phase 7 — Livraison

- [ ] README à jour (captures, sections obligatoires, palette)
- [ ] CHANGELOG à jour et version taguée
- [ ] CI verte sur la branche principale
