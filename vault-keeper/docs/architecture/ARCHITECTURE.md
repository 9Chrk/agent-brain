---
title: Vault Keeper — Architecture de référence
type: architecture
status: référence ; état réel dans STATUS.md, écarts dans docs/adr/
created: 2026-11-20
tags: [architecture, obsidian, desktop-app, securite, llm]
---

# Vault Keeper — Architecture de référence

> Nom de code de travail : **Vault Keeper** (`vk`). « Obsidian » est une marque
> déposée : l'app ne doit pas laisser croire qu'elle est officielle. Le nom final
> reste à choisir (voir §16).

Une app desktop installable (macOS / Windows / Linux) qui centralise **toute
l'ingestion de données vers des coffres Obsidian** : glisser-déposer, dossiers
surveillés, LLM (API ou agent CLI) avec compteur de tokens et bouton pause,
revue des écritures, jardinage du graphe. Elle généralise l'ancien pipeline `legacy/kb/` de
ce dépôt, aujourd'hui spécifique à une machine, pour que **n'importe qui puisse
le recréer** en suivant l'installation.

---

## 1. Principes non négociables

| # | Principe | Conséquence concrète |
|---|---|---|
| P1 | **Local-first, zéro réseau propre** | L'app n'ouvre **aucune connexion** sauf vers les fournisseurs LLM que l'utilisateur a lui-même déclarés. Pas de télémétrie, pas de polices CDN, pas de mise à jour auto par défaut. |
| P2 | **Le LLM propose, le code écrit** (hérité de `kb/`) | Le LLM rend du JSON validé par schéma ; seul le module `vk-vault` touche aux fichiers du coffre. |
| P3 | **Tout est un plan de modifications (`WritePlan`)** | Chaque écriture est un plan affichable, révisable, appliqué de façon atomique et annulable. |
| P4 | **Couche brute immuable** | Le fichier d'origine est archivé tel quel ; toute note dérivée garde `source:` → tout est recréable. |
| P5 | **Configuration > code** | Coffres, dossiers, règles, pipelines, prompts, questionnaire : fichiers déclaratifs. On ne touche au code que pour un *nouveau type de capacité*. |
| P6 | **Frontières vérifiées par la CI** | Réseau, écriture disque et secrets sont confinés à un crate chacun, et la CI casse si quelqu'un contourne. |
| P7 | **Lisible par un agent** | Chaque dossier a un `AGENTS.md` (rôle, invariants, comment étendre). Une table « je veux X → je modifie Y » à la racine. |

---

## 2. Choix techniques

| Couche | Choix | Pourquoi | Alternative écartée |
|---|---|---|---|
| Shell desktop | **Tauri 2** | Binaire ~10 Mo, webview native, modèle de *capabilities* (permissions IPC fines), CSP stricte, packaging mac/win/linux intégré, sidecars supportés. | Electron (150 Mo, Node complet dans le process = surface d'attaque large). |
| Cœur | **Rust** (workspace de crates) | Un seul binaire, pas de runtime Python à embarquer, concurrence sûre (watchers + file + LLM en parallèle), frontières de modules vérifiables à la compilation. | Garder Python en sidecar PyInstaller : possible en transition (§14) mais lourd et fragile à signer. |
| UI | **React + TypeScript + Vite**, CSS tokens (pas de framework UI lourd) | C'est la stack que tous les agents de code connaissent le mieux → extension facile. | Svelte/Solid : plus légers mais moins « agent-friendly ». |
| Typage IPC | **tauri-specta** : types TS générés depuis Rust | Une seule source de vérité ; l'agent ne peut pas désynchroniser front et back. | Types écrits à la main. |
| Stockage interne | **SQLite** (rusqlite, WAL) | File de jobs, journal d'annulation, compteurs de tokens, audit. Déjà le choix de `kb/queue.py`. | — |
| Secrets | **keyring** (Keychain macOS / Credential Manager Windows / Secret Service Linux) | Les clés API ne touchent jamais le disque en clair. | Fichier chiffré maison. |
| Watchers | **notify** + debounce | Cross-platform (FSEvents / ReadDirectoryChanges / inotify). | Polling. |
| Plugins (v2) | **WebAssembly (wasmtime + WASI sans réseau)** | Extensions écrites dans n'importe quel langage, *sandboxées par construction*. | Scripts Python/JS arbitraires (trop dangereux). |
| Outils | `just` (tâches), `cargo-deny`, `clippy`, `vitest`, `playwright` | Reproductible, vérifiable. | — |

Écarts retenus : cœur synchrone (ADR 0003), ts-rs (ADR 0004), wasmi (ADR 0005).

---

## 3. Vue d'ensemble

```
┌──────────────────────────── App Tauri (1 process) ─────────────────────────────┐
│                                                                                │
│  UI WebView (React)            IPC typé (commandes + événements)               │
│  ┌──────────────────────┐     ┌────────────────────────────────────────────┐   │
│  │ Fond ASCII (Worker)  │◄────│  vk-app : commandes minces, tray, hotkeys  │   │
│  │ Drop zone · Feed     │────►│  (aucune logique métier ici)               │   │
│  │ LLM live · Revue     │     └───────────────┬────────────────────────────┘   │
│  │ Watchers · QCM       │                     │ bus d'événements (tokio)       │
│  └──────────────────────┘                     ▼                                │
│        CSP: connect-src ipc: only   ┌────────────────────────────────────┐     │
│                                     │          vk-engine (orchestrateur) │     │
│                                     └──┬──────┬──────┬──────┬──────┬─────┘     │
│                                        │      │      │      │      │           │
│   vk-watch ─► vk-ingest ─► vk-route ─► vk-llm ─► vk-plan ─► vk-vault ─► vk-garden
│   (dossiers)  (convertir)  (règles)    (SEUL     (WritePlan) (SEUL      (liens,  │
│                                         réseau)              écriture)  index)  │
│        ▲                                  │                     │              │
│   vk-queue (SQLite : jobs, pause, budgets, journal, audit)  ◄────┘              │
│   vk-secrets (keyring)   vk-config (profil TOML + schéma)   vk-onboarding (QCM) │
└──────────────────────────────────────┬─────────────────────────────────────────┘
                                       │ uniquement vers les cibles déclarées
            ┌──────────────────────────┼──────────────────────────────┐
            ▼                          ▼                              ▼
   API HTTP (Anthropic, OpenAI,   Local (Ollama, LM Studio,     Agent CLI en sous-process
   Mistral, OpenRouter, …)        llama.cpp server)             (claude, codex, gemini…)
                                                                → son réseau = le sien
```

Le même cœur est exposé en **CLI headless `vk`** (serveurs, Linux sans GUI,
scripts, et surtout : un agent peut tester une modification sans lancer l'UI).

---

## 4. Arborescence du dépôt (pensée pour les agents)

Carte à jour : [`../../AGENTS.md`](../../AGENTS.md) (carte des crates, « je veux X → je modifie Y ») et [`../../README.md`](../../README.md) (structure).

Règle d'or : **un crate = une responsabilité = un `AGENTS.md`** qui contient
*rôle, API publique, invariants, comment l'étendre, tests à lancer*.

---

## 5. Modèle de données central

```rust
// vk-types (extrait)
struct Job { id, kind: JobKind, source: SourceRef, state: JobState,
             stage: Stage, attempts, priority, est_tokens, created_at }

enum JobState { Queued, Running, Paused, WaitingBudget, NeedsReview,
                Applied, Failed, Cancelled }

enum Stage { Detect, Convert, Archive, Redact, Route, Distill,
             Plan, Review, Apply, Garden }

struct WritePlan { job_id, vault, ops: Vec<WriteOp>, confidence: f32,
                   rationale: String, provider_usage: Vec<Usage> }

enum WriteOp {
  CreateNote   { path, frontmatter, body },
  AppendSection{ path, heading, body },
  AppendBullet { path, section, bullet },        // daté, anti-doublon
  AddLink      { from, to, label },
  MoveToInbox  { path, reason },
  // jamais : Delete, Overwrite (hors note créée par le même plan)
}

struct Usage { provider, model, input_tokens, output_tokens, cached_tokens,
               cost_estimate, measured: bool /* false = estimé */, job_id, at }
```

Les types font foi : `crates/vk-types`.

Le `WritePlan` est **le contrat** entre l'intelligence (LLM, règles, plugins) et
le disque. Tout ce qui veut écrire produit un plan ; `vk-vault` est le seul à
l'appliquer.

---

## 6. Pipeline d'ingestion

```
drop / watcher / CLI
   │
   ▼
Detect ─► Convert ─► Archive ─► Redact ─► Route ─► Distill ─► Plan ─► Review ─► Apply ─► Garden
 type,     texte      brut       secrets   règles   LLM JSON   ops     auto ou   atomique  liens,
 hash,     + méta     immuable   + labels  puis LLM  validé    + diff  humain    + journal index
 dédup
```

* Chaque étape est **idempotente** et son résultat persisté → reprise après crash,
  pause, ou budget épuisé, sans refaire les étapes déjà faites.
* **Route** : règles déterministes d'abord (extension, dossier source, regex de
  titre, mots-clés — comme `routing` de `legacy/kb/config.json`), LLM seulement si aucune
  règle ne tranche. Classement et routage LLM : [`LLM-ROUTING.md`](LLM-ROUTING.md).
* **Review** : selon la politique du dossier/coffre — `auto` (si confiance ≥ seuil),
  `review` (défaut à l'installation) ou `never_llm` (règles seulement).
* Les pipelines sont décrits en TOML (`presets/pipelines/*.toml`) : on peut retirer
  `Distill` (archivage pur), ajouter une étape plugin, changer le prompt, etc.

Synchro de cours (lot F) : voir [`MIGRATION-KB.md`](MIGRATION-KB.md) et le lot F de [`STATUS.md`](STATUS.md).

Convertisseurs v1 : `md/txt` (natif), `pdf` (pdfium embarqué), `docx/odt` (XML
du zip), `html` (readability → markdown, **sans télécharger les images
distantes**), `csv/json`, export ChatGPT/Claude (port de `importers/chatgpt.py`).
Optionnels si présents localement : OCR (`tesseract`), audio (`whisper.cpp`).
**Une URL déposée n'est pas téléchargée par l'app** : elle est confiée à l'agent
CLI de l'utilisateur s'il l'autorise, sinon refusée (P1).

---

## 7. LLM : fournisseurs, agents, tokens, pause

### 7.1 Trois familles derrière un seul trait

Pseudo-code d'origine ; le contrat réel est `vk_types::Provider`, synchrone (ADR 0003).

| Famille | Exemples | Transport | Mesure des tokens |
|---|---|---|---|
| API HTTP | Anthropic, OpenAI, Mistral, Groq, OpenRouter, tout endpoint « OpenAI-compatible » | HTTPS via le client de `vk-llm` | Champ `usage` de la réponse (exact) |
| Local | Ollama, LM Studio, llama.cpp server | HTTP `127.0.0.1` | `prompt_eval_count` / `eval_count` (exact) |
| Agent CLI | `claude -p`, `codex exec`, `gemini`, … | sous-process, stdin/stdout JSON | Parsé de la sortie JSON de l'agent si dispo (`usage`, `total_cost_usd`…), sinon **estimé** et marqué comme tel |

Sélection, priorités, routage par contenu, relecture/vote : [`LLM-ROUTING.md`](LLM-ROUTING.md) (fait foi).

Ajouter un fournisseur = un fichier `crates/vk-llm/src/providers/<nom>.rs` (ou, pour
un endpoint OpenAI-compatible, **zéro code** : une entrée dans le profil).

### 7.2 Compteur et budgets

* Chaque appel émet un `Usage` → SQLite → événement UI en temps réel.
* Écran **LLM** : par fournisseur, jobs en cours, tokens/min (sparkline), tokens et
  coût du jour / du mois, modèle utilisé, dernier appel, latence.
* Budgets par fournisseur : `daily_tokens`, `monthly_cost`, mode `soft` (alerte)
  ou `hard` (passe en `WaitingBudget`).
* Avant chaque appel : estimation (`est_tokens`) affichée dans la file
  (« 12 jobs en attente ≈ 48 k tokens »), pour décider en connaissance de cause.
* Prix : `presets/pricing.toml` local, modifiable ; jamais récupéré en ligne.

### 7.3 Pause (économie de tokens)

Trois niveaux, tous persistés (survivent au redémarrage) :

1. **Global** — tray, raccourci `⌘/Ctrl+Shift+P`, bouton dans l'en-tête.
2. **Par fournisseur** — « pause Anthropic, continue Ollama ».
3. **Par source** — un watcher ou un coffre.

En pause, **l'ingestion continue jusqu'à `Redact`** (conversion, archivage,
règles déterministes : gratuits) et les jobs attendent avant `Distill`. Option
« repli local » : si le cloud est en pause et qu'un modèle local existe, on le
route vers lui. Un appel en cours peut être annulé (kill du process / abort HTTP).

### 7.4 Agent CLI comme backend — bac à sable

* Lancé avec **outils désactivés** (comme `kb/llm.py` : `--tools ""`), sortie JSON
  contrainte par schéma, `cwd` = dossier temporaire vide, environnement nettoyé
  (liste blanche de variables), timeout, kill de l'arbre de processus.
* L'agent **ne reçoit jamais le chemin du coffre** ni d'accès en écriture : il
  rend du JSON, `vk-vault` écrit.
* Limite assumée et affichée : l'app ne peut pas filtrer le réseau *de l'agent* —
  c'est l'agent choisi par l'utilisateur, qui gère son propre fournisseur.

---

## 8. Sécurité

### 8.1 Garde-fou réseau (P1) — en profondeur

Exception : `git push` opt-in des coffres (ADR 0007).

| Couche | Mécanisme |
|---|---|
| Compilation | `deny.toml` (cargo-deny `bans` + `wrappers`) : `reqwest`, `hyper`, `ureq`, `tokio::net`… autorisés **uniquement** comme dépendances de `vk-llm`. Un autre crate qui les importe → CI rouge. |
| Lint | `clippy.toml` `disallowed-methods` : `std::net::*`, `std::process::Command` hors `vk-agents`, `std::fs::write/remove*` hors `vk-vault`/`vk-queue`. |
| Exécution | `vk-llm` construit les clients avec une **liste blanche d'hôtes** dérivée des fournisseurs déclarés ; refus des redirections vers un autre hôte ; HTTPS obligatoire sauf `127.0.0.1/::1`. |
| WebView | CSP : `default-src 'self'; connect-src ipc: http://ipc.localhost; img-src 'self' data: blob:; script-src 'self'` — aucune URL distante, polices embarquées, pas de plugin Tauri `http`/`shell` exposé au front. |
| Mises à jour | Désactivées par défaut. Si l'utilisateur les active : signées (minisign), affichées comme **la seule exception** dans l'écran Sécurité. |
| Preuve | Écran **Audit** : chaque sortie réseau (heure, fournisseur, hôte, octets, tokens, hash du payload — jamais le contenu). Test d'intégration qui lance l'app sous un proxy espion et échoue si un hôte non déclaré est contacté. |

### 8.2 Pare-feu de contexte (ce qui part vers un LLM)

* Chaque dossier surveillé / coffre / sous-dossier porte une **sensibilité** :
  `public`, `private`, `secret`. `secret` ⇒ uniquement fournisseurs `local`.
  Exemple : `04-Administratif` ou un dossier « Santé » ne quitte jamais la machine.
* **Redact** avant tout envoi : regex (reprise de `secrets_regex` : IBAN, n° de
  registre national, `sk-…`, `ghp_…`, `AKIA…`) + détecteur d'entropie + règles
  utilisateur. Le texte masqué est ce qui part ; l'original reste local.
* Option « voir ce qui part » : en mode revue, aperçu exact du prompt avant envoi.

### 8.3 Secrets

* Clés API saisies dans un champ **écriture seule** → `vk-secrets` → keyring OS.
  Le front ne peut jamais relire une clé (aucune commande IPC ne la renvoie).
* Jamais dans le profil TOML, les logs, l'audit, les rapports de bug, les exports.
* Logs passés dans le même `scrub()` que le contenu.

### 8.4 Intégrité des coffres (`vk-vault`)

* **Jail** : chemin canonicalisé, doit rester sous la racine d'un coffre
  enregistré ; refus des liens symboliques sortants, de `..`, des chemins absolus
  venant du LLM, des noms réservés Windows.
* Dossiers autorisés déclarés dans le profil (comme `kb`) ; sinon → `00-Inbox`.
* Écriture atomique (fichier temp + rename), verrou par coffre, contrôle de
  `mtime` (si Obsidian/sync a modifié le fichier entre-temps → replanifier).
* **Journal d'annulation** : chaque op appliquée stocke l'état avant → « Annuler ce
  job » / « Annuler les 24 dernières heures ». Option snapshot `git` local avant
  chaque lot (sans push, sauf si l'utilisateur le configure).
* Jamais de suppression ni de réécriture d'une note existante ; notes verrouillées
  par `vk_lock: true` (équivalent de `kb_lock`) intouchables.

### 8.5 Injection de prompt

Les documents ingérés sont **des données, jamais des instructions** : prompt
système dédié, sortie strictement validée par schéma (longueurs max, enums,
chemins relatifs uniquement), aucune sortie LLM n'est exécutée, les liens et
chemins proposés repassent par le jail. Le rendu Markdown dans l'UI passe par un
sanitizer (pas de HTML brut, pas d'images distantes).

### 8.6 Modèle de menace (résumé)

| Menace | Mitigation principale |
|---|---|
| Fuite de clé API | keyring, écriture seule, scrub des logs |
| Exfiltration réseau par l'app ou une dépendance | §8.1 (compilation + exécution + CSP + test proxy) |
| Données sensibles envoyées au cloud | sensibilité par dossier, redact, aperçu |
| Doc piégé (prompt injection) | schéma strict, pas d'exécution, jail |
| Corruption du coffre | WritePlan, atomique, mtime, undo, git snapshot |
| Path traversal / symlink | jail canonicalisé |
| Plugin malveillant (v2) | WASM sans réseau, accès FS via API hôte uniquement, permissions déclarées |
| Supply chain | lockfiles, `cargo-deny`/`cargo-audit`/`npm audit` en CI, SBOM, builds reproductibles, binaires signés + checksums |
| XSS dans la webview | CSP, sanitizer, pas de `dangerouslySetInnerHTML` (règle ESLint) |

---

## 9. Interface

### 9.1 Écrans

| Écran | Contenu |
|---|---|
| **Accueil** | Grande zone de dépôt au centre sur le fond ASCII ; à droite le fil d'activité (jobs qui avancent étape par étape) ; en-tête : état LLM, tokens du jour, bouton Pause global. |
| **Dossiers suivis** | Liste des watchers : chemin, coffre cible, pipeline, sensibilité, politique (auto/revue), filtres glob, pause individuelle, dernier fichier vu. |
| **LLM** | Cartes fournisseurs (API / local / agent CLI) : statut, modèle, tokens live, coût, budget, pause, test de connexion. Ajouter : formulaire guidé par type. |
| **File** | Jobs par état, estimation tokens, réessayer / annuler / prioriser. |
| **Revue** | Diff des `WritePlan` (avant/après Markdown), confiance, justification, aperçu du prompt envoyé ; accepter / modifier / rejeter / envoyer en Inbox. |
| **Coffres** | Coffres enregistrés, dossiers autorisés + couleurs graphe, rapport qualité (port de `lint`), jardinage manuel. |
| **Règles** | Routage déterministe éditable, avec test « où irait ce fichier ? ». |
| **Audit & Sécurité** | Journal des sorties réseau, hôtes autorisés, état du keyring, exceptions actives. |
| **Configuration (QCM)** | Rejouer le questionnaire, exporter/importer le profil. |

Palette de commandes `⌘/Ctrl+K`, tout au clavier, icône de tray (pause, état,
ouvrir), notifications natives discrètes (fin de lot, budget atteint, revue en attente).

Écran **Historique** (fichiers écrits par job, diff, ouvrir dans Obsidian) : STATUS §15. Tray dynamique : [`thermal.md`](thermal.md).

### 9.2 Fond ASCII animé

Moteur dans `app/ui/src/ascii/` : grille de caractères (`" .·:-=+*#%@"`) pilotée
par un champ de bruit (simplex), rendue dans un **Web Worker + OffscreenCanvas**
(le thread UI reste fluide). L'animation **reflète l'état réel** :

| État | Rendu |
|---|---|
| Repos | dérive lente, faible densité |
| Fichier survolé | les glyphes convergent vers la zone de dépôt |
| Ingestion | une onde part du centre à chaque job ; densité ∝ jobs actifs |
| LLM actif | flux de glyphes dont la vitesse ∝ tokens/s |
| Pause | gel + atténuation |
| Erreur | bref glitch couleur d'alerte |

30 fps max, arrêt quand la fenêtre est masquée, respect de
`prefers-reduced-motion`, interrupteur dans les réglages, mode économie sur
batterie. Thèmes clair/sombre par tokens CSS, police mono embarquée.

---

## 10. Onboarding par QCM

Le questionnaire est **une donnée** (`presets/questionnaire.yaml`) : ajouter une
question ne demande aucun code.

```yaml
- id: usage
  question: "À quoi va servir ton coffre principalement ?"
  kind: multi
  options:
    - { id: cours,    label: "Cours / études",           effects: [{ preset: profiles/etudiant.toml }] }
    - { id: dev,      label: "Mémoire technique de dev", effects: [{ preset: profiles/dev.toml }] }
    - { id: recherche,label: "Recherche / lectures",     effects: [{ preset: profiles/chercheur.toml }] }
    - { id: perso,    label: "Vie perso / admin",        effects: [{ set: { vaults.main.folders.Administratif.sensitivity: secret } }] }

- id: llm_mode
  question: "Quel moteur d'IA veux-tu utiliser ?"
  kind: single
  options:
    - { id: local, label: "100 % local (Ollama…) — rien ne sort", effects: [{ set: { llm.policy: local_only } }] }
    - { id: api,   label: "Clé API (Anthropic, OpenAI, Mistral…)" }
    - { id: agent, label: "Mon agent CLI (Claude Code, Codex, Gemini…)" }
    - { id: none,  label: "Pas d'IA : classement par règles seulement", effects: [{ set: { pipeline.distill: off } }] }
  next: { api: api_setup, agent: agent_detect }   # branchements conditionnels
```

Questions v1 (≈ 10, < 3 min) : usage · coffre existant ou nouveau · structure
(PARA, Zettelkasten, Johnny.Decimal, dossiers par matière, « garde la mienne » →
détection auto des dossiers) · moteur d'IA · sensibilité des données · niveau
d'automatisation (tout valider / auto si confiance haute / auto total) · types de
fichiers · langue des notes · dossiers à surveiller · budget mensuel.

Sortie : un **profil TOML lisible** (`~/…/vault-keeper/profile.toml`), commenté,
versionné (migrations), exportable — c'est ce fichier qu'on partage pour
« recréer mon setup ».

**Dernière question : « Un besoin que ces options ne couvrent pas ? »** → texte
libre → l'app génère `CUSTOM_NEEDS.md` (besoin, profil actuel anonymisé, liste des
points d'extension pertinents tirée de `docs/extending/`) + un prompt prêt à
coller dans l'agent de l'utilisateur. L'agent sait alors exactement où travailler.

---

## 11. Profil (configuration utilisateur)

```toml
version = 1

[[vaults]]
id = "main"
path = "~/Obsidian/Main"
archive_dir = "99-Archives"
inbox_dir = "00-Inbox"
  [vaults.folders."01-Cours"]
  color = "#38bdf8"; default_type = "fiche"; sensitivity = "private"
  [vaults.folders."04-Administratif"]
  sensitivity = "secret"                       # jamais vers un LLM cloud

[[watchers]]
path = "~/Documents/Cours"
vault = "main"; pipeline = "cours-pdf"; policy = "review"; include = ["*.pdf","*.md"]

[[providers]]
id = "anthropic"; kind = "api"; flavor = "anthropic"
model_fast = "<modèle rapide>"; model_smart = "<modèle fort>"
budget = { monthly_cost = 5.0, mode = "hard" }
# la clé est dans le keyring, référencée par l'id

[[providers]]
id = "ollama"; kind = "local"; base_url = "http://127.0.0.1:11434"; model_fast = "qwen2.5:7b"

[[providers]]
id = "claude-cli"; kind = "agent"; command = "claude"; adapter = "claude-code"

[llm]
policy = "local_first"          # local_only | local_first | cloud_first
routing = { classify = "ollama", distill = "anthropic", recap = "claude-cli" }
```

Les identifiants de modèles ne sont **jamais codés en dur** : ils viennent du
profil (proposés par le QCM, modifiables).

---

## 12. Extensibilité : « l'agent sait où travailler »

### 12.1 Trois niveaux, du plus simple au plus puissant

| Niveau | Pour | Où | Code ? |
|---|---|---|---|
| 1. Config | nouveau dossier, règle, couleur, budget, watcher | `profile.toml` / UI | non |
| 2. Recette | nouveau pipeline, prompt, schéma de sortie, question QCM, preset | `presets/` (ou copie dans le dossier utilisateur, prioritaire) | non |
| 3. Capacité | nouveau format de fichier, fournisseur, adaptateur d'agent, étape de pipeline, écran | crate concerné / `features/` ; v2 : plugin WASM | oui |

### 12.2 Table de routage pour agents

Voir [`vault-keeper/AGENTS.md`](../../AGENTS.md), section « Je veux X → je modifie Y ».

### 12.3 Contrats qui empêchent de casser

* Traits Rust stables (`Converter`, `Provider`, `AgentAdapter`, `Stage`) avec
  tests de conformité génériques : une nouvelle implémentation hérite gratuitement
  de la batterie de tests.
* Tests *golden* : tests bout en bout de `vk-engine` (LLM simulé) vers le `WritePlan`
  attendu, pour que tout changement de comportement soit visible dans le diff (cf. STATUS §12).
* `just doctor` : vérifie toolchain, keyring, fournisseurs, droits sur les coffres.
* Bindings TS générés : impossible de désynchroniser UI et cœur.

---

## 13. Installation & reproductibilité

Installation (utilisateur final et depuis les sources) : voir [`../../INSTALL.md`](../../INSTALL.md).

Données de l'app hors coffres (pour ne pas polluer la synchro Obsidian) :
dossiers standard de l'OS (`directories` crate) — `config/` (profil),
`data/` (SQLite, journal, audit), `logs/`.

Démarrage auto optionnel (login item / tâche planifiée / autostart XDG) ; l'app
vit dans le tray. Mode headless : `vk daemon` (service systemd / launchd possible).

---

## 14. Migration depuis `kb/` (ce dépôt)

Fait foi : [`MIGRATION-KB.md`](MIGRATION-KB.md). Le Python est rangé sous `legacy/` (ADR dépôt 0001) et sera supprimé après la recette §5.

---

## 15. Feuille de route

Jalons M0–M7 livrés (M6 : signature en attente de certificats). Suivi : [`STATUS.md`](STATUS.md).

---

## 16. Décisions

**Tranchées**

* Rust natif, sans sidecar Python (ADR 0002).
* Licence Apache-2.0 (README).
* Mises à jour auto désactivées par défaut (STATUS §8.1).
* Politique d'écriture `review` par défaut ; le QCM propose de passer en `auto` (`presets/questionnaire.yaml`).

**Ouvertes**

* Nom final : « Vault Keeper » est un nom de code (éviter « Obsidian » dans le nom).
* Plugin Obsidian compagnon : pas en v1 ; plus tard, plugin local (IPC sur socket local) pour « envoyer cette note à Vault Keeper ».
