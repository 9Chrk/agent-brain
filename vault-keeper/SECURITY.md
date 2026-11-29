# Sécurité

## Signaler une vulnérabilité
Ouvrir un *security advisory* privé sur le dépôt GitHub (pas d'issue publique). Réponse visée sous 7 jours.

## Garanties et où elles sont appliquées

| Garantie | Mécanisme | Preuve automatisée |
|---|---|---|
| Le client HTTP contrôle les connexions de Vault Keeper | Liste blanche fournisseur+hôte+port+schéma, HTTPS hors boucle locale, aucune redirection, DNS filtré et aucun proxy implicite. Voir les options réseau ci-dessous. | Tests de `vk-llm` pour les hôtes déclarés et les redirections. Test du parcours local dans `vk-cli/tests/zero_network.rs`. |
| Pas de télémétrie ni ressource distante dans l'UI | CSP `connect-src ipc: http://ipc.localhost`, polices système, capabilities minimales (pas de http/shell/fs/updater) | `scripts/check-boundaries.sh` |
| Clés API protégées | Trousseau OS (`vk-secrets`), écriture seule depuis l'UI, `Secret` non affichable, profil refusé s'il contient une clé | `vk-secrets` tests, `vk-config` `rejects_secret_in_profile`, test CLI `secrets_never_echoed…` |
| Données sensibles non envoyées | Sensibilité par coffre/dossier/watcher ; `secret` ⇒ fournisseurs locaux uniquement ; dossiers secrets jamais proposés à un LLM cloud ; masquage (clés, IBAN, registre national, JWT, clés privées, cartes Luhn, entropie, motifs utilisateur) ; aperçu exact du prompt | `vk-engine` `secret_vault_never_goes_to_cloud`, `secrets_are_masked_before_sending`, `deterministic_rule_auto_applies_without_llm` |
| Document piégé (prompt injection) | Prompt système « donnée, jamais instruction » ; sortie JSON validée (enum de dossiers, longueurs, chemins relatifs) ; jamais exécutée ; chemins construits par le code ; liens filtrés sur notes existantes | `prompt_injection_cannot_escape_vault`, `vk-types` distill tests |
| Intégrité des coffres | `vk-vault` seul écrivain : jail canonicalisé (symlinks, `..`, absolus, UNC, noms Windows), dossiers autorisés, plan tout-ou-rien, écriture atomique, verrou, empreinte anti-conflit, jamais d'écrasement, `vk_lock`, undo, snapshot git optionnel | `vk-vault/tests/security.rs` + unitaires |
| Chemins protégés des agents CLI | `sandbox-exec` sur macOS ou Bubblewrap avec namespaces sur Linux. Le lancement exige un mécanisme disponible. Les chemins masqués comprennent les coffres configurés, les répertoires de Vault Keeper et certains répertoires de clés. | Tests de délai et d'environnement dans `vk-agents` |
| Archives brutes et sauvegarde distante | Le routage choisit le coffre avant l'archivage. Un transfert vers un coffre moins sensible est refusé. Le dossier d'archives doit fournir le niveau de protection requis. Un coffre avec un périmètre marqué `secret` est éligible à la sauvegarde Git locale uniquement. | `cross_vault_archive_cannot_lower_source_sensitivity` |
| Plugins sans pouvoir | WASM sans aucun import, carburant et mémoire bornés | `vk-plugins` tests |
| Fichiers hostiles | Tailles max, bombes zip, PDF malformés isolés, pas d'entités XML externes, HTML sans scripts ni téléchargement | `vk-ingest` tests |
| XSS dans la webview | Aucun HTML interprété (texte en `<pre>`), interdiction de `dangerouslySetInnerHTML`/`innerHTML`/`eval` | `scripts/check-boundaries.sh` |
| Supply chain | Lockfiles, `cargo deny` (bans, licences, sources), `cargo audit`, `npm audit`, `unsafe` interdit | CI |

## Limites assumées
- Les fournisseurs agents CLI peuvent joindre leur propre réseau. Le confinement masque les chemins déclarés par Vault Keeper. Les autres ressources accessibles au compte peuvent rester accessibles à l'agent. Les fournisseurs locaux et API restent disponibles sous Windows.
- La capture d'URL permet de joindre un hôte HTTPS public lorsqu'elle est activée. La sauvegarde Git distante contacte le remote `origin` choisi pour le coffre si l'utilisateur a activé le push et que le périmètre du coffre le permet.
- Les versions antérieures ont pu archiver des originaux avant le routage. Pour un coffre déjà synchronisé, vérifier les archives existantes et l'historique du remote avant de réactiver le push.
- Le masquage est heuristique : marque les dossiers vraiment sensibles en `secret`.
- Un fournisseur cloud reçoit le texte masqué du document (c'est le principe) : vérifie sa politique de rétention.
- Le catalogue de titres de notes (hors dossiers secrets) est envoyé au LLM pour proposer des liens.
- Les binaires non signés déclenchent les avertissements de l'OS tant que la signature n'est pas configurée.

## Modèle de menace
Voir §8.6 de [l'architecture](docs/architecture/ARCHITECTURE.md).
