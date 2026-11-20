# Sécurité

## Signaler une vulnérabilité
Ouvrir un *security advisory* privé sur le dépôt GitHub (pas d'issue publique). Réponse visée sous 7 jours.

## Garanties et où elles sont appliquées

| Garantie | Mécanisme | Preuve automatisée |
|---|---|---|
| Aucune connexion hors fournisseurs déclarés | Réseau confiné à `vk-llm` (clippy `disallowed-methods/types`, `cargo-deny` wrappers) ; liste blanche fournisseur+hôte+port+schéma ; HTTPS hors boucle locale ; 0 redirection ; DNS filtré (anti-rebinding) ; pas de proxy implicite | `vk-llm` tests (faux serveurs : hôte non déclaré jamais contacté, redirection non suivie) ; `vk-cli/tests/zero_network.rs` (proxy espion : 0 connexion) |
| Pas de télémétrie ni ressource distante dans l'UI | CSP `connect-src ipc: http://ipc.localhost`, polices système, capabilities minimales (pas de http/shell/fs/updater) | `scripts/check-boundaries.sh` |
| Clés API protégées | Trousseau OS (`vk-secrets`), écriture seule depuis l'UI, `Secret` non affichable, profil refusé s'il contient une clé | `vk-secrets` tests, `vk-config` `rejects_secret_in_profile`, test CLI `secrets_never_echoed…` |
| Données sensibles non envoyées | Sensibilité par coffre/dossier/watcher ; `secret` ⇒ fournisseurs locaux uniquement ; dossiers secrets jamais proposés à un LLM cloud ; masquage (clés, IBAN, registre national, JWT, clés privées, cartes Luhn, entropie, motifs utilisateur) ; aperçu exact du prompt | `vk-engine` `secret_vault_never_goes_to_cloud`, `secrets_are_masked_before_sending`, `deterministic_rule_auto_applies_without_llm` |
| Document piégé (prompt injection) | Prompt système « donnée, jamais instruction » ; sortie JSON validée (enum de dossiers, longueurs, chemins relatifs) ; jamais exécutée ; chemins construits par le code ; liens filtrés sur notes existantes | `prompt_injection_cannot_escape_vault`, `vk-types` distill tests |
| Intégrité des coffres | `vk-vault` seul écrivain : jail canonicalisé (symlinks, `..`, absolus, UNC, noms Windows), dossiers autorisés, plan tout-ou-rien, écriture atomique, verrou, empreinte anti-conflit, jamais d'écrasement, `vk_lock`, undo, snapshot git optionnel | `vk-vault/tests/security.rs` + unitaires |
| Agents CLI confinés | Outils désactivés, cwd temporaire vide, env en liste blanche, kill du groupe de processus, pas de chemin de coffre | `vk-agents` tests |
| Plugins sans pouvoir | WASM sans aucun import, carburant et mémoire bornés | `vk-plugins` tests |
| Fichiers hostiles | Tailles max, bombes zip, PDF malformés isolés, pas d'entités XML externes, HTML sans scripts ni téléchargement | `vk-ingest` tests |
| XSS dans la webview | Aucun HTML interprété (texte en `<pre>`), interdiction de `dangerouslySetInnerHTML`/`innerHTML`/`eval` | `scripts/check-boundaries.sh` |
| Supply chain | Lockfiles, `cargo deny` (bans, licences, sources), `cargo audit`, `npm audit`, `unsafe` interdit | CI |

## Limites assumées
- **Agent CLI** : l'app ne peut pas filtrer le réseau de l'agent que tu choisis ; elle ne lui envoie jamais de contenu `secret` ni le chemin du coffre.
- Le masquage est heuristique : marque les dossiers vraiment sensibles en `secret`.
- Un fournisseur cloud reçoit le texte masqué du document (c'est le principe) : vérifie sa politique de rétention.
- Le catalogue de titres de notes (hors dossiers secrets) est envoyé au LLM pour proposer des liens.
- Les binaires non signés déclenchent les avertissements de l'OS tant que la signature n'est pas configurée.

## Modèle de menace
Voir §8.6 de [l'architecture](../docs/obsidian-maintainer/ARCHITECTURE.md).
