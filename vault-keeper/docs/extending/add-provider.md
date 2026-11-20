# Ajouter un fournisseur LLM

## Endpoint OpenAI-compatible : aucun code
```toml
[[providers]]
id = "mon-endpoint"
kind = "api"            # ou "local" pour 127.0.0.1
flavor = "openai"
base_url = "https://api.exemple.com/v1"
model_fast = "nom-du-modele"
```
Puis `vk secrets set mon-endpoint`. L'hôte entre automatiquement dans la liste blanche réseau.

## API spécifique
1. `crates/vk-llm/src/providers.rs` : une variante de `Flavor` + son corps de requête / parsing (`usage` mesuré).
2. `crates/vk-llm/src/egress.rs` : URL par défaut dans `default_base_url`.
3. Test contre un faux serveur local (`crates/vk-llm/src/tests.rs`, fonction `spy`).

**Vérifier** : `cargo test -p vk-llm && just lint`

**Checklist sécurité**
- [ ] Toute requête passe par `GuardedHttp::post_json` (jamais de client HTTP direct).
- [ ] La clé ne vient que de `vk-secrets` et n'apparaît dans aucun message d'erreur.
- [ ] `call_json` refuse un contenu `secret` si le fournisseur n'est pas local.
- [ ] Sortie parsée en JSON uniquement ; aucune exécution.
