# Installation

## Utilisateur final
1. Télécharger l'installeur de ta plateforme dans les Releases GitHub : `.dmg` (macOS), `.msi` (Windows), `.AppImage` / `.deb` / `.rpm` (Linux). Vérifier le `SHA256SUMS` publié à côté.
2. Lancer l'app → le questionnaire s'ouvre (≈ 3 min) → c'est prêt.
3. Si tu as choisi une API : écran **LLM** → saisir la clé (elle va au trousseau de l'OS), renseigner les identifiants de modèles.
4. Si tu as choisi le local : installer [Ollama](https://ollama.com) et `ollama pull qwen2.5:7b` (ou le modèle indiqué).

> Tant que les binaires ne sont pas signés, macOS demande un clic droit → Ouvrir (Windows : « Informations complémentaires » → Exécuter quand même).

## Depuis les sources (macOS, Windows, Linux)
Prérequis :
- Rust stable (`rustup`), Node.js ≥ 20, [`just`](https://github.com/casey/just).
- macOS : Xcode Command Line Tools.
- Windows : Visual Studio Build Tools (C++), WebView2 (déjà présent sur Windows 11).
- Linux (Debian/Ubuntu) : `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev build-essential libdbus-1-dev`.

```bash
git clone https://github.com/9Chrk/agent-brain && cd agent-brain/vault-keeper
just setup     # vérifie cargo/rustup/node/npm (+ Xcode CLT sur macOS), installe les dépendances UI
just dev       # app en mode dev
just test      # Rust + UI + tests de sécurité + test « zéro réseau »
just build     # installeur pour l'OS courant (target/release/bundle/)
just cli       # binaire headless target/release/vk
```

## Mode headless / serveur
```bash
vk init                         # ou: vk init --answers reponses.json
vk daemon                       # watchers + worker (service launchd / systemd)
```
Exemple systemd (`~/.config/systemd/user/vault-keeper.service`) :
```ini
[Service]
ExecStart=%h/.cargo/bin/vk daemon
Restart=on-failure
[Install]
WantedBy=default.target
```

## Où sont mes données ?
Hors des coffres (pour ne pas polluer la synchro Obsidian), dossiers standard de l'OS :
- macOS : `~/Library/Application Support/org.vault-keeper.Vault-Keeper/` (config + données)
- Linux : `~/.config/vault-keeper/` et `~/.local/share/vault-keeper/`
- Windows : `%APPDATA%\vault-keeper\Vault Keeper\`
`VK_HOME=/un/dossier` force un emplacement unique (mode portable). `vk doctor` affiche les chemins.

## Recréer un setup sur une autre machine
```bash
vk profile export mon-setup.toml          # sans aucun secret
# … sur la nouvelle machine
vk profile import mon-setup.toml && vk secrets set <fournisseur>
```
Les presets personnalisés vivent dans `<config>/presets/` : les copier aussi.

## Depuis le pipeline `kb/` de ce dépôt
```bash
vk import-kb-config ../kb/config.json   # coffres, dossiers, couleurs, règles, Ollama, motifs secrets
```
Les hooks Claude Code de `kb` peuvent déposer un récap via `vk text --title "Récap" < transcript.md`.
