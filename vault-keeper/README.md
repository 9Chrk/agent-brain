# Vault Keeper

> Nom de code. « Obsidian » est une marque déposée : cette app n'est ni officielle ni affiliée.

App desktop (macOS, Windows, Linux) et CLI `vk` qui **centralisent l'ingestion vers tes coffres Obsidian**, en local d'abord :

- **Glisser-déposer** et **dossiers surveillés** : PDF, Word/LibreOffice, Markdown, HTML, CSV/JSON, exports ChatGPT/Claude (OCR et audio en option).
- **Une IA au choix** : 100 % locale (Ollama, LM Studio, llama.cpp), clé API (Anthropic, OpenAI, Mistral, OpenRouter, tout endpoint compatible OpenAI) ou **ton agent CLI** (Claude Code, Codex, Gemini).
- **Compteur de tokens** et coûts en direct, **budgets**, **pause** globale / par fournisseur / par source (⌘/Ctrl+Shift+P).
- **Rien n'est écrit sans plan** : chaque écriture est un `WritePlan` affiché en diff, accepté, modifié ou rejeté — et **annulable**.
- **Jardinage** : liens automatiques, rapport qualité, couleurs du graphe.
- **Fond ASCII animé** qui reflète l'état réel (dépôt, ingestion, IA, pause).
- **Onboarding par QCM** (≈ 3 min) → un `profile.toml` lisible et partageable pour recréer ton setup.

## Sécurité en une phrase
L'app n'ouvre **aucune connexion** sauf vers les fournisseurs que tu déclares ; tes clés vont au trousseau de l'OS ; les secrets sont masqués avant tout envoi ; les dossiers « secret » ne quittent jamais la machine ; un document piégé ne peut rien écrire hors du coffre. Détails et preuves : [SECURITY.md](SECURITY.md).

## Démarrer
```bash
just setup && just dev        # app
cargo run -p vk-cli -- init   # ou la CLI
```
Installation complète : [INSTALL.md](INSTALL.md). Contribuer / étendre : [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md), [docs/extending/](docs/extending/).

## CLI en bref
```text
vk init                      questionnaire → profil
vk add fichier.pdf           déposer
vk run | vk daemon           traiter la file | watchers en continu
vk review list|show|approve  revue des plans
vk undo <job> | --hours 24   annuler
vk pause [provider:<id>]     pause / vk resume
vk secrets set anthropic     clé au trousseau (saisie masquée)
vk status | audit | doctor   état, journal réseau, diagnostic
```

## Structure
`crates/` cœur Rust (un crate = une responsabilité), `app/` shell Tauri + UI React, `presets/` tout ce qui s'adapte sans coder, `plugins/` exemples WASM, `docs/` architecture, ADR, recettes.

Licence : Apache-2.0.
