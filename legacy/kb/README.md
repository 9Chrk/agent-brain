# kb — pipeline de connaissances Obsidian

Remplit et entretient automatiquement les 3 coffres (`~/Obsidian/AgentMemory`, `PersonalVault`, `ULBVault`).
Principe : **les scripts font le gros du travail, le LLM propose (JSON validé), le code écrit**.

## Ce qui tourne tout seul

| Déclencheur | Quoi | Où ça écrit |
|---|---|---|
| Hook **Stop** (fin de chaque réponse) | Si ≥ 4 nouveaux messages ou ≥ 6 000 car. : extraction des faits durables | Puce datée sous `## Journal auto (IA)` de la bonne note |
| Hook Stop + **jalon** (commit, PR, push, déploiement, wrap-up) | Récap de ce qui a été fait | `AgentMemory/05-Sessions/AAAA-MM/` + lien dans le projet |
| Hook **PreCompact** / **SessionEnd** | Faits + récap de session | idem |
| launchd **ingest** (dès qu'un fichier arrive dans `~/Inbox-Obsidian`) | Conversion → archive brute → note structurée | coffre/dossier choisi par règles puis LLM |
| launchd **gardener** (toutes les heures) | Liens auto, AUTO-INDEX, couleurs du graphe, rapport qualité, file d'attente LLM, inbox | `00-Index/QUALITE.md`, `.obsidian/graph.json` |
| launchd **courses** (15 min + modif. ~/Documents/ULB…) | PDF/MD des cours → fiches + MOC | ULBVault |
| launchd **gitbackup** (toutes les heures) | commit + push des coffres | GitHub privé (AgentMemory, PersonalVault) ; local (ULBVault) |
| Hook **PreToolUse** | `hooks/guard.py` bloque .env, clés privées, commandes destructives | — |

Faits incertains (confiance < 0,7) ou sans cible valide → `PersonalVault/00-Inbox/a-valider.md` (à trier à la main).

## Commandes

```bash
~/.agents/bin/kb status          # LLM joignable ? file d'attente ? derniers journaux
~/.agents/bin/kb garden          # tout le jardinage maintenant
~/.agents/bin/kb lint --fix      # rapport qualité + complète les en-têtes manquants
~/.agents/bin/kb ingest          # traite ~/Inbox-Obsidian
~/.agents/bin/kb queue           # rejoue les tâches LLM en attente
~/.agents/bin/kb import-chatgpt ~/Downloads/export.zip --distill
~/.agents/bin/kb capture-now <transcript.jsonl> [cwd] --recap
```

## Prérequis : CLI `claude` connecté

Les hooks appellent `claude -p` en arrière-plan (modèle `haiku` pour les faits, `sonnet` pour les récaps/distillations).
Si `kb status` affiche « Not logged in », lance une fois dans un terminal : `claude` puis `/login`.
Tant que ce n'est pas fait, rien n'est perdu : tout est mis en file (`state/queue/`) et rejoué par le jardinier.

## Fichiers

- `config.json` — **source unique** : coffres, dossiers autorisés + couleurs, types de notes et champs obligatoires, règles de routage de l'inbox, seuils de capture, regex de secrets.
- `vaultlib.py` — écriture sûre (verrou, atomique, anti-secrets, anti-doublons, ajout daté sans réécriture).
- `capture.py` — hooks → worker détaché → LLM → faits/récaps.
- `ingest.py`, `convert.py`, `importers/chatgpt.py` — ingestion.
- `linker.py`, `graph.py`, `lint.py` — jardinage.
- `state/` — états (anti-doublons, sessions traitées, file d'attente). Journaux : `~/.agents/logs/kb.log`.

## Règles de structure (garde-fous)

1. Couche brute immuable (`99-Archives/`) + notes dérivées avec `source:` → tout est recréable.
2. Seuls les dossiers déclarés dans `config.json` sont acceptés ; le reste part dans `00-Inbox`.
3. Toute note a `title/type/tags/created` (vérifié par `kb lint`).
4. Ajouts = sections/puces datées, jamais de réécriture ; doublons détectés (similarité ≥ 0,82).
5. Les fiches de cours avec `kb_lock: true` ne sont jamais écrasées par la synchro des cours.
6. Pour ajouter un dossier / une couleur / une règle : modifier `config.json`, puis `kb garden`.
