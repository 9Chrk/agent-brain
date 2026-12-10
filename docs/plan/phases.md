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
    v1 : Phase 0-3 — Cadrage, Charte, Hooks, CLI brain, Smoke tests
    2026-12-07 : Vague 1 (V1) — Fork zéro friction, brain upgrade, brain doctor, sy sans Rust
    Vague 2 (V2) : MCP natif, Multi-clients, brain skills/project/stats, Préréglages
    Vague 3 (V3) : Compatibilité Windows & CI 3 OS, Tests adversariaux, Livraison v1.0.0
```

## Phases 0 à 5 — Socle (terminées)

- [x] Phase 0 — Cadrage & décisions v2 (`docs/decisions-v2.md`, `AGENTS.md`, CI)
- [x] Phase 1 — Charte, règles, gabarits et hooks couverts par `hooks/tests/run.sh`
- [x] Phase 2 — CLI `brain` modulaire (`setup`, `apply`, `status`, `list`, `uninstall`, `update`)
- [x] Phase 3 — Validation headless dans un `HOME` jetable (`tests/smoke.sh`)
- [x] Phases 4 & 5 — Sans objet (outil CLI/configuration sans interface graphique)

## Phase 6 — Finition & autonomie complète (V1 → V3)

### Socle déjà livré
- [x] Fichiers sous 300 lignes et fonctions sous 50 lignes dans `brain` (`T-001`)
- [x] Faux positifs connus des gardes corrigés et couverts par des tests (`T-002`)
- [x] `shellcheck` obligatoire en local et sur `brain`/`lib/brain` (`T-003`, `T-004`)
- [x] Mise à jour automatique au démarrage (`T-005`) et socle `brain.conf` fork-friendly (`T-006`)

### Vague 1 — Fork zéro friction & autonomie (V1)
- [x] Écran d’appropriation du fork (`brain.conf` interactif) dans `brain setup` — `T-007`
- [x] Protection `.gitattributes` + `brain upgrade` (synchro upstream + notif douce) — `T-008`
- [x] Commande `brain doctor` + vérification guidée des prérequis (`jq`, etc.) — `T-009`
- [x] Téléchargement & mise à jour de `sy` précompilé (vérifié `SHA256SUMS`, sans Rust) — `T-010`
- [x] Nettoyage complet des dernières références personnelles + garde-fou d’audit — `T-012`
- [x] Audit & robustesse multi-plateformes des hooks (`ab_find_sy`, `update-note` atomique) — `T-014`
- [x] Préréglages de profil au 1er lancement & `brain profile` — `T-019` (#70)

### Vague 2 — Mémoire native, multi-clients & observabilité (V2)
- [x] Bascule MCP vers `sy mcp` natif (avec fallback `mcp-obsidian`) — `T-011`
- [x] Support multi-clients étendu (Gemini CLI, Cursor, etc.) — `T-015`
- [x] Gestion avancée des skills (`brain skills status/audit/verify`) — `T-017`
- [x] Commandes projet (`brain project check/exempt/skip` protégé par `self-protect`) — `T-018`
- [x] Observabilité locale des hooks (`brain stats`, zéro contenu) — `T-020` (#71)

### Vague 3 — Multi-OS & durcissement (V3)
- [x] Compatibilité Windows (Git Bash / WSL, fallback copies gérées) & CI Ubuntu/macOS/Windows — `T-016` (#74)
- [x] Durcissement & suite de tests adversariaux sur tous les hooks (< 150 ms) — `T-021` (#73)
- [ ] Aucun constat bloquant ouvert dans `constats.md`

## Phase 7 — Livraison finale (`v1.0.0`)

- [x] `install.sh` fork-aware (sans `--depth 1`) + guide unifié `docs/demarrage-rapide.md` — `T-013` (#72)
- [ ] Démo visuelle terminal, audit global `README.md`, `CHANGELOG.md` et tag `v1.0.0` — `T-022`
- [ ] CI verte sur toutes les branches et tous les OS (`ci.yml`, `hooks-tests.yml`, `skills-audit.yml`)
