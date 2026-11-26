# Ajouter une question au QCM (aucun code)

Éditer `presets/questionnaire.yaml` (ou une copie dans `<config>/presets/`) :
```yaml
- id: graph_colors
  question: "Colorer automatiquement le graphe par dossier ?"
  kind: single            # single | multi | text | path | number
  default: oui
  options:
    - { id: oui, label: "Oui", effects: [{ set: { "app.ascii_background": true } }] }
    - { id: non, label: "Non" }
  # next: { oui: autre_question }      # branchement
  # only_if: "llm_mode=api"            # affichée seulement si…
```
Effets : `{ preset: profiles/x.toml }` (fusion profonde) ou `{ set: { chemin.pointé: valeur } }`.
Dans `vaults`, `providers`, `watchers`, un segment désigne l'élément par `id` (`vaults.main.policy`).
Réponse libre : `{{value}}` (texte) ou `{{number}}`.

Presets d'usage : `docs/extending/add-preset.md`.

**Vérifier** : `cargo test -p vk-onboarding` (valide le fichier et tous les presets).
Garder `custom_needs` en dernière question.
