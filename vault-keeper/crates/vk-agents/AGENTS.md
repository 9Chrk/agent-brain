# vk-agents — SEULS sous-process

> **Nom trompeur, à lire d'abord.** Ce crate ne configure pas tes agents de code (Claude Code,
> Codex) : ça, c'est `agent-config/` à la racine du dépôt. Ici, Vault Keeper **lance** des
> binaires externes dans un bac à sable : des agents CLI utilisés comme **moteurs LLM** (au même
> titre qu'une API), les outils OCR / transcription, et `git`. C'est le **seul** crate autorisé à
> créer un sous-process (`scripts/check-boundaries.sh`). Nom conservé pour ne pas casser les
> branches en cours ; un renommage (`vk-proc`) reste possible plus tard.

**Rôle** : agents CLI comme fournisseurs (`AgentProvider` + `adapters` : claude-code, codex, gemini, générique), outils locaux optionnels (`tools` : tesseract, whisper-cli), snapshot `git` local (`git`).

**Bac à sable (`run_sandboxed`)** : `cwd` = dossier temporaire vide supprimé ensuite, environnement **vidé** puis liste blanche (+ variables d'auth propres à l'adaptateur), `VK_CHILD=1` (anti-boucle des hooks), groupe de processus tué entièrement au timeout / à l'annulation, sorties bornées. Claude Code est lancé avec `--tools ""` (aucun outil). L'agent ne reçoit jamais le chemin du coffre.

**Limite assumée** : le réseau de l'agent n'est pas filtrable par l'app (affiché dans l'UI). Contenu `secret` refusé.

**Étendre** : `docs/extending/add-agent-adapter.md`.

**Adaptateurs** : `claude-code`, `codex`, `gemini`, `qwen-code` (`qwen`, fork Gemini CLI ; drapeaux à vérifier contre un vrai binaire), `generic`. `detect_agents()` cherche claude/codex/gemini/qwen.

**Sauvegarde** : `git::backup` (commit local, jamais d'`init`) et `git::sync_remote` (pull --rebase + push vers `origin`) : seule exception réseau, opt-in par coffre (`git_push`), voir ADR 0007.

**Tests** : `cargo test -p vk-agents` (faux agents shell : env, cwd, kill d'arbre, annulation, parsing).

**OCR** (`tools.rs`, ADR 0008) : `ocr_image(png, langue, délai, annulation)` (image en mémoire écrite dans un dossier temporaire privé, tesseract via `run_sandboxed`) ; **jamais de PDF** brut. Langue `fra+eng` si l'app est en français et `fra` est installé (`--list-langs`, mis en cache), sinon `eng`. `ocr_status()` alimente `vk doctor` ; `OCR_MISSING` est le message actionnable quand tesseract est absent. Tests : faux `tesseract` shell via `ocr_image_with`.

**Transcription**. `transcribe_bytes` remet à Whisper une copie du média ingéré
dans un dossier temporaire privé. Le fichier d’origine peut avoir été déplacé
depuis l’ajout.
