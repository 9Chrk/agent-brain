# Test d’usage de Vault Keeper sur corpus synthétique

Campagne initiale exécutée le 28 novembre 2026 sous Debian 13 avec le binaire debug de Vault Keeper
révision `c07f3ce`, Python 3.12 et Pillow 13.0.0. Le seul fournisseur est un
simulateur Ollama déterministe sur la boucle locale. Le banc mesure le comportement
du pipeline. La qualité du classement par un modèle réel reste à évaluer.

## Reproduire les trois scénarios

Depuis `vault-keeper/`, avec Bash, Python 3.9+ et Pillow installés dans
l’environnement Python actif.

```sh
cargo build --locked -p vk-cli
scripts/lab/run_lab.sh baseline 0
scripts/lab/run_lab.sh faults 1
scripts/lab/run_lab.sh charge 0 1500
```

- La référence contient 522 fichiers FR/EN et couvre le texte, les PDF et scans,
  DOCX, HTML, CSV, JSON, exports de conversations, images et fichiers audio
  factices. La charge reprend les mêmes 522 fichiers et ajoute 978 documents
  distincts en Markdown, HTML et JSON.
- Chaque run crée un répertoire temporaire neuf et affiche son emplacement.
  Le profil, la base, le coffre et les journaux y sont isolés. Le serveur utilise
  un port libre sur `127.0.0.1` et le lanceur arrête son propre processus.
  `VK_BIN` permet de choisir un autre binaire et `VK_LAB_ROOT` un répertoire
  parent déjà créé.
- `queue-first.json` et `status-first.json` capturent l’état après le premier
  `vk run`. Le lanceur exécute des passes supplémentaires tant que la file
  progresse, puis écrit `queue-final.json`, `passes.json` et `summary.json`.
  `add.log` distingue créations, doublons et erreurs d’ajout. `llm.jsonl`
  consigne les requêtes du simulateur. Utiliser ce journal avec le corpus synthétique.

## Résultats

| Scénario | Fichiers | Jobs ajoutés | Jobs finaux | Appliqués | En revue | Ignorés | Échecs |
|---|---:|---:|---:|---:|---:|---:|---:|
| Référence | 522 | 481 | 493 | 205 | 268 (54,4 %) | 14 | 6 (1,2 %) |
| Avec défauts | 522 | 481 | 493 | 176 | 231 (46,9 %) | 14 | 72 (14,6 %) |
| Charge | 1 500 | 1 459 | 1 471 | 642 | 809 (55,0 %) | 14 | 6 (0,4 %) |

| Scénario | Ajout | Passes de `vk run` | Temps de traitement | Pic RSS |
|---|---:|---:|---:|---:|
| Référence | 1,42 s | 1 | 97,62 s | 64,8 Mio |
| Avec défauts | 1,48 s | 67 | 185,41 s | 54,7 Mio |
| Charge | 2,64 s | 1 | 348,93 s | 64,3 Mio |

Les trois ajouts comptent chacun 41 doublons et zéro erreur. Les trois scénarios
se terminent avec zéro job en file. Les six exports de conversations engendrent
douze jobs supplémentaires à la conversion. Les taux utilisent le nombre final
de jobs comme dénominateur.
Le temps de traitement est la somme des durées des commandes `vk run`, hors
génération, ajout et lecture des instantanés. Les trois scénarios ont tourné
sur le même environnement Cloud et les temps donnent un ordre de grandeur.

Avec défauts, le simulateur a journalisé 1 177 requêtes, dont 72 réponses HTTP
429, 51 HTTP 500, 41 JSON tronqués, 32 JSON entourés de prose et 8 réponses
retardées de 8 s. Les requêtes incluent les réessais et les différentes étapes
d’un même job. L’audit du moteur ne signale aucune erreur de transport sur ce run.
Le moteur accepte le JSON entouré de prose et les retards de 8 s restent sous
le délai configuré. En fin de run, les 66 échecs supplémentaires se trouvent
à `distill` après trois essais chacun.

| Motif final à `distill` | Jobs |
|---|---:|
| HTTP 429 | 18 |
| HTTP 500 | 13 |
| JSON tronqué | 10 |
| Confiance hors plage | 11 |
| Titre vide | 9 |
| Dossier inconnu | 5 |

## Vérifications ciblées avant correction

- **La file peut s’arrêter alors que le fournisseur répond.** Le premier run
  avec défauts s’arrête sur une réponse JSON dont le titre est vide. Après deux
  tentatives sur le premier job bloquant, 465 jobs restent `queued` et aucune
  pause n’est déclarée. Le moteur arrête la commande quand il rencontre de
  nouveau le même couple job/étape. Les erreurs LLM persistantes passent en
  `failed` au troisième essai. La cause exacte de l’interruption du run
  préliminaire reste indéterminée. [Boucle du moteur](../../crates/vk-engine/src/lib.rs#L488-L508) · [Gestion des erreurs](../../crates/vk-engine/src/pipeline.rs#L155-L174)
- **Fournisseur indisponible.** Trois notes ont été ajoutées avec le fournisseur
  local à un port sans serveur en écoute. `vk run` a affiché « 2 job(s)
  traité(s) » et s’est terminé avec un code 0. Les deux traitements concernaient
  la même note, restée à `distill` avec deux tentatives. Les deux autres notes
  sont restées à `detect`. L’audit réseau a enregistré des refus de connexion
  et `vk --json status` a indiqué une liste de pauses vide. Après démarrage du
  simulateur au même port, un second `vk run` a envoyé les trois notes en revue.
- **`retry --failed` et outils optionnels.** Avec Tesseract et Whisper absents
  du chemin de recherche, un PNG et un M4A sont passés à `skipped` à l’étape
  `convert`. SQLite ne contenait ni artefact brut ni archive pour ces deux jobs,
  alors que les fichiers source étaient encore présents. Après `vk retry
  --failed` et `vk run`, les deux ont échoué avec « contenu brut manquant ».
  Le moteur supprime le brut à la sortie en `skipped` et remet le job en file
  à l’étape d’origine lors de la relance. [Nettoyage des artefacts](../../crates/vk-engine/src/pipeline.rs#L206-L219) · [Relance](../../crates/vk-engine/src/lib.rs#L879-L921)
- **Conversions.** En référence, le DOCX dépassant la limite après
  décompression est refusé. Le DOCX corrompu, deux PDF illisibles et le JSON
  invalide échouent à `convert`. Le NDJSON avec extension `.json` échoue sur
  la deuxième ligne avec `trailing characters`. Deux fichiers vides et le
  raccourci `.url` sont ignorés. Le fichier binaire déguisé en Markdown est
  allé jusqu’à l’application d’une note. Le défaut de détection subsiste,
  avec un résultat différent du run préliminaire.
- **OCR et dédoublonnage.** Tesseract était disponible en anglais dans les
  scénarios principaux. Le scan PDF synthétique est arrivé en revue. Ses
  neuf copies ont été dédoublonnées par empreinte. Le message d’aide pour
  Tesseract absent cite les commandes macOS et Linux. Whisper était absent,
  ce qui explique les onze fichiers audio ignorés en référence.

## Vérifications du dépôt

- 432 tests Rust du cœur passent avec `cargo test --locked --no-fail-fast`.
  Le test d’intégration du PDF scanné utilise la politique de revue pour
  inspecter le texte OCR avant le nettoyage des artefacts après application.
- 301 tests de l’interface, le contrôle TypeScript, `cargo fmt --all --check`
  et `scripts/check-boundaries.sh` passent.
- Clippy passe sur toutes les cibles du cœur avec `-D warnings`.
- Les vérifications Rust du shell Tauri demandent les bibliothèques de
  développement GTK et WebKitGTK, absentes sur l’environnement d’essai.

## Corrections et rejeu ciblé

Le rejeu du 28 novembre 2026 couvre 15 jobs, répartis dans quatre profils isolés.
Le simulateur Ollama et les fichiers synthétiques du labo ont été réutilisés.
La politique de revue a permis d’inspecter les documents convertis avant
application.

| Cas contrôlé | Résultat après correction |
|---|---|
| HTTP 429 et 500, JSON tronqué, titre vide, confiance hors plage et dossier inconnu | Les six jobs passent à `failed` à l’étape `distill` après trois essais. Le JSON entouré de prose arrive en revue dans le même `vk run`. La file est vide après 19 traitements, réessais compris. |
| Connexion refusée avec trois notes en file | Un seul refus de connexion est enregistré. Le fournisseur `local` et les trois jobs passent en pause sans tentative consommée. La CLI affiche la commande de reprise. Après redémarrage du simulateur et `vk resume provider:local`, les trois notes arrivent en revue en une passe. |
| PNG et audio ignorés faute d’outil | Après retrait des fichiers source, une première relance laisse les deux jobs `skipped` avec leur diagnostic d’origine. Tesseract a ensuite traité le PNG à partir du brut conservé. Un Whisper simulé a vérifié les 20 000 octets audio conservés. Le job est arrivé en revue et les mêmes octets figurent dans l’archive. |
| Markdown binaire et fichiers JSON | Le Markdown binaire échoue à `convert` avec un message explicite. Les deux enregistrements NDJSON sont conservés dans le document mis en revue. Le JSON mal formé reste en échec à la conversion. |

Le moteur tient compte du compteur de tentatives pour distinguer un job qui
progresse d’un job qui revient en file à l’identique. Le client HTTP signale
séparément les échecs d’établissement de connexion, et le moteur persiste alors
la pause du fournisseur. Les échecs de réponse restent bornés à trois essais
par job.

Le brut des jobs ignorés faute d’outil reste disponible pour l’OCR et la
transcription. Pour les anciens jobs dont le brut a déjà été perdu, la relance
tente de relire la source en vérifiant sa taille et son empreinte SHA-256.
Si elle manque ou a changé, le job garde son état avec un motif consultable
dans `vk --json queue`. Le test de relance concurrente vérifie qu’une relance
périmée ne recrée pas le brut après une purge.

Le convertisseur de texte accepte l’UTF-8, l’UTF-16 avec BOM et le Latin-1.
Le convertisseur JSON lit les fichiers `.jsonl` et `.ndjson` ligne par ligne.
Pour `.json`, il tente d’abord le JSON standard et la reconnaissance des exports
avant de recourir au NDJSON.

Les 34 tests Rust ciblés passent avec les filtres suivants, depuis
`vault-keeper/`.

```sh
cargo test --locked -p vk-engine --lib -- usage_lab retry pause
cargo test --locked -p vk-ingest --lib -- texte_ markdown_refuse ndjson json_multiligne chatgpt_export claude_export
cargo test --locked -p vk-llm --lib -- paused_local_provider select_respects_ local_only_ disabled_
```
