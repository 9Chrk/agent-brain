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
    T007["T-007 · Fork interactif (brain.conf)"] --> T013["T-013 · install.sh + Guide 5 min"]
    T008["T-008 · brain upgrade (upstream)"] --> T013
    T009["T-009 · brain doctor + prérequis"] --> T013
    T010["T-010 · sy précompilé sans Rust"] --> T013
    T012["T-012 · Zéro fuite perso"] --> T013
    T014["T-014 · Audit & robustesse hooks"] --> T013
    T011["T-011 · MCP natif sy mcp (dépend Synapse T-006)"] --> T013
```

---

## En cours

<!-- Aucune tâche en cours. -->

---

## À faire

### T-007 · Écran d’appropriation du fork dans `brain setup` (`brain.conf` interactif)
- statut : à faire
- propriétaire : —
- dépend de : —
- phase : 6
- critère de fin : `brain setup` détecte un fork (ou des valeurs par défaut `9Chrk`/`Jawad` hors dépôt d’origine), propose un écran pour éditer `brain.conf` sans ouvrir d’éditeur, conserve `9chrk-` dans `HOUSE_SKILL_PREFIXES`, n’écrase rien en `--dry-run`, et `tests/smoke.sh` couvre le parcours complet
- notes : évite qu’un ami garde `GITHUB_USER="9Chrk"` et `EXEMPT_PATHS="*/ULB/*"` après son fork

**Plan d’implémentation** :
1. **Détection** (`lib/brain/profile.sh`) : ajouter une fonction `is_fork_unconfigured()` qui retourne vrai si :
   - `git -C "$AGENTS_HOME" remote get-url origin` ne contient pas `9Chrk/agent-brain` (ou si la variable de test `BRAIN_FORCE_FORK_SCREEN=1` est posée), **et**
   - `brain.conf` contient encore `GITHUB_USER="9Chrk"` ou `AUTHOR_NAME="Jawad"`.
2. **Écran dédié** (`lib/brain/commands.sh`) : insérer un écran conditionnel (`SHOWN=0` si non applicable) au début de `setup_screen` (après `first_run_intro`) demandant :
   - `GITHUB_USER` (pré-rempli depuis l’URL `origin` si c’est un dépôt GitHub `github.com/<user>/...` !),
   - `AUTHOR_NAME` (pré-rempli depuis `git config user.name`),
   - `NEW_SKILL_PREFIX` (ex. `<user_minuscule>-`, vide = garder `9chrk-`),
   - `EXEMPT_PATHS` (par défaut vide ou `*/cours/*:*/tp-*`, jamais `*/ULB/*` sur un fork).
3. **Écriture sûre** (`lib/brain/steps.sh`) : fonction `write_brain_conf()` qui écrit `brain.conf` proprement (commentaires préservés, guillemets sûrs) en garantissant que `HOUSE_SKILL_PREFIXES` garde toujours `9chrk-` + le nouveau préfixe (pour ne jamais casser `scripts/skills-audit.sh`). Respecter `DRY=1`.
4. **Commit optionnel** : proposer (oui/non, défaut non en `--yes`) un commit local `chore: personnalise brain.conf pour <GITHUB_USER>` sur la branche courante afin que la synchro multi-machines propage le fichier dès le premier `git push`.
5. **Tests** : ajouter un scénario dans `tests/smoke.sh` simulant un fork (remote `origin` factice `https://github.com/alex/agent-brain.git`) qui vérifie que `brain.conf` est mis à jour, que `HOUSE_SKILL_PREFIXES` contient `9chrk- alex-` et que `scripts/skills-audit.sh` reste vert.

---

### T-008 · Protéger les personnalisations d’un fork et ajouter `brain upgrade` (synchro upstream)
- statut : à faire
- propriétaire : —
- dépend de : —
- phase : 6
- critère de fin : `.gitattributes` protège `brain.conf` ; `brain upgrade` récupère et fusionne `upstream/main` proprement puis relance `brain apply` ; `brain update` signale (sans jamais fusionner seul) les nouveaux commits disponibles sur `upstream` ; tests dans `tests/smoke.sh` avec deux dépôts bare locaux (`origin` + `upstream`) verts
- notes : lié au constat C-003 ; ne jamais fusionner `upstream` automatiquement sans action de l’utilisateur

**Plan d’implémentation** :
1. **Protection contre les conflits de merge** :
   - Ajouter `brain.conf merge=ours` dans `.gitattributes`.
   - Dans `lib/brain/steps.sh` (lors de `brain apply` / `brain setup`), configurer localement dans le dépôt `~/.agents` : `git -C "$AGENTS_HOME" config merge.ours.driver true` (respecter `DRY=1` et vérifier que `$AGENTS_HOME` est bien un dépôt git).
2. **Nouvelle commande `brain upgrade`** (`brain`, `lib/brain/update.sh`, `lib/brain/commands.sh`) :
   - Vérifie `repo_ready "$AGENTS_HOME"` (sur `main` et arbre propre, sinon erreur explicite).
   - Vérifie si le remote `upstream` existe ; sinon, si `origin` n’est pas `9Chrk/agent-brain`, propose/ajoute `upstream` = `${AGENT_BRAIN_UPSTREAM:-https://github.com/9Chrk/agent-brain.git}`.
   - Si le clone est superficiel (`git rev-parse --is-shallow-repository` = `true`), lance `git fetch --unshallow` avant le merge (cf. C-003).
   - Lance `git fetch upstream main`, affiche le résumé des commits entrants (`git log --oneline HEAD..upstream/main`). S’il n’y en a aucun, s’arrête proprement.
   - Supporte `--dry-run` (affiche les commits sans fusionner).
   - Sinon exécute `git merge --no-edit upstream/main` ; en cas de conflit, laisse des instructions claires (`git merge --abort` ou résoudre puis `brain apply`) et sort en erreur.
   - Si le merge réussit, relance `sh "$AGENTS_HOME/brain" apply --profile "$PROFILE"` et rappelle à l’utilisateur de faire `git -C ~/.agents push` pour propager à ses autres machines.
3. **Notification douce dans `brain update`** (`lib/brain/update.sh`) :
   - Dans `update_brain()`, si le remote `upstream` existe et que `AUTO_UPDATE != off`, faire un `GIT_TERMINAL_PROMPT=0 git -C "$AGENTS_HOME" fetch upstream main --quiet` (avec garde-fou timeout si disponible).
   - Compter `git rev-list --count HEAD..upstream/main`. Si > 0 et différent du dernier SHA déjà notifié (`$UP_STATE/upstream-notified`), écrire une seule note dans `UP_NOTE` : `agent-brain : N amélioration(s) disponible(s) sur upstream — lance ~/.agents/brain upgrade`.
4. **Tests** (`tests/smoke.sh`) : créer deux bare repos locaux (`upstream.git` et `origin.git`), modifier `brain.conf` sur le fork, pousser un commit sur `upstream.git`, vérifier que `brain update` écrit la note sans fusionner, puis que `brain upgrade` fusionne sans conflit sur `brain.conf` et réapplique la charte.

---

### T-009 · Commande `brain doctor` et vérification guidée des prérequis
- statut : à faire
- propriétaire : —
- dépend de : —
- phase : 6
- critère de fin : `brain doctor` affiche l’état complet des prérequis (OS détecté, `git`, `jq`, `claude`, `codex`, `sy`, `npx`/Node, formateurs, `shellcheck`, santé des liens et hooks) avec les commandes d’installation adaptées ; `brain setup` affiche un avertissement clair dès le début si `jq` est absent ; couvert par `tests/smoke.sh` et `shellcheck`
- notes : réduit fortement la friction des installations partielles (notamment sans `jq`)

**Plan d’implémentation** :
1. **Détection de gestionnaire de paquets** (`lib/brain/ui.sh` ou `lib/brain/commands.sh`) : détecter `brew`, `apt-get`, `dnf`, `pacman`, `winget` pour proposer la commande exacte d’installation (ex. `brew install jq` sur macOS, `sudo apt install jq` sur Debian/Ubuntu).
2. **Commande `brain doctor`** (`brain`, `lib/brain/commands.sh`) :
   - Vérifie : `git` (obligatoire), `jq` (requis pour fusionner les hooks), clients cochés (`claude`, `codex`), `sy` (chemin résolu + version + présence dans le PATH), `agent-browser` si pack `web` actif, formateurs (`ruff`, `prettier`, `rustfmt`, `shfmt`) si groupe `format` actif, santé des symlinks (`CLAUDE.md`, `AGENTS.md`, `skills`), validité JSON de `~/.claude/settings.json` et `~/.codex/hooks.json`, état de `~/.local/state/synapse/hook-diagnostics.log` (signale les erreurs récentes si présentes).
   - Sort avec code `0` si tout critique est OK, `1` si un prérequis critique manque (`git`, JSON corrompu, ou hooks actifs sans `jq`).
3. **Intégration dans `brain setup`** : avant de lancer les 7 étapes (sauf `--yes`), si `jq` est absent, afficher une alerte visible expliquant que les hooks ne pourront pas être branchés automatiquement tant que `jq` n’est pas installé, avec la commande d’installation prête à copier.
4. **Documentation & tests** : ajouter `brain doctor` dans `--help`, `README.md`, et tester dans `tests/smoke.sh` (avec et sans `jq` dans un `PATH` restreint).

---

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

### T-012 · Nettoyage complet des références personnelles restantes (skills, gabarits, docs)
- statut : à faire
- propriétaire : —
- dépend de : —
- phase : 6
- critère de fin : plus aucune mention personnelle (`Jawad`, `ULB`, `ULBVault`, `Arkanoid`, `ULB-StudyShare`, `LIC Booking`) hors `brain.conf`, `LICENSE`, `CHANGELOG.md` et `docs/plan/` ; un contrôle automatique dans `scripts/skills-audit.sh` empêche les régressions ; tous les tests verts
- notes : résout le constat C-005 ; conserver le préfixe `9chrk-` sur les skills d’origine (contrat de `brain.conf`)

**Plan d’implémentation** :
1. **Skills à nettoyer** :
   - `skills/9chrk-project-bootstrap/SKILL.md` : remplacer « Cours ULB » par « Projet académique / de cours » et `--author "Jawad"` par `--author "<ton-nom>"` (ou mentionner `brain.conf`).
   - `skills/9chrk-readme-writer/references/structure.md` et `skills/9chrk-readme-writer/scripts/readme.py` : remplacer les références `9Chrk/Arkanoid` / `9Chrk/ULB-StudyShare` par « le README d’agent-brain » / « un dépôt de référence du profil ».
   - `skills/9chrk-motion-design/` (`SKILL.md`, `references/*.md`, `assets/template/audio/mixdown.py`, `assets/template/audio/score.py`) : remplacer « Jawad », « Mac de Jawad », « LIC Booking » par des formulations neutres (« l’utilisateur », « le poste de montage », « une app de démonstration »).
2. **Gabarits et docs** :
   - `templates/README.md.template` : supprimer `(réf. : Arkanoid, ULB-StudyShare, agent-brain)` → `(réf. : agent-brain)`.
   - `README.md` : remplacer `EXTRA_VAULTS='ULBVault'` par `EXTRA_VAULTS='CoursVault'`.
   - `rules/obsidian.md` et `charter/60-synapse.md` : vérifier que les références à Synapse restent neutres (`9Chrk/synapse` est légitime comme URL du projet upstream, ne pas casser le lien).
3. **Garde-fou anti-régression** :
   - Ajouter un contrôle dans `scripts/skills-audit.sh` qui vérifie qu’aucune skill ne contient `Jawad`, `ULBVault`, `LIC Booking` ou de chemin `/Users/<nom>/` (hors `9chrk-` en tant que préfixe de skill).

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

### T-014 · Audit & robustesse des hooks multi-plateformes (`sy-session-start`, `sy-capture`, `sy-guard`)
- statut : à faire
- propriétaire : —
- dépend de : —
- phase : 6
- critère de fin : tous les hooks Synapse (`sy-session-start.sh`, `sy-capture.sh`, `sy-guard.sh`) partagent la même résolution robuste du binaire `sy` (incluant le bundle `.app` macOS et Windows/WSL), ne bloquent jamais le démarrage de session même sans réseau, gèrent proprement un `update-note` volumineux ou concurrent, et `sh hooks/tests/run.sh` (avec `shellcheck`) est vert
- notes : garantit une expérience sans accroc sur macOS, Linux et Git Bash / WSL

**Plan d’implémentation** :
1. **Résolution unifiée de `sy`** (`hooks/lib/common.sh`) :
   - Factoriser une fonction `ab_find_sy()` dans `hooks/lib/common.sh` qui teste dans l’ordre : `SY_BIN`, `command -v sy`, `~/.local/bin/sy`, `~/.cargo/bin/sy`, `/Applications/Synapse.app/Contents/MacOS/sy`, `~/Applications/Synapse.app/Contents/MacOS/sy`.
   - L’utiliser dans `hooks/sy-session-start.sh`, `hooks/sy-capture.sh` et `hooks/sy-guard.sh` (éviter la duplication entre les trois scripts).
2. **Résilience réseau & concurrence** :
   - Dans `hooks/sy-session-start.sh`, lire et tronquer `update-note` de façon atomique (`mv` vers fichier temporaire `update-note.$$` avant lecture/suppression) pour ne pas perdre une note écrite en parallèle par `brain update`.
   - S’assurer que `sync_brain` détache proprement stdin/stdout/stderr (`</dev/null >/dev/null 2>&1 &`) pour éviter qu’un client CLI (Claude Code ou Codex) n’attende la fermeture du descripteur du processus d’arrière-plan !
   - Vérifier que `sy-capture.sh` ne bloque jamais (> 2s) et journalise un diagnostic clair si `sy` échoue.
3. **Tests** (`hooks/tests/run.sh`) : ajouter des tests pour `ab_find_sy()`, lecture atomique de `update-note`, non-blocage en l’absence de `sy`, et vérifier `shellcheck` sans aucun avertissement.
