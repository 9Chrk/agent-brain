# Routage LLM par contenu et actions sur les fichiers (lot D, v0.2)

Contrat de conception du lot D. Les frontières ne changent pas : réseau = `vk-llm`,
sous-process = `vk-agents`, écriture de coffre = `WritePlan` appliqué par `vk-vault`,
**le LLM propose, le code écrit**.

## D1 — Plusieurs fournisseurs actifs

`[[providers]]` gagne deux champs (profil v2, migration automatique depuis v1) :

```toml
[[providers]]
id = "ollama"
enabled = true     # défaut true ; false = ignoré par la sélection et le routage
priority = 10      # défaut 100 ; plus petit = essayé d'abord (à type égal)
```

* `vk_llm::select` ignore les fournisseurs `enabled = false`. Un fournisseur routé mais
  désactivé se comporte comme un fournisseur en pause : repli **local uniquement**
  (si `llm.local_fallback`), jamais de bascule silencieuse vers le cloud.
* À type égal (ordre de la politique `local_first`…), tri par `priority` puis ordre de déclaration.
* `Engine::toggle_provider(id, enabled)` → profil sauvegardé, effet immédiat (la sélection
  relit le profil à chaque appel). IPC : `toggle_provider`.

## D2 — Étape `Classer` et table de routage

Nouvelle étape `classify` (entre `redact` et `route`, optionnelle dans un pipeline).

```
redact ──► classify ──► route ──► distill(action) ──► plan(action) ──► review ──► apply
             │             └ règles déterministes (vk-route), action choisie
             └ Classification { kind, lang, sensitivity, length, has_code, has_math, source }
```

* **Calcul déterministe** (toujours, pur, `vk-route::classify`) : `length`
  (`short` < 2 000 car. ≤ `medium` < 20 000 ≤ `long`), `has_code`, `has_math`,
  `lang` (mots-outils), `kind` (extension + mots-clés), `sensitivity` (indices).
* **LLM optionnel** (`LlmTask::Classify`, petit modèle) : ne fournit que `kind`, `lang`,
  `sensitivity` via un schéma JSON strict (`ClassifyOutput::validate`). La sensibilité
  finale = **max**(dossier/règle/watcher, heuristique, LLM) : le LLM peut la relever,
  jamais la baisser.
* `[llm.classifier] mode = "auto" | "heuristic" | "llm"` (défaut `auto` = LLM seulement si
  un fournisseur **local** actif est disponible, sinon heuristique). Toute erreur du
  classeur LLM (pause, sortie invalide, réseau) ⇒ repli heuristique, jamais d'échec du job.

Table déclarative, premier match gagne :

```toml
[[llm.routes]]
name = "cours-fr-long"
when = { kind = ["cours"], lang = "fr", length = ["medium", "long"] }
provider = "anthropic"
model = "claude-sonnet-5-5"           # optionnel, sinon model_smart/model_fast
action = "split"                      # optionnel (D4)
review = { provider = "ollama", mode = "review" }   # optionnel : « plusieurs »

[[llm.routes]]
name = "code"
when = { has_code = true }
provider = "ollama"
action = "tag_link"
```

`when` : `kind`, `lang`, `sensitivity`, `length` (chaîne ou liste = « l'un de »),
`has_code`, `has_math` (booléens). Champ absent = indifférent.

Résolution (`vk_llm::route::resolve`) :

1. Première route qui correspond **et** dont le fournisseur est utilisable (actif, pas en
   pause, autorisé par la politique, **autorisé pour la sensibilité**). `secret` ⇒ seul un
   fournisseur `local` est utilisable, quelle que soit la route ; un relecteur non local
   est retiré.
2. Sinon `select(Distill, sensibilité)` (comportement v0.1).

Mode « plusieurs » (`review.mode`) :

* `review` : le rédacteur produit la sortie ; le relecteur reçoit le document + le brouillon
  et renvoie une version corrigée **au même schéma** ; si elle est invalide on garde le brouillon.
* `vote` : les deux produisent indépendamment ; s'ils diffèrent sur le dossier / la cible,
  le job passe en **revue humaine** (`NeedsReview`), sinon on garde la sortie la plus sûre
  (`confidence`).

**Coût estimé avant envoi** : `Provider::estimate` + `pricing` → artefact `estimate` et
événement `CostEstimated` émis avant l'appel ; `Engine::explain_route(nom, texte)` donne
classification + route + estimation **sans aucun appel LLM** (pour l'UI).

## D4 — Actions

`ActionKind` : `create` (défaut, v0.1), `enrich`, `split`, `merge`, `tag_link`, `journal`, `tasks`.

| Action | Sortie LLM (schéma strict) | `WritePlan` produit par le code |
|---|---|---|
| `create` | `DistillOutput` | `CreateNote` |
| `enrich` | `target` (note existante du catalogue), `heading`, `body` | `AppendSection` « {heading} — {date} » |
| `split` | `moc_title`, `folder`, `notes[1..=12]{title, body, tags}` | N × `CreateNote` + MOC `CreateNote` qui lie chaque note |
| `merge` | `targets[2..=5]` (notes existantes), `title`, `folder`, `body` | `CreateNote` fusionnée (`merged_from`) + `AppendSection` « Fusionnée dans [[…]] » dans chaque original (**aucune suppression**) |
| `tag_link` | `title`, `folder`, `tags`, `links` | `CreateNote` dont le corps est le **texte d'origine** (le LLM ne réécrit rien) |
| `journal` | `summary` (≤ 1 200 car.), `tags` | `CreateNote` / ajout daté dans `{journal_dir}/{AAAA-MM-JJ}.md` |
| `tasks` | `tasks[≤50]{text, due?}` — optionnel | extraction déterministe des `- [ ]` + tâches LLM → `AppendBullet` dans `tasks_note` |

* Choix de l'action : `write_action` du watcher > `write_action` de la règle (`[[routing.rules]]`)
  > `action` de la route `[[llm.routes]]` > `create`.
* Validation : cibles **dans le catalogue** transmis au LLM (jamais un chemin inventé),
  dossiers autorisés, longueurs bornées, chemins relatifs sûrs ; tests golden
  (`crates/vk-plan/tests/golden/`).
* Prompts : `presets/prompts/actions/<action>.md`.

## D3 / D5

* Adaptateur `qwen-code` (binaire `qwen`) dans `vk-agents` : même bac à sable, sortie JSON,
  outils désactivés. Preset Ollama `qwen3` pour classer / résumer (recommandé).
* Détection (`Engine::detect_llms`) : Ollama sur la boucle locale (`GET /api/tags`, refuse
  tout hôte non loopback, 0 redirection) + CLI dans le `PATH` (`claude`, `codex`, `gemini`, `qwen`).
