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

## Activer, prioriser, détecter (profil v2)

* `enabled = false` : le fournisseur est ignoré par la sélection et le routage. Routé mais désactivé, il se comporte comme un fournisseur en pause : repli **local** si `llm.local_fallback`, sinon erreur de configuration (jamais de bascule silencieuse vers le cloud).
* `priority = N` (défaut 100) : à type égal (ordre de la politique), le plus petit est essayé d'abord, puis l'ordre de déclaration.
* Bascule à chaud : `Engine::toggle_provider(id, enabled)` (profil sauvegardé, effet immédiat), commande IPC `toggle_provider`.
* Détection : `Engine::detect_llms()` / commande `detect_llms` sonde Ollama (`GET /api/tags`, **boucle locale uniquement**, http, sans redirection) et cherche `claude`, `codex`, `gemini`, `qwen` dans le `PATH`. Aucun autre accès réseau.
* Preset local recommandé pour classer / résumer : `ollama-qwen3`.
