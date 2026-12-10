# Fait — agent-brain

| Id | Tâche | Statut | Date | PR | Notes |
| --- | --- | --- | --- | --- | --- |
| T-016 | Compatibilité Windows (Git Bash / WSL) : copies gérées, LF, sy.exe | fait | 2026-12-10 | #74 | Copies gérées si pas de liens ; jobs macOS et Windows dans le workflow manuel (CI locale : macOS + Linux) |
| T-021 | Durcissement et suite adversariale des hooks (budget < 150 ms) | fait | 2026-12-10 | #73 | Barre doublée dans self-protect, dossiers générés dans size-guard, ab_has_key ; C-006 proposé, en attente de validation |
| T-013 | install.sh fork-aware (clone complet, --repo) et guide « Démarrer en 5 minutes » | fait | 2026-12-10 | #72 | Résout C-003 ; docs/demarrage-rapide.md |
| T-020 | `brain stats` : compteurs locaux anonymes des hooks | fait | 2026-12-10 | #71 | `hooks-metrics.log` borné à 2000 lignes, `AGENT_BRAIN_NO_METRICS=1` |
| T-019 | Préréglages de profil au 1er lancement (`dev-complet`, `minimal`, `complet`) et `brain profile list|show|use` | fait | 2026-12-10 | #70 | Écran 0 du setup ; `profile use` protégé par `self-protect` |
| T-023 | CI locale `scripts/ci-local.sh` (hôte + conteneur Linux, statuts `local-ci/*`) et correctifs des tests (`PATH` isolé, upgrade sans identité git, `readme-drift`) | fait | 2026-12-10 | #67, #68 | Remplace GitHub Actions (quota épuisé) ; workflows en `workflow_dispatch` ; C-007 résolu |
| T-011 | Bascule MCP vers `sy mcp` natif (`synapse`) avec repli `mcp-obsidian` | fait | 2026-12-08 | #66 | Zéro Node quand `sy mcp` disponible ; charte & `rules/obsidian.md` |
| T-010 | Téléchargement & mise à jour de `sy` sans compiler Rust (`brain install-sy`, `SYNAPSE_CHANNEL`) | fait | 2026-12-08 | #65 | Vérification `SHA256SUMS`, protection `.app`, C-004 résolu |
| T-018 | Commandes projet (`brain project check`, `exempt`, `skip`) + protection `self-protect` | fait | 2026-12-08 | #63 | Module `lib/brain/project.sh` |
| T-017 | Gestion avancée des skills (`brain skills status/verify/audit/diff`) | fait | 2026-12-08 | #62 | Module `lib/brain/skills_cmd.sh` |
| T-015 | Support multi-clients étendu (Gemini CLI, Cursor, agents `AGENTS.md`) | fait | 2026-12-08 | #61 | Liens charte, skills & MCP |
| T-009 | Commande `brain doctor` et alerte précoce sur `jq` | fait | 2026-12-08 | #60 | Module `lib/brain/doctor.sh` |
| T-008 | Protection `.gitattributes` de `brain.conf` et `brain upgrade` (synchro upstream) | fait | 2026-12-08 | #59 | Résout la partie merge de C-003 |
| T-007 | Écran d'appropriation du fork dans `brain setup` (`brain.conf` interactif) | fait | 2026-12-08 | #58 | Module `lib/brain/fork.sh` |
| T-014 | Audit & robustesse multi-plateformes des hooks Synapse | fait | 2026-12-08 | #57 | `ab_find_sy` & lecture atomique `update-note` |
| T-012 | Nettoyage complet des références personnelles restantes & garde-fou d'audit | fait | 2026-12-07 | #56 | C-005 résolu |
| T-006 | Rendre agent-brain fork-friendly et synchronisé multi-machines | fait | 2026-12-07 | #52, #53 | `brain.conf`, choix DA, gabarits d'ingénierie, XDG isolé en tests |
| T-005 | Mise à jour automatique au démarrage (`brain update`) | fait | 2026-12-06 | #51 | C-002 résolu |
| T-004 | brain et lib/brain passés au crible de shellcheck | fait | 2026-12-06 | #50 | C-001 résolu |
| T-003 | shellcheck obligatoire en local | fait | 2026-12-06 | #46 | — |
| T-002 | Faux positifs des gardes corrigés | fait | 2026-12-06 | #42, #48, Synapse #2 | — |
| T-001 | brain découpé en modules | fait | 2026-12-06 | #49 | — |
| T-000 | v2 d'agent-brain et CLI brain | fait | 2026-12-06 | #35, #34 | — |
