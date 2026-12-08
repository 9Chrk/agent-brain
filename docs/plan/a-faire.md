# À faire — agent-brain

## Consignes pour les agents cloud

Objectif de cette vague : rendre **agent-brain + Synapse** 100 % autonomes, forkables sans friction par un nouvel utilisateur (aucun fichier de config à éditer à la main, aucune compilation Rust requise), avec mises à jour fluides et mémoire réellement exploitable.

**Règles strictes avant de coder** :
1. **Une tâche = une branche dédiée (`feat/t-NNN-...` ou `fix/t-NNN-...`) = une PR.** Ne jamais commiter ni pousser sur `main`.
2. **Zéro attribution IA** dans les commits, PRs et fichiers (pas de `Co-Authored-By`, pas de signature d’agent). Commits en français (`type(portée): message`).
3. **POSIX sh strict** : aucun bashisme, aucun Python ajouté dans `brain`, `lib/brain/`, `hooks/` ou `install.sh`. `jq` reste facultatif.
4. **Rien d’écrasé** : ne jamais remplacer silencieusement un fichier non géré par `brain` sans `--force`.
5. **Respecter les dépendances** : ne prendre une tâche `à faire` que si ses dépendances sont dans `fait.md` (pour les dépendances inter-dépôts vers `Synapse`, vérifier que la tâche indiquée est mergée sur `9Chrk/synapse` ou préparer un fallback propre).
6. **Vérifications obligatoires avant d’ouvrir la PR** (toutes doivent être vertes) :
   ```sh
   for f in brain lib/brain/*.sh install.sh hooks/*.sh tests/*.sh; do sh -n "$f"; done
   for f in hooks/*.json .skill-lock.json; do jq empty "$f"; done
   sh tests/smoke.sh
   sh hooks/tests/run.sh
   sh scripts/skills-audit.sh
   ```
7. **Suivi** : à l’ouverture de la PR, mettre à jour `docs/plan/a-faire.md` (statut `en revue`) ; une fois mergée, déplacer la tâche dans `docs/plan/fait.md` et ajouter une entrée dans `docs/plan/progression.md`.

```mermaid
flowchart LR
    subgraph V1["Vague 1 · Fork Zéro Friction & Autonomie (V1)"]
        T007["T-007 · Fork interactif (brain.conf)"]
        T008["T-008 · brain upgrade (upstream)"]
        T009["T-009 · brain doctor + prérequis"]
        T010["T-010 · sy précompilé sans Rust"]
        T012["T-012 · Zéro fuite perso"]
        T014["T-014 · Audit & robustesse hooks"]
        T019["T-019 · Préréglages setup rapide"]
    end
    subgraph V2["Vague 2 · Mémoire Native, Multi-clients & Projets (V2)"]
        T011["T-011 · MCP natif sy mcp (Synapse T-006)"]
        T015["T-015 · Multi-clients (Gemini, Cursor…)"]
        T017["T-017 · brain skills (audit/pin/check)"]
        T018["T-018 · brain project (check/exempt/skip)"]
        T020["T-020 · brain stats (santé hooks locale)"]
    end
    subgraph V3["Vague 3 · Multi-OS, Sécurité & Livraison V3"]
        T016["T-016 · Compatibilité Windows & CI 3 OS"]
        T021["T-021 · Durcissement & tests adversariaux"]
        T013["T-013 · install.sh + Guide 5 min"]
        T022["T-022 · Démo visuelle, Audit final & Tag"]
        T016 --> T022
        T021 --> T022
        T013 --> T022
    end
    T007 --> T013
    T008 --> T013
    T009 --> T013
    T010 --> T013
    T011 --> T013
    T012 --> T013
    T014 --> T021
    T019 --> T013
```

---

## En cours

<!-- Aucune tâche en cours. -->

---

## À faire

### T-010 · Téléchargement & mise à jour de `sy` sans compiler Rust (mode release binaire)
- statut : à faire
- propriétaire : —
- dépend de : Synapse T-001 (pour que le binaire release `sy` contienne `presets/` embarqués)
- phase : 6
- critère de fin : `brain install-sy` et `brain update` (mode release) téléchargent `sy` depuis les Releases GitHub, vérifient obligatoirement `SHA256SUMS`, n’écrasent jamais un `sy` géré par l’app desktop Synapse, et installent atomiquement dans `~/.local/bin/sy` ; tests offline (serveur/fichiers locaux mockés via `SYNAPSE_RELEASE_BASE_URL`) verts dans `tests/smoke.sh`
- notes : résout le constat C-004 ; aucune exigence de Rust/Cargo pour un utilisateur final

**Plan d’implémentation** :
1. **Détection de l’app desktop Synapse** (`lib/brain/update.sh`, `lib/brain/wiring.sh`) :
   - Ajouter une fonction `sy_managed_by_app()` qui vérifie si `sy` (ou le lien `~/.local/bin/sy`) pointe dans `/Applications/Synapse.app/` ou `~/Applications/Synapse.app/` (ou si le binaire sidecar de l’app existe).
   - Dans `sy_present()` et `hooks/sy-session-start.sh` / `hooks/sy-capture.sh` / `hooks/sy-guard.sh`, chercher aussi `/Applications/Synapse.app/Contents/MacOS/sy` et `~/Applications/Synapse.app/Contents/MacOS/sy` en plus du `PATH` et `~/.local/bin/sy`.
   - Si `sy` est géré par l’app desktop, `update_synapse` ne touche à rien et note simplement : *« géré par l’application Synapse »*.
2. **Profil (`lib/brain/profile.sh`)** :
   - Ajouter `SYNAPSE_CHANNEL='auto'` (`auto` | `release` | `source` | `off`).
   - En `auto` : si `SYNAPSE_SRC` est renseigné → comportement actuel (`git pull` + `cargo build`) ; sinon si `sy_managed_by_app` → laisser l’app gérer ; sinon si `HOOKS` contient `synapse` → mode `release`.
3. **Téléchargement vérifié (`lib/brain/update.sh`)** :
   - Ajouter `brain install-sy` (et l’appeler depuis `update_synapse` en mode `release`).
   - Résoudre la plateforme : `Darwin` → `sy-macos-universal.tar.gz`, `Linux` (`x86_64`) → `sy-linux-x86_64.tar.gz` (message explicite pour architectures non publiées).
   - Télécharger l’archive + `SHA256SUMS` depuis `${SYNAPSE_RELEASE_BASE_URL:-https://github.com/9Chrk/synapse/releases/latest/download}` (avec `curl -fsSL` ou `wget -qO-`, timeout 30s).
   - **Vérification SHA-256 obligatoire** (`shasum -a 256` ou `sha256sum`) : si la somme ne correspond pas, supprimer le fichier temporaire, journaliser l’erreur et abandonner sans rien remplacer.
   - Comparer la version (`sy --version` ou tag stocké dans `$UP_STATE/synapse-release-tag`) pour ne télécharger que lors d’une nouvelle version.
   - Extraction dans un `mktemp -d`, puis installation atomique `cp ... "$dest.new" && chmod +x "$dest.new" && mv -f "$dest.new" "$dest"`.
4. **Tests sans réseau (`tests/smoke.sh`)** : tester avec `SYNAPSE_RELEASE_BASE_URL="file://$TMPDIR/fake-release"` : cas nominal (checksum valide → `sy` installé et exécutable), cas checksum corrompu (rejeté, binaire existant intact), cas `sy` géré par `.app` (non écrasé).

---

### T-011 · Basculer le câblage MCP vers `sy mcp` natif (avec fallback `mcp-obsidian`)
- statut : à faire
- propriétaire : —
- dépend de : Synapse T-006 (`sy mcp`)
- phase : 6
- critère de fin : `brain apply` branche le serveur MCP natif `synapse` (`sy mcp`) dans Claude Code et Codex dès que `sy` supporte `mcp`, garde le fallback `npx -y mcp-obsidian` quand `sy` est absent, met à jour la charte et `rules/obsidian.md`, et `tests/smoke.sh` valide les deux modes
- notes : élimine la dépendance à Node.js/`npx`, apporte la recherche FTS5/hybride et sécurise les écritures via `WritePlan`

**Plan d’implémentation** :
1. **Détection** (`lib/brain/wiring.sh`) : fonction `sy_supports_mcp()` qui trouve le binaire `sy` et teste `"$sy_bin" mcp --help >/dev/null 2>&1`.
2. **Câblage MCP** (`lib/brain/wiring.sh`) :
   - Dans `setup_mcp()` :
     - Si `sy_supports_mcp` est vrai (et `MCP=yes`) : enregistrer un serveur MCP unique `synapse` (`claude mcp add -s user synapse -- <sy_bin> mcp`, et `[mcp_servers.synapse]` dans `~/.codex/config.toml` avec `command = "<sy_bin>"` et `args = ["mcp"]`). Ne plus exiger `npx` ni afficher d’avertissement Node.js !
     - Si d’anciens serveurs `obsidian` / `personal-vault` (`npx -y mcp-obsidian`) posés par `brain` existent encore lors de la migration, proposer/nettoyer proprement ou documenter la transition sans supprimer de serveur perso inconnu.
     - Si `sy` est absent ou trop ancien : conserver le fallback actuel `mcp-obsidian` avec un indice clair.
   - Dans `setup_screen` (écran 11 dans `lib/brain/commands.sh`), adapter le libellé : proposer le MCP natif `synapse` quand `sy` est présent (zéro Node requis), sinon `mcp-obsidian`.
3. **Charte et règles** (`charter/40-obsidian.md`, `charter/60-synapse.md`, `rules/obsidian.md`) :
   - Indiquer aux agents d’utiliser en priorité les outils MCP `synapse` (`search_memory`, `get_project_context`, `read_note`, `propose_note`) plutôt que l’écriture brute de fichiers ou `mcp-obsidian`.
   - Rappeler que `propose_note` passe par `WritePlan` / `sy-vault` (masquage secrets + undo).
4. **Tests** (`tests/smoke.sh`) : simuler un faux binaire `sy` répondant à `mcp --help` → vérifier l’ajout de `[mcp_servers.synapse]` pour Codex et l’appel `claude mcp add` mocké ; tester ensuite sans `sy` → vérifier le fallback `mcp-obsidian`.

---

### T-013 · `install.sh` fork-aware (sans `--depth 1`) + guide unifié « Démarrer en 5 minutes »
- statut : à faire
- propriétaire : —
- dépend de : T-007, T-008, T-009, T-010, T-011, T-012, T-014
- phase : 7
- critère de fin : `install.sh` clone avec historique complet (pas `--depth 1`), accepte `--repo <url>`, le guide `docs/demarrage-rapide.md` décrit le parcours complet ami (`agent-brain` + Synapse) de bout en bout, `README.md` et `CHANGELOG.md` sont à jour, et toute la suite de tests est verte
- notes : dernière étape de livraison côté `agent-brain`

**Plan d’implémentation** :
1. **`install.sh`** :
   - Retirer `--depth 1` de `git clone` (cf. C-003) pour que `brain upgrade` (`git merge upstream/main`) fonctionne immédiatement.
   - Supporter `--repo <url>` (en plus de `AGENT_BRAIN_REPO`) et transmettre les autres options à `brain setup`.
   - Vérifier la syntaxe POSIX sh et `shellcheck`.
2. **Guide unifié `docs/demarrage-rapide.md`** :
   - Rédiger un guide court, étape par étape, en français, aligné sur le parcours complet :
     1. Forker `agent-brain` et lancer `git clone ... ~/.agents && ~/.agents/brain setup` (incluant personnalisation `brain.conf`).
     2. Installer l’app Synapse (pré-remplie depuis `agent-brain`), activer le lancement au démarrage et cliquer sur « Installer la CLI `sy` ».
     3. Lancer une session Claude Code / Codex et vérifier `brain status` + `brain doctor` + `sy doctor`.
     4. Comprendre les mises à jour automatiques (1 clic sur Synapse, `brain update` auto sur son fork, `brain upgrade` pour tirer l’upstream).
     5. Ajouter une deuxième machine (multi-machines).
3. **Mise à jour documentation** :
   - Mettre en avant `docs/demarrage-rapide.md` en tête du `README.md`, documenter `brain upgrade`, `brain doctor`, `brain install-sy` et `sy mcp`.
   - Mettre à jour `CHANGELOG.md` et cocher les critères de `docs/plan/phases.md`.

---

## Vague 2 — Multi-clients, Gestion des skills, Projets & Observabilité (V2)

### T-016 · Compatibilité Windows complète (Git Bash / WSL) & matrice CI 3 OS
- statut : à faire
- propriétaire : —
- dépend de : T-014
- phase : 6
- critère de fin : `brain` fonctionne sur Windows (Git Bash et WSL) y compris lorsque les symlinks NTFS ne sont pas activés (repli propre en copie gérée avec marqueur `.brain-managed` sans jamais écraser un fichier utilisateur) ; `.gitattributes` garantit des fins de ligne `LF` sur tous les scripts `.sh` ; la CI GitHub exécute `smoke.sh` et `hooks/tests/run.sh` sur `ubuntu-latest` et `macos-latest` (plus vérification Git Bash sur `windows-latest`)
- notes : évite toute mauvaise surprise si un ami travaille sur PC Windows

**Plan d’implémentation** :
1. **Fins de ligne & portabilité (`.gitattributes`, `lib/brain/steps.sh`)** :
   - Déclarer `*.sh text eol=lf` et `brain text eol=lf` dans `.gitattributes`.
   - Dans `lib/brain/steps.sh` (`link` / `owned`), détecter si `ln -s` échoue faute de privilèges Windows (MSYS/Git Bash) et basculer proprement sur une copie suivie par un fichier manifeste `$UP_STATE/managed-copies` (avec vérification de hash avant écrasement ou `uninstall`).
   - Détecter `sy.exe` en plus de `sy` dans `ab_find_sy()` et `sy_present()`.
2. **Matrice CI (`.github/workflows/ci.yml` et `hooks-tests.yml`)** :
   - Passer la CI sur `strategy.matrix.os: [ubuntu-latest, macos-latest]` (vérifie les différences BSD `sed`/`find`/`mktemp` vs GNU !) et ajouter un job Windows Git Bash vérifiant `sh -n` et un `brain setup --yes --dry-run`.
3. **Tests** : ajouter un cas dans `tests/smoke.sh` vérifiant la portabilité BSD/GNU (pas d’options GNU-only comme `sed -i` sans backup ou `readlink -f`).

---

### T-019 · Préréglages de profil au 1er lancement & bascule rapide (`brain profile`)
- statut : à faire
- propriétaire : —
- dépend de : T-007
- phase : 6
- critère de fin : `profiles/` fournit 3 profils validés (`minimal.conf`, `dev-complet.conf`, `complet.conf`) ; le premier lancement de `brain setup` propose un écran de choix rapide (Découverte / Dev complet / Tout inclus / Sur mesure) qui pré-remplit tous les écrans suivants ; `brain profile list|show|use <nom>` permet de consulter ou basculer de profil ; couvert par `tests/smoke.sh`
- notes : permet à un ami pressé de finir le setup en 30 secondes tout en pouvant tout affiner

**Plan d’implémentation** :
1. **Profils (`profiles/`)** :
   - Maintenir `profiles/minimal.conf`, créer `profiles/dev-complet.conf` (méthode complète + `AgentVault` + Synapse + packs dev/qualité/git + hooks guards/format), mettre à jour `profiles/complet.conf` (sans aucune mention `ULBVault` !).
2. **Écran préréglage dans `brain setup` (`lib/brain/commands.sh`)** :
   - Au premier lancement (ou si demandé), écran 0 : choisir un point de départ (`dev-complet` recommandé, `minimal`, `complet`, `custom`). Les écrans suivants gardent le pré-remplissage modifiable au clavier.
3. **Sous-commande `brain profile`** (`lib/brain/profile.sh` / `commands.sh`) :
   - `brain profile show` affiche le profil actif proprement ; `brain profile list` liste `profiles/*.conf`.
4. **Tests (`tests/smoke.sh`)** : vérifier que chaque fichier de `profiles/*.conf` passe `brain apply --profile <f> --dry-run` sans erreur ni avertissement inattendu.

---

### T-020 · Observabilité locale des hooks (`brain stats`, 100 % local, zéro contenu)
- statut : à faire
- propriétaire : —
- dépend de : T-014
- phase : 6
- critère de fin : `brain stats` lit uniquement les compteurs locaux (aucun contenu de code, prompt ou conversation jamais stocké), affiche sur les 30 derniers jours les blocages sécurité, les avertissements les plus fréquents par hook (pour ajuster `hooks.conf`), l’usage des sous-agents et le taux de succès des captures Synapse ; couvert par `tests/smoke.sh` et `hooks/tests/run.sh`
- notes : permet d’identifier immédiatement un hook trop bavard ou un garde-fou qui sauve la mise

**Plan d’implémentation** :
1. **Compteurs minimalistes (`hooks/lib/common.sh`)** :
   - Écrire une ligne compacte sans aucun contenu (`YYYY-MM-DD hook=<nom> result=<allow|warn|block>`) dans `${AB_STATE}/hooks-metrics.log` (rotatif, borné à 2 000 lignes max, désactivable via `AGENT_BRAIN_NO_METRICS=1`).
2. **Commande `brain stats`** (`lib/brain/commands.sh` ou module dédié) :
   - Agrège en pur `awk` POSIX : top hooks bloquants, top hooks avertisseurs, nombre d’appels sous-agents (`subagent-log`), et résumé de `~/.local/state/synapse/hook-diagnostics.log` (captures `queued` / `skipped` / erreurs).
   - Affiche un conseil concret si un hook a un taux élevé d’avertissements (ex. où ajuster son seuil dans `~/.config/agent-brain/hooks.conf`).
3. **Tests** : vérifier que `hooks-metrics.log` ne contient jamais le texte d’un secret ni d’un fichier édité, et que `brain stats` fonctionne même avec des journaux absents ou vides.

---

## Vague 3 — Durcissement de sécurité, Tests adversariaux & Finition V3

### T-021 · Durcissement & suite de tests adversariaux sur tous les hooks (+ budget < 150 ms)
- statut : à faire
- propriétaire : —
- dépend de : T-014, T-018
- phase : 6
- critère de fin : `hooks/tests/adversarial.sh` (lancé par `hooks/tests/run.sh`) valide chaque hook contre les chemins hostiles (espaces, apostrophes, `--flag`, Unicode), tentatives de contournement de `self-protect.sh` / `git-guard.sh` / `secret-guard.sh`, et faux positifs sur fichiers de test/lockfiles ; chaque hook critique respecte le budget de latence < 150 ms ; `shellcheck` strict 100 % vert
- notes : garantit zéro faille d’injection shell et zéro ralentissement ressenti dans Claude Code / Codex

**Plan d’implémentation** :
1. **Audit de tous les scripts `hooks/*.sh`** :
   - Vérifier chaque expansion de variable (`"$var"`), utilisation systématique de `--` devant les chemins passés à `grep`/`sed`/`git`/`rm`/`mv`, et absence de `eval` sur des entrées externes.
   - Vérifier que les fichiers lock (`Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `uv.lock`) et dossiers générés (`dist/`, `target/`, `build/`) sont bien ignorés par `size-guard.sh`, `token-guard.sh` et `arch-guard.sh` (zéro faux positif !).
2. **Suite adversariale (`hooks/tests/adversarial.sh`)** :
   - Tester les tentatives de contournement de `self-protect.sh` (chemins relatifs `./.agent-brain/skip`, symlinks, `sed -i` sur `~/.agents/hooks/`, `brain project skip`).
   - Tester les tentatives de contournement de `git-guard.sh` (`git push -f`, `--force-with-lease` sur `main`, `Co-Authored-By` avec variations de casse, commit sur `main` via `git -C`).
   - Tester les noms de fichiers avec espaces, guillemets simples/doubles et préfixe `-`.
   - Ajouter un contrôle de temps d’exécution sur `git-guard.sh`, `secret-guard.sh` et `self-protect.sh` (< 150 ms par appel).

---

### T-022 · Finition V1/V3 : démo visuelle du terminal, audit global & livraison taguée
- statut : à faire
- propriétaire : —
- dépend de : T-013, T-015, T-016, T-017, T-018, T-019, T-020, T-021
- phase : 7
- critère de fin : `README.md` respecte 100 % de `rules/readme.md` (y compris démo visuelle propre de `brain setup` / `brain status` / `brain doctor`), tous les liens internes et ancres sont valides, `CHANGELOG.md` et `docs/plan/phases.md` sont complets, et toute la CI (`ci.yml`, `hooks-tests.yml`, `skills-audit.yml`) est verte sur Ubuntu et macOS pour taguer la release `v1.0.0`
- notes : dernière étape de livraison finale d’`agent-brain`

**Plan d’implémentation** :
1. **Démo visuelle & audit README** :
   - Ajouter une capture / sortie terminal réaliste et propre de `brain setup`, `brain doctor` et `brain status` dans `README.md` (aucune donnée personnelle).
   - Vérifier la cohérence entre `brain --help`, `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `docs/demarrage-rapide.md` et `CHANGELOG.md`.
2. **Audit final complet** :
   - Exécuter l’ensemble des vérifications locales (`sh -n`, `jq empty`, `tests/smoke.sh`, `hooks/tests/run.sh` avec `shellcheck`, `scripts/skills-audit.sh`) et cocher tous les critères de `docs/plan/phases.md`.
