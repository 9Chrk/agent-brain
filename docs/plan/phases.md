---
phase: 6
nom: Finition
depuis: 2026-12-06
---

<!--
  Format lu par les hooks : voir templates/plan/phases.md. agent-brain n'a pas d'interface :
  les phases 4 et 5 sont cochées « sans objet ».
-->

# Phases — agent-brain

```mermaid
timeline
    title agent-brain
    v1 : Phase 0 — Cadrage
       : Phase 1 — Moteur (charte, règles, hooks)
       : Phase 2 — CLI brain
       : Phase 3 — Validation headless (smoke test)
    2026-12-06 : Phase 6 — Finition
    à venir : Phase 7 — Livraison
```

## Phase 0 — Cadrage

- [x] Brainstorming et séance de questions (grilling) menés, réponses consignées (docs/decisions-v2.md)
- [x] Spécification rédigée (sans objet : docs/decisions-v2.md et docs/propositions-v2.md en tiennent lieu)
- [x] Spécification validée par moi (sans objet : décisions v2 validées)
- [x] Stack choisie : POSIX sh sans Python, jq facultatif (AGENTS.md)
- [x] Arborescence posée, commandes de vérification locales et CI en place

## Phase 1 — Domaine / moteur

- [x] Charte, règles, gabarits et hooks écrits
- [x] Comportement des hooks couvert par des tests (hooks/tests)
- [x] Couverture du moteur ≥ 90 % (sans objet : pas d'outil de couverture en sh ; un cas par règle de hook)
- [x] Tests des hooks verts

## Phase 2 — Back-end

- [x] CLI brain : setup, apply, status, list, uninstall
- [x] Contrat d'API (sans objet : pas d'API)
- [x] Smoke test de bout en bout vert (tests/smoke.sh)

## Phase 3 — Validation headless

- [x] Chaque commande de brain exécutable dans un HOME jetable (tests/smoke.sh)
- [x] Démo de bout en bout rejouable (sans objet : le smoke test la rejoue)

## Phase 4 — Direction artistique

- [x] DA (sans objet : pas d'interface graphique)
- [x] Tokens (sans objet)
- [x] DA validée (sans objet)
- [x] Maquettes (sans objet)

## Phase 5 — Front-end

- [x] Composants (sans objet : pas d'interface graphique)
- [x] Écrans (sans objet)
- [x] Captures (sans objet)
- [x] Accessibilité (sans objet)

## Phase 6 — Finition

- [ ] Fichiers sous 300 lignes et fonctions sous 50 lignes dans brain (T-001)
- [ ] Faux positifs connus des gardes corrigés et couverts par des tests (T-002)
- [ ] shellcheck vérifié en local, pas seulement en CI (T-003)
- [ ] Aucun constat bloquant ouvert dans `constats.md`

## Phase 7 — Livraison

- [ ] README à jour
- [ ] CHANGELOG à jour et version taguée
- [ ] CI verte sur la branche principale
