# Choisir la stack (décisions A3, F4, H6)

Toujours : une stack proposée **avec ses raisons liées au besoin**, une **alternative** crédible et ce
qu'elle coûte. Si le besoin ne justifie rien de spécial, la stack par défaut s'impose et on le dit.

## Défauts

| Besoin | Stack par défaut | Script |
|---|---|---|
| Back-end, moteur, CLI, service | Rust | `--stack rust` |
| Front web (app, site, dashboard) | React + TypeScript + Tailwind + shadcn/ui | `--stack ts-react` |
| Application desktop | Tauri 2 (Rust + React/TS) | `--stack tauri` |
| Partie simple : script outillé, analyse de données, prototype d'algorithme | Python 3.11+ (pip / venv, **jamais `uv`**) | `--stack python` |

## Quand proposer autre chose

| Signal dans le besoin | Alternative à proposer | Coût à annoncer |
|---|---|---|
| Rendu temps réel, 60 fps, gros volumes affichés (éditeur, visualisation lourde) | Rust natif (`egui`, `iced`, `wgpu`) sans couche web | UI plus longue à soigner, moins de composants prêts |
| Site surtout éditorial, SEO | Astro ou Next.js (SSG) + Tailwind | Moins adapté aux apps très interactives |
| Mobile natif | React Native / Expo, ou Swift/Kotlin si performance native | Deux bases de code si natif |
| Traitement de données / ML | Python côté moteur, Rust pour les chemins critiques via PyO3 | Deux toolchains |
| Back-end très I/O avec écosystème JS imposé | Node + TypeScript (Fastify) | Typage d'exécution plus faible que Rust |

## Gestionnaires (H6)
Rien d'imposé : npm par défaut, pnpm si monorepo ; cargo ; pip + venv ; `just` ou `make` si les commandes se
multiplient. **Pas `uv`.**

## Format de la proposition (à copier)

> **Stack proposée : X.** Pourquoi : (1) … (2) … (3) …
> **Alternative : Y**, préférable si … ; coût : …
> Je pars sur X et je consigne le choix dans l'ADR 0001, sauf avis contraire.
