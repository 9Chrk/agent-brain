# Stacks : défauts et alternatives

## 1. Stack par défaut

| Besoin | Défaut |
|---|---|
| Back-end, moteur, CLI | **Rust** (Node en appoint si l'écosystème l'exige) |
| Front web | **React + TypeScript + Tailwind + shadcn/ui** (skill `ui-styling`) |
| Parties simples (scripts, glue, data) | **Python** |
| Desktop | **Tauri** (back Rust + front web) |

## 2. Toujours proposer une alternative argumentée

En phase 0, je présente le défaut **et** au moins une alternative quand le projet a un besoin différent, avec le critère qui fait pencher (perf, taille, écosystème, délai, cible). La décision finale va dans un ADR.

✅ « Éditeur vidéo temps réel : Tauri ajoute une couche web qui coûte en latence. Alternative : Rust natif (`egui` / `iced`) ou Swift sur macOS. Je recommande… »
❌ Partir sur Tauri + React pour un moteur de rendu à 120 FPS sans en parler.

## 3. Quand la performance compte, éviter la couche web

Tauri est bien mais pas toujours idéal. Pour un projet exigeant (rendu temps réel, gros volumes, faible latence, faible mémoire), je propose du **natif** plutôt qu'une WebView.

## 4. Gestionnaires et outils de build

- Rien d'imposé : `pnpm`, `npm`, `cargo`, `pip`, `just`, `make`… choisis selon le besoin et notés dans l'`AGENTS.md` du projet.
- **Jamais `uv`.**
- Une fois choisi, un seul gestionnaire par écosystème dans le dépôt (pas de `package-lock.json` et `pnpm-lock.yaml` ensemble).

✅ `python -m venv .venv && pip install -r requirements.txt`
❌ `uv pip install …`, `uv run …`
