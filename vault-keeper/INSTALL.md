# Installation

## Utilisateur final
Les installateurs et leurs sommes SHA-256 sont disponibles après publication d'une release. Si aucune release n'est publiée, utiliser le parcours depuis les sources ci-dessous.

1. Télécharger l'installeur de ta plateforme dans les Releases GitHub : `.dmg` (macOS), `.msi` (Windows), `.AppImage` / `.deb` / `.rpm` (Linux). Vérifier le `SHA256SUMS` publié à côté.
2. Lancer l'app → le questionnaire s'ouvre (≈ 3 min) → c'est prêt.
3. Si tu as choisi une API : écran **LLM** → saisir la clé (elle va au trousseau de l'OS), renseigner les identifiants de modèles.
4. Si tu as choisi le local : installer [Ollama](https://ollama.com) et `ollama pull qwen2.5:7b` (ou le modèle indiqué).

> Tant que les binaires ne sont pas signés, macOS demande un clic droit → Ouvrir (Windows : « Informations complémentaires » → Exécuter quand même).

## Mises à jour manuelles
Vault Keeper n'effectue **aucune mise à jour automatique** : les montées de version sont manuelles.
1. Télécharger le nouvel installeur depuis les Releases GitHub et vérifier sa somme dans `SHA256SUMS` (ou recompiler avec `just build` / `just cli`).
2. Installer la nouvelle version par-dessus la précédente : `profile.toml`, la file SQLite, le trousseau de l'OS et les coffres Obsidian sont conservés tels quels.
3. Le champ `app.updates` de `profile.toml` est actuellement **réservé** et ne déclenche ni vérification réseau ni téléchargement automatique.

## Depuis les sources (macOS, Windows, Linux)
Prérequis :
- Rust stable (`rustup`), Node.js 24 LTS (24.15.0 ou plus récent), [`just`](https://github.com/casey/just).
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

`just build` réinstalle les dépendances UI depuis `app/ui/package-lock.json` avant de lancer Tauri, y compris après un `git pull`.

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

## Depuis le pipeline `kb/` de ce dépôt (migration officielle)
```bash
vk import-kb-config ~/.agents/legacy/kb/config.json --dry-run   # profil TOML + avertissements, rien n'est écrit
vk import-kb-config ~/.agents/legacy/kb/config.json             # coffres, dossiers, couleurs, graphe, note_types,
                                                         # règles, Ollama, motifs secrets, seuils de capture
```
Avant de désactiver les jobs launchd de `kb`, vérifier l'ingestion et la restauration sur une copie du coffre.
Pour désactiver les jobs, utiliser `launchctl list | grep obsidian`, puis `launchctl bootout gui/$UID/<label>`.
Avec `git_backup = true`, l'app et `vk daemon` vérifient la sauvegarde Git locale toutes les dix minutes.
Pour retrouver l'envoi distant depuis `kb`, activer aussi `git_push = true` sur les coffres concernés
et planifier explicitement `vk backup`.
Correspondance complète : [`docs/architecture/MIGRATION-KB.md`](docs/architecture/MIGRATION-KB.md).

## Hooks Claude Code et Codex
Les hooks sont de petits scripts shell (aucun Python) qui appellent `vk` :

| Événement | Script | Commande |
|---|---|---|
| `SessionStart` | `agent-config/hooks/vk-session-start.sh` | `vk context --hook` (fiche projet / fichiers de suivi) |
| `PreToolUse` (Claude Code) | `agent-config/hooks/vk-guard.sh` | `vk guard` (code 2 = bloqué) |
| `Stop`, `PreCompact`, `SessionEnd` | `agent-config/hooks/vk-capture.sh [--client codex] <Event>` | `vk capture --hook --event <Event>` (mise en file, quelques ms) |
| `PostToolUse` (`Write\|Edit`, Claude Code) | `agent-config/hooks/post-tool-format.sh` | ruff / prettier (facultatif) |

```bash
sh ../agent-config/hooks/install-vk-hooks.sh                   # vérifie ~/.agents/agent-config/hooks et affiche les gabarits Claude Code et Codex
sh ../agent-config/hooks/install-vk-hooks.sh --client claude   # gabarit Claude Code seul
sh ../agent-config/hooks/install-vk-hooks.sh --client codex    # gabarit Codex seul
```

- **Claude Code** : fusionner `agent-config/hooks/claude-settings.vk.json` dans `~/.claude/settings.json` à la place des entrées `lifecycle.sh` / `guard.py` / `post_tool_format.py`.
- **Codex** : fusionner `agent-config/hooks/codex-hooks.vk.json` dans `~/.codex/hooks.json` (gabarit dédié appelant `vk-session-start.sh` sur `SessionStart` et `vk-capture.sh --client codex Stop` sur `Stop`).

`vk` doit être dans le `PATH` (`just cli`, puis copier `target/release/vk` dans `~/.local/bin`),
ou indiqué par `VK_BIN`. Les jobs de capture sont traités par l'app ou `vk daemon` ; sans eux,
`VK_CAPTURE_RUN=1` fait lancer `vk run` en arrière-plan par le hook. Les agents lancés par
Vault Keeper portent `VK_CHILD=1` : leurs propres hooks ne relancent pas de capture.

**Diagnostic local (non bloquant)** : `vk-capture.sh` sort toujours avec le code `0` afin de ne
jamais bloquer le client hôte. En cas d'anomalie (par ex. `status=binary_missing`), il écrit une
ligne structurée sans contenu de conversation dans
`${VK_HOME:-${XDG_STATE_HOME:-~/.local/state}/vault-keeper}/hook-diagnostics.log` (borné à
200 lignes ; surchargeable via `VK_HOOK_LOG`).
