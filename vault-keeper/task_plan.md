# Plan v0.2 — retours utilisateur sur Vault Keeper

Source : retours de l'utilisateur après le premier essai de la v0.1 (20/11/2026).
Ce fichier est la **référence commune** de tous les sous-chats. Chaque lot = 1 session
(1 branche, 1 PR). Dans une session, l'orchestrateur délègue à des sous-agents :

| Rôle de sous-agent | Modèle | Usage |
|---|---|---|
| Explorateur | haiku | localiser les fichiers et symboles, lire les `AGENTS.md` des crates |
| Implémenteur | sonnet | écrire le code et les tests d'une tâche bien bornée |
| Concepteur / relecteur | opus | design UI, architecture, revue finale du diff (sécurité, frontières) |

Règles pour tous les lots : lire `AGENTS.md` (racine du dépôt et `vault-keeper/`) et le
`AGENTS.md` du crate touché ; respecter les frontières (réseau = `vk-llm`, écriture
de coffre = `vk-vault`) ; `just lint` et `just test` verts ; mettre à jour la doc
(`docs/extending/`, `STATUS.md`) ; tests ajoutés pour chaque bug corrigé.

---

## Lot A — Bugs, sécurité et fiabilité  *(phase 1)*

| # | Retour | Diagnostic | Travail |
|---|---|---|---|
| A1 | « tag non autorisé » : des tâches échouent | `vk-types/src/distill.rs::validate` rejette **tout le job** si un tag contient espace, `#`, `:`, `,`… (le LLM renvoie souvent `#cours` ou `machine learning`) | Normaliser au lieu de rejeter : retirer `#`, espaces → `-`, minuscules, caractères interdits supprimés, doublons et tags vides retirés. Idem `note_type` (repli sur `default_type` du dossier). Préciser le format dans `presets/prompts/*.md`. Tests de régression. Message d'erreur lisible dans l'UI pour les rejets restants. |
| A2 | Vulnérabilités npm (6, dont 2 critiques) | Toutes dans les dépendances de dev (`vitest`, `vite`, `esbuild`, `tinypool`) | Monter `vite` / `vitest` / `@vitejs/plugin-react` aux versions corrigées, adapter la config, `npm audit` (complet) à 0. Ajouter `npm audit` complet à la CI. |
| A3 | « La revue on ne voit pas ce qui a été ingéré » | L'écran Revue ne montre que les jobs `NeedsReview` ; en auto, rien n'y passe | Nouvel écran **Historique / Résultats** : jobs appliqués, fichiers créés/modifiés, diff, bouton « Ouvrir dans Obsidian » (`obsidian://open?…`, schéma local, pas de réseau). |
| A4 | « Pouvoir annuler complètement ce qui essaie de s'ingérer » | `cancel` existe mais laisse l'archive brute et ne défait pas les écritures déjà faites | Action **Purger** : stoppe le job (même en cours d'appel LLM), défait ses écritures (journal d'undo), supprime son archive brute et ses artefacts. Confirmation dans l'UI. |
| A5 | `just setup` passe alors que `cargo` est introuvable | La recette ne vérifie que `rustup` | Vérifier `cargo`, `xcode-select` (macOS) et `just`, avec la commande de correction affichée. |

## Lot F — Réconcilier l'app et les scripts Python  *(phase 1, en parallèle de A)*

« On dirait un projet différent. » Aujourd'hui `kb/` + `hooks/` (Python, launchd) et
`vault-keeper/` (Rust) font la même chose avec deux configs.

| # | Travail |
|---|---|
| F1 | Inventaire fonction par fonction `kb/` + `hooks/` → équivalent Rust (existe / à porter / à abandonner), dans `docs/architecture/MIGRATION-KB.md`. |
| F2 | Porter en Rust ce qui manque : capture des sessions agents (hooks Stop / PreCompact / SessionEnd → `vk capture`), `cleaner`, `search`, synchro des cours (`watch_courses`), sauvegarde git des coffres. |
| F3 | Une seule config : `vk import-kb-config` devient la migration officielle ; les hooks Claude Code deviennent de petits scripts qui appellent `vk` (plus de Python). |
| F4 | Bancs de performance avant / après (ingestion de 200 fichiers, lint d'un coffre de 5 000 notes). |
| F5 | Retirer `kb/` et les hooks Python une fois la parité vérifiée (après validation utilisateur), README racine qui présente **un seul** système. |

## Lot D — LLM, agents et routage par contenu  *(phase 1, moteur ; UI en phase 2)*

| # | Retour | Travail |
|---|---|---|
| D1 | Plusieurs LLM, interrupteur on/off pour changer vite | Champ `enabled` par fournisseur, ordre de priorité, commande IPC `toggle_provider`, prise en compte immédiate par le routeur. |
| D2 | Adapter le LLM au contenu : un agent qui catégorise et choisit | Étape **Classer** : un petit modèle (local par défaut) classe le document (type, langue, sensibilité, longueur, présence de code/maths) → table de routage déclarative `[[llm.routes]]` (`when = { kind = "cours", lang = "fr" } → provider = …`). Option « plusieurs » : un modèle rédige, un second relit (vote ou relecture). Coût estimé affiché avant envoi. |
| D3 | « Agent Qwen Code pas trop spécialisé ? » | Réponse : Qwen Code est un agent de **code** ; pour classer et résumer, un modèle d'instruction local (`qwen3` / `qwen2.5` via Ollama) est plus adapté et gratuit. On ajoute quand même l'adaptateur `qwen-code` (même bac à sable que les autres agents CLI) et le preset Ollama `qwen3`. |
| D4 | Variété dans la façon d'agir sur les fichiers | Nouvelles **actions** de pipeline, chacune = un `WritePlan` révisable : créer une note, enrichir une note existante (section datée), découper en notes atomiques (+ MOC), fusionner les doublons, ne faire que tagger/lier, résumer dans le journal du jour, extraire les tâches (`- [ ]`). Choix par règle, par dossier surveillé, ou par l'étape Classer. |
| D5 | Ajout d'un LLM plus compréhensible | Moteur : endpoint de détection (Ollama joignable ? modèles installés ? CLI présents dans le PATH ?) pour que l'UI propose plutôt que de demander. |

## Lot E — Système : bridage thermique et icône de barre de menus  *(phase 1, moteur ; UI en phase 2)*

| # | Retour | Travail |
|---|---|---|
| E1 | Brider le LLM local selon les ventilateurs, mode auto « discret » | Sonde `vk-system` : état thermique de l'OS (macOS `ProcessInfo.thermalState`, Linux `/sys/class/thermal`, Windows : charge CPU), charge CPU, sur batterie. Modes : *Performance* / *Équilibré* / *Silencieux* / *Auto* (baisse la concurrence, met en pause le LLM local, réduit `num_thread` d'Ollama quand la machine chauffe ; reprise avec hystérésis). Limite assumée : la vitesse réelle des ventilateurs n'est pas lisible sans droits admin sur Apple Silicon ; on se base sur l'état thermique. |
| E2 | L'icône de la barre de menus mac donne plus d'infos | Titre dynamique (`⟡ 3` = tâches en cours), menu : tâches en cours avec étape, tokens du jour, mode thermique, pause globale ou par fournisseur, dernier résultat ; animation discrète pendant l'ingestion. |

## Lot B — Interface et identité  *(phase 2, après fusion de A)*

| # | Retour | Travail |
|---|---|---|
| B1 | Menus en vrac | Navigation en sections : **Ingérer** (Accueil, Dossiers suivis, File) · **Résultats** (Revue, Historique) · **Intelligence** (LLM, Routage, Règles) · **Coffres** · **Système** (Audit, Réglages). Fil d'Ariane, recherche ⌘K. |
| B2 | Plus dynamique, animations sans perte de fluidité | Transitions d'écran, apparitions en cascade, micro-interactions ; uniquement `transform` / `opacity`, budget 16 ms par image, respect de `prefers-reduced-motion`, mesure avec le profiler. |
| B3 | ASCII plus réactif : sillage de bateau sous la souris, effets légers, « système alien » | Champ de perturbation sous le curseur (sillage qui s'estompe), ondes au clic, glyphes qui « répondent » au survol des boutons, scintillements rares façon terminal alien ; tout dans le Worker, 30 fps max, pause quand la fenêtre est masquée. |
| B4 | Journal de l'accueil trop clair | Revoir les tokens de couleur du fil (contraste AA, clair et sombre). |
| B5 | Écran de chargement | Splash animé (logo qui se forme en ASCII + barre de démarrage réelle : profil, file, fournisseurs). |
| B6 | Logo travaillé, rappel à Obsidian | Logo original : cristal / éclat de roche volcanique facetté + motif de gardien ou de clé, violet proche de l'univers Obsidian **sans reprendre leur logo** (marque déposée). Déclinaisons : app, barre de menus (monochrome), favicon, splash. |
| B7 | QCM moche | Refonte : une question par écran, grandes cartes illustrées, barre de progression, aperçu en direct du profil généré. |
| B8 | Ajout d'un LLM incompréhensible | Assistant en 3 étapes : type (local / API / agent CLI) → détection automatique (D5) → test et activation. Liste des LLM avec interrupteurs (D1), routes (D2). |
| B9 | Infos système | UI du mode thermique (E1). |

## Lot C — Comprendre l'app : tutoriel, explications, règles préfaites  *(phase 3, après B)*

| # | Retour | Travail |
|---|---|---|
| C1 | Tutoriel pas à pas | Visite guidée : étapes, « Passer », reprise depuis Réglages ; **projecteur** qui assombrit tout sauf l'élément expliqué ; s'appuie sur des `data-tour="…"` posés en B. |
| C2 | « Le dossier donné : tous les coffres ou un seul ? » | Sélection de dossier intelligente : détection des `.obsidian/` → « c'est un coffre » ou « ce dossier contient 3 coffres : lesquels ? » ; schéma explicatif. |
| C3 | Les gens ne savent rien du fonctionnement | Écran **Comment ça marche** (le parcours d'un fichier en 10 étapes, animé), bulles d'aide `?` sur chaque concept (coffre, pipeline, revue, sensibilité, budget), états vides qui expliquent quoi faire. |
| C4 | Règles préfaites selon l'usage | Bibliothèque de presets (étudiant, dev, recherche, perso/admin, pro, lecture, journal, recettes…) : dossiers, règles de routage, actions D4, sensibilités, choisis par le QCM et ajoutables plus tard. |

---

## Ordre et conflits

```
Phase 1 (parallèle)   A ──┐   F   D(moteur)   E(moteur)
Phase 2               B (UI, intègre l'UI de D et E) ← après fusion de A
Phase 3               C (tutoriel posé sur la nouvelle UI) ← après fusion de B
```

* A, D, E et F touchent tous `vk-engine` / `vk-config` : petites PR, rebase sur `main` avant chaque push.
* B et C touchent toute l'UI : en série, jamais en parallèle.
* Ce qui ne se teste pas dans le cloud (barre de menus, état thermique macOS, fenêtre native) est
  livré avec des tests unitaires + une checklist de recette manuelle dans la PR.

## Lot G — Refonte UX « Liquid Glass »  *(phase 4, après B)*

Audit, plan en 4 phases et questions ouvertes : [`docs/ui/REFONTE-LIQUID-GLASS.md`](docs/ui/REFONTE-LIQUID-GLASS.md).
Statut : plan en attente de validation utilisateur avant tout code.
