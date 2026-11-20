# ADR 0006 — Empreinte SHA-256 plutôt que mtime pour les conflits
**Décision** : chaque `WritePlan` porte `base` = SHA-256 des fichiers ciblés au moment de la planification ; `vk-vault` refuse d'appliquer si le disque diffère (`Conflict` → replanification + revue). L'annulation vérifie aussi l'empreinte de ce qui a été écrit.
**Pourquoi** : les mtime sont peu fiables avec iCloud/Syncthing/Obsidian Sync (horodatages réécrits, résolution FAT).
