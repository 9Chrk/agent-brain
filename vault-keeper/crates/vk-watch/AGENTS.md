# vk-watch

**Rôle** : surveillance de dossiers (`notify`, FSEvents/ReadDirectoryChanges/inotify) avec debounce 1,5 s, filtres glob du profil, scan initial.

**Invariants** : lecture seule ; ignore fichiers cachés, temporaires (`.tmp`, `.part`, `~$…`, `.icloud`), liens symboliques ; racine canonicalisée.

**Tests** : `cargo test -p vk-watch` (dont un test d'événement réel).
