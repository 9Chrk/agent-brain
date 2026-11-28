# Liquid Glass (style Apple macOS / visionOS)

> Regroupe et finalise les travaux des brouillons **#17** (audit & spécification) et **#18** (fondations matériaux & fenêtre macOS) sur l'architecture courante de Vault Keeper (Vagues 1–4, Cortex 3D Option A).

## Principes directeurs

1. **Opt-in strict (désactivé par défaut)** : le thème **Obsidienne** reste le thème par défaut au premier démarrage. L'utilisateur active Liquid Glass à volonté depuis **Réglages → Apparence → Liquid Glass (Apple)** (ou via `⌘K` → *Activer Liquid Glass*).
   - Clé `localStorage` : `vk.liquid_glass` (`false` par défaut).
   - Attribut racine : `html[data-material="liquid-glass"]` (absent lorsque désactivé → zéro impact CSS/GPU).
2. **Hiérarchie optique à un seul flou** :
   - **Niveau 0 (Canvas)** : fond bleu-nuit graphite `#06080f`, 3 halos atmosphériques calmes et grain fractal SVG inline à 1,4 % ([Grain.tsx](../../app/ui/src/components/Grain.tsx), monté uniquement en mode Liquid Glass).
   - **Niveau 1 (Verre flottant)** : barre latérale flottante, barre d'outils en pilule, palette `⌘K`, tiroirs (Notifications, lecteur Markdown `NoteDrawer`), toasts, dock pilule & inspecteur Cortex, composeur de Recherche. Un seul `backdrop-filter: blur(30px) saturate(195%)` par pile, avec ménisque spéculaire supérieur (`inset 0 1px 0`) et reflet au pointeur.
   - **Niveau 2 (Surfaces satinées)** : zone de contenu, panneaux, cartes et formulaires en verre satiné translucide **sans double `backdrop-filter`**, pour garantir des contrastes AA/AAA et un défilement fluide à 60 fps.
3. **Contrôles natifs façon macOS** :
   - Bouton principal en bleu système Apple lumineux (`#0a84ff`) avec reflet spéculaire supérieur (remplace le bloc blanc pur en mode verre).
   - Interrupteurs pilules iOS/macOS (`#30d158`), contrôles segmentés en verre élevé, champs de saisie en puits translucides avec anneau de focus bleu Apple.
4. **Intégration fenêtre macOS (Tauri v2)** :
   - `titleBarStyle: "Overlay"`, `hiddenTitle: true`, `transparent: true`, `windowEffects: { effects: ["sidebar"], state: "followsWindowActiveState" }`, `data-tauri-drag-region` + permission `core:window:allow-start-dragging`.
   - Détection plateforme sans IPC ([platform.ts](../../app/ui/src/platform.ts)) : décalage `padding-left: 84px` sous Tauri macOS pour les feux de signalisation.
5. **Accessibilité** :
   - Respect automatique de `prefers-reduced-transparency: reduce` (surfaces opaques, flou et grain désactivés) et `prefers-reduced-motion: reduce`.
