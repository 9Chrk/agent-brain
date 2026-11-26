# Ajouter un preset d'usage (aucun code)

1. Créer `presets/profiles/<id>.toml` (ou `<config>/presets/profiles/`). `<id>` : lettres, chiffres, `-`, `_`.
```toml
# Nom — une phrase. Pour qui : …
[preset]
name = "Mon usage"            # affiché dans le QCM et l'écran Aiguillage
summary = "Une phrase en français simple."
audience = "Pour qui"
order = 9                     # ordre d'affichage (facultatif)

[[vaults]]
id = "main"
[vaults.folders."70-Mon-dossier"]
color = "#38bdf8"
desc = "À quoi il sert"
default_type = "note"
# sensitivity = "secret"      # local uniquement

[[routing.rules]]
pattern = '(mot|autre)'       # regex, UNIQUE entre presets
action = "route"
vault = "main"
folder = "70-Mon-dossier"
# write_action = "split"      # split | tag_link | journal | tasks | create | enrich | merge
```
2. Le proposer dans le QCM : ajouter une option à la question `usage` de `presets/questionnaire.yaml`
   (`effects: [{ preset: profiles/<id>.toml }]`).
3. `cargo test -p vk-onboarding` : le preset doit être valide seul, avec tous les autres, idempotent, et proposé dans `usage`.

À savoir : pas de `[[llm.routes]]` dans un preset (une route exige un fournisseur déclaré) ni d'identifiant de modèle ;
utiliser `write_action` pour les actions. Le dossier du journal s'appelle `Journal`, celui des tâches `Tâches`.
