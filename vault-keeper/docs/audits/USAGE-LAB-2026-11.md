# Test d'usage concret — corpus synthétique (rapport PRÉLIMINAIRE)

> Run interrompu (quota). Outillage reproductible dans `scripts/lab/` ; conclusions à confirmer.

## Méthode
- `gen_corpus.py` : 522 faux documents FR/EN (cours md/txt/pdf/docx/html, factures, scans, CSV, JSON, exports ChatGPT, mails, mémos audio, journal, recettes) + ~60 cas pièges (vide, BOM, latin-1/UTF-16, PDF tronqués/corrompus, docx corrompu/bombe, injections de prompt, secrets, noms extrêmes, symlink, doublons).
- Pas de clé API ni d'Ollama sur la VM : un **faux serveur Ollama** (`fake_llm.py`, port 11434, seul loopback autorisé par la garde d'egress) simule un petit modèle déterministe, avec défauts optionnels (`FAULTS=1` : JSON tronqué/enrobé, 429/500, tags invalides, dossier inconnu, titre `../..`). **La qualité de classification n'est donc PAS évaluée**, seulement la robustesse du pipeline.
- `run_lab.sh <label> <0|1>` : reset, `vk add` de tout le corpus, `vk run`, mesures. Profil : `profile.lab.toml` (`VK_HOME` isolé).

## Résultats (run de référence, sans défauts)
- Ajout : 522 fichiers → 481 en file, 41 doublons de contenu ignorés (`déjà en file`) en 2,3 s.
- `vk run` : 236 jobs en 49,8 s, pic mémoire 53 Mo. Appliqués 88, en revue 120, ignorés 21, échecs 5.
- Sécurité OK : docx « bombe » refusé (`trop gros une fois décompressé`), docx corrompu et JSON invalide échouent proprement, `.url` refusé, documents vides ignorés.

## Limites / bugs candidats
1. **Fichier binaire déguisé en `.md`** (`binaire-deguise.md`) : non détecté comme binaire, titre dérivé des octets → échec tardif au `plan` (`chemin refusé par le jail`). Détecter UTF-8 invalide dès `detect`/`convert`.
2. **`retry --failed` sur jobs ignorés faute d'outil** (m4a, png, mp3) : ils repassent en `failed` avec `contenu brut manquant` au lieu de rester `skipped` — à confirmer (archive brute absente pour les jobs `skipped` ?).
3. **NDJSON** (`.json` multi-lignes) rejeté (`trailing characters`) : pas de repli ligne-à-ligne.
4. **OCR/transcription absents** : 21 jobs ignorés ; le message d'aide cite `brew install` même sous Linux.
5. **`vk run` s'arrête avec 247 jobs encore `queued`** (« 236 traités ») : cause non établie — probablement l'arrêt de mon faux serveur (erreurs `Connection refused`) ; un `queued` en erreur transport reste `queued` sans pause visible. À reproduire proprement : l'app devrait mettre le fournisseur en pause et le dire.
6. Sortie LLM invalide (dossier inconnu) : job laissé `queued` avec l'erreur en détail — comportement à valider (nombre max de tentatives ?).
7. Les 10 scans PDF identiques sont dédoublonnés par contenu : OK, mais deux fichiers distincts de même contenu disparaissent sans trace dans le coffre.

## À faire
Relancer `run_lab.sh baseline 0` puis `... faults 1` (serveur stable), mesurer taux de revue/échecs, volume 1500 docs, déterminer 5 et 2.
