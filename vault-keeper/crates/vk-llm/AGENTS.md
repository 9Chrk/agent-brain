# vk-llm — SEUL crate réseau

**Rôle** : fournisseurs HTTP (Anthropic, OpenAI-compatible, Ollama) derrière `vk_types::provider::Provider`, garde-fou d'egress, sélection du fournisseur (`select`), prix (`pricing`).

**Invariants (`egress.rs`)**
- Liste blanche dérivée du profil (agents CLI exclus) ; vérification fournisseur + hôte + port + schéma.
- HTTPS obligatoire hors boucle locale ; identifiants dans l'URL refusés ; **0 redirection**.
- DNS filtré : un hôte distant ne résout pas vers une IP privée (anti-rebinding) ; un local ne résout que vers la boucle.
- Pas de proxy implicite. Chaque tentative (autorisée ou refusée) → `EgressSink` (hash du payload, jamais le contenu).
- Un contenu `secret` n'est jamais envoyé à un fournisseur non local (vérifié avant tout réseau).
- Appels annulables en < 1 s (`run_cancellable`).

**Sélection** : routage explicite > repli local si le routé est en pause > ordre de la politique ; jamais de bascule silencieuse vers le cloud.

**Fournisseurs (v2)** : `enabled = false` ignoré par `select` (routé + désactivé = comme en pause : repli local ou `Err Config`) ; tri par `priority` puis ordre de déclaration. **Détection** (`detect.rs`) : `probe_ollama` ne contacte que http + 127.0.0.1/localhost/[::1] (refus sans connexion sinon, 0 redirection).

**Étendre** : `docs/extending/add-provider.md`.

**Tests** : `cargo test -p vk-llm` (faux serveurs HTTP locaux : redirection non suivie, hôte non déclaré jamais contacté, annulation).

**Routage (D2)** : `route.rs` (pur) — `resolve(profile, classification, paused) -> RoutePlan` (première route correspondante et utilisable, sinon `select(Distill)`), `select_classifier` (auto : local uniquement). Prédicat partagé `usable_kind`.

Un échec d’établissement de connexion HTTP est renvoyé comme
`ProviderUnreachable`, avec l’identifiant du fournisseur. Le moteur d’ingestion
peut ainsi mettre ce fournisseur en pause. Les réponses HTTP 429 et 5xx gardent
le chemin de réessai par job.
