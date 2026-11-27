# AGENTS.md — Vault Keeper

App desktop (macOS / Windows / Linux) + CLI `vk` qui centralise l'ingestion de
données vers des coffres Obsidian : glisser-déposer, dossiers surveillés, LLM
(API, local ou agent CLI) avec compteur de tokens et pause, revue des écritures,
jardinage du graphe. Architecture de référence :
[`docs/architecture/ARCHITECTURE.md`](docs/architecture/ARCHITECTURE.md)
(état d'implémentation : [`docs/architecture/STATUS.md`](docs/architecture/STATUS.md)).

## Commandes

| Tâche | Commande |
|---|---|
| Tout tester (Rust + UI) | `just test` |
| Lints + garde-fous | `just lint` |
| CI locale | `just ci` |
| App en dev | `just dev` |
| UI seule (backend simulé) | `just ui` |
| CLI | `cargo run -p vk-cli -- <cmd>` (`vk --help`) |
| Types TS depuis Rust | `just gen-bindings` |
| Installeur | `just build` |

Un agent peut tout vérifier **sans lancer l'UI** : `cargo test --workspace` couvre
le pipeline de bout en bout avec un LLM simulé, et la CLI expose toutes les actions.

## Règles non négociables (vérifiées par la CI)

1. **Réseau** : uniquement dans `crates/vk-llm` (client gardé : liste blanche,
   HTTPS, pas de redirection, DNS filtré, audit). Ailleurs : clippy et cargo-deny refusent.
2. **Écriture dans un coffre** : uniquement `crates/vk-vault`, via un `WritePlan`
   (jail, atomique, verrou, empreinte, annulation). Jamais de suppression / réécriture.
3. **Sous-process** : uniquement `crates/vk-agents` (bac à sable).
4. **Secrets** : uniquement `crates/vk-secrets` (trousseau OS). Jamais dans le
   profil, les logs, l'audit, l'UI. Aucune commande IPC ne relit une clé.
5. **Le LLM propose, le code écrit** : sortie JSON validée strictement
   (`DistillOutput::validate`), jamais exécutée ; le document ingéré est une donnée.
6. **`unsafe` interdit** (`forbid` au niveau du workspace).
7. Les exceptions `#![allow(clippy::disallowed_*)]` ne sont permises que dans les
   crates propriétaires d'une frontière (`scripts/check-boundaries.sh`).

## Je veux X → je modifie Y

| Je veux… | Fichiers | Recette |
|---|---|---|
| Nouveau dossier, couleur, budget, watcher, règle | `profile.toml` (UI : Coffres / Règles / Dossiers suivis) — **pas de code** | — |
| Nouveau pipeline, prompt, question QCM, preset | `presets/` (ou `<config>/presets/`, prioritaire) — **pas de code** | `docs/extending/add-question.md`, `add-stage.md` |
| Supporter un format (`.epub`) | `crates/vk-ingest/src/converters.rs` + `Registry::default` + test | `docs/extending/add-converter.md` |
| Ajouter un fournisseur API | rien si OpenAI-compatible (`flavor = "openai"` + `base_url`), sinon `crates/vk-llm/src/providers.rs` | `docs/extending/add-provider.md` |
| Brancher un autre agent CLI | `crates/vk-agents/src/adapters.rs` | `docs/extending/add-agent-adapter.md` |
| Nouvelle étape de pipeline | `crates/vk-types` (`Stage`) + `crates/vk-engine/src/pipeline.rs` | `docs/extending/add-stage.md` |
| Transformation sans toucher au cœur | plugin WASM dans `plugins/<nom>/` | `docs/extending/add-plugin.md` |
| Nouvel écran | `app/ui/src/features/<nom>/` + commande `app/src-tauri/src/lib.rs` + `ipc/api.ts` | `docs/extending/add-screen.md` |
| Ajouter une étape à la visite guidée | `app/ui/src/features/tour/steps.ts` + un `data-tour` sur l'élément | `docs/extending/add-tour-step.md` |
| Ajouter un terme d'aide `?` / un état vide expliqué | `app/ui/src/help/glossary.ts` (+ `<Help term="…" />` ou `help="…"` sur `Panel`) ; `help/empty.ts` (+ `<Empty kind="…" go={go} />`) | — |
| Changer l'animation | `app/ui/src/ascii/engine.ts` | `docs/extending/ascii.md` |
| Nouveau type partagé avec l'UI | `crates/vk-types` + `just gen-bindings` | — |

## Carte des crates

| Crate | Rôle | Frontière |
|---|---|---|
| `vk-types` | types de domaine purs, contrat `Provider`, `DistillOutput` | aucune IO |
| `vk-config` | profil TOML, validation, migrations, import `kb` | écrit le profil |
| `vk-secrets` | trousseau OS | **seul** accès aux clés |
| `vk-queue` | SQLite : jobs, artefacts, pauses, usage, undo, audit | écrit la base interne |
| `vk-watch` | watchers (notify + debounce + globs) | lecture seule |
| `vk-ingest` | convertisseurs + masquage des secrets | pur |
| `vk-route` | règles déterministes | pur |
| `vk-llm` | fournisseurs HTTP, garde-fou réseau, sélection, prix | **seul** réseau |
| `vk-agents` | agents CLI **comme moteurs LLM**, OCR/whisper, snapshot git (≠ `agent-config/` à la racine) | **seuls** sous-process |
| `vk-plan` | construction des `WritePlan` | pur (lit le coffre) |
| `vk-vault` | jail, écriture atomique, undo | **seule** écriture de coffre |
| `vk-system` | sondes thermique / CPU / batterie + gouverneur de régime pur | lecture seule (OS) |
| `vk-garden` | lint, liens auto, couleurs du graphe | lecture seule |
| `vk-onboarding` | moteur QCM, `CUSTOM_NEEDS.md` | écrit `CUSTOM_NEEDS.md` |
| `vk-plugins` | hôte WASM (wasmi) sans import | sandbox |
| `vk-engine` | orchestrateur, pause, budgets, événements | délègue tout |
| `vk-cli` | binaire `vk` | — |
| `app/src-tauri` | commandes IPC minces, tray, raccourci, notifications | — |
| `app/ui` | React + fond ASCII | CSP stricte, aucun HTML brut |

Chaque crate a son `AGENTS.md` (rôle, API, invariants, extension, tests).

## Avant de rendre la main

- [ ] `just lint` et `just test` verts
- [ ] Ton code fait-il du réseau ? Si oui, il est dans `vk-llm`.
- [ ] Écrit-il dans un coffre ? Si oui, via un `WritePlan` appliqué par `vk-vault`.
- [ ] Manipule-t-il un secret ? Si oui, via `vk-secrets`, jamais logué.
- [ ] Un type partagé a changé ? `just gen-bindings`.
- [ ] Doc mise à jour (`AGENTS.md` du crate, recette `docs/extending/`).
