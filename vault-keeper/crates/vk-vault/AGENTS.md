# vk-vault — SEULE écriture de coffre

**Rôle** : applique les `WritePlan` ; archive brute immuable ; annulation ; `.obsidian/graph.json` (couleurs).

**Invariants (testés dans `tests/security.rs`)**
- **Jail** : relatif, lexicalement sûr, segments portables (noms réservés Windows), ancêtre canonicalisé sous la racine, cible non symlink.
- Dossier de premier niveau autorisé (inbox toujours).
- Plan tout-ou-rien : simulation complète avant écriture, rollback si échec en cours.
- Empreinte (`base`) ≠ disque ⇒ `Conflict` (Obsidian/synchro a modifié) ⇒ replanification + revue.
- Jamais d'écrasement : `CreateNote` sur un fichier existant ⇒ section datée. Notes `vk_lock: true` / `kb_lock: true` intouchables.
- Frontmatter : clés filtrées, valeurs échappées (pas d'injection YAML).
- Annulation refusée si le fichier a été modifié depuis.
- `purge_raw_archive` : **seule exception de suppression** ; uniquement le dossier d'archive, jail, jamais un symlink, sha256 vérifié (sinon `Conflict`).
- `AppendBullet` d'un lien `[[cible|…]]` : doublon jugé sur la cible exacte (pas de similarité floue : `cours-1` vs `cours-2`).
- `render.rs` est pur et partagé avec l'aperçu de revue : ce qui est montré = ce qui est écrit.

**Tests** : `cargo test -p vk-vault`
