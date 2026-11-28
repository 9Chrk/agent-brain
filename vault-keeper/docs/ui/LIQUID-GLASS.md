# Liquid Glass (style Apple macOS / visionOS)

> Regroupe et finalise les travaux des brouillons **#17** (audit & spécification) et **#18** (fondations matériaux & fenêtre macOS) sur l'architecture courante de Vault Keeper (Vagues 1–4, Cortex 3D Option A).

## Principes directeurs

1. **Opt-in strict (désactivé par défaut)** : le thème **Obsidienne** reste le thème par défaut au premier démarrage. L'utilisateur active Liquid Glass à volonté depuis **Réglages → Apparence → Liquid Glass (Apple)** (ou via `⌘K` → *Activer Liquid Glass*).
   - Clé `localStorage` : `vk.liquid_glass` (`false` par défaut).
   - Attribut racine : `html[data-material="liquid-glass"]` (absent lorsque désactivé → zéro impact CSS/GPU).
2. **Hiérarchie optique « Verre Fumé Obsidienne »** (sombre, Apple Pro / visionOS dark) :
   - **Niveau 0 (Canvas)** : obsidienne profonde `#040507`, faisceaux diagonaux de lumière (`body::before`) que les dalles réfractent, grain fractal SVG inline à 1,4 % ([Grain.tsx](../../app/ui/src/components/Grain.tsx)). Le fond ASCII reste masqué sous le texte (`MASKED` / `MASKED_TEXT`) pour la lisibilité ; ses couleurs suivent `data-material` en direct.
   - **Niveau 1 (Dalles de verre fumé)** : barre latérale, barre d'outils, panneaux, cartes, palette `⌘K`, tiroirs, toasts, dock & inspecteur Cortex, composeur de Recherche. Masse sombre absorbante (`blur(26px) saturate(175%) brightness(0.85)` + teinte noire basse opacité).
   - **Biseau cristal 1 px directionnel** : `border: 1px solid transparent` + double couche `padding-box` / `border-box` (arête spéculaire haut-gauche → côtés sombres → rebond bas-droite), ménisque supérieur, densité d'ombre interne basse et ombre portée nette.
   - **`.content` transparent** : plus de voile intermédiaire ni de *Backdrop Root* Chromium (`overflow` + `border-radius`) ; chaque dalle floute directement le canvas.
   - ⚠️ CSS : dans un `background:` multi-couches, une couleur brute n'est valide que sur la **dernière** couche ; les couches intermédiaires utilisent `linear-gradient(c, c) padding-box`.
3. **Contrôles « titane fumé »** :
   - Bouton principal en cristal titane fumé (fini le bleu vif), segmentés et champs en puits d'onyx encastrés, interrupteur actif en améthyste fumée lumineuse.
4. **Intégration fenêtre macOS (Tauri v2)** :
   - `titleBarStyle: "Overlay"`, `hiddenTitle: true`, `transparent: true`, `windowEffects: { effects: ["sidebar"], state: "followsWindowActiveState" }`, `data-tauri-drag-region` + permission `core:window:allow-start-dragging`.
   - Détection plateforme sans IPC ([platform.ts](../../app/ui/src/platform.ts)) : décalage `padding-left: 84px` sous Tauri macOS pour les feux de signalisation.
5. **Accessibilité** :
   - Respect automatique de `prefers-reduced-transparency: reduce` (surfaces opaques, flou et grain désactivés) et `prefers-reduced-motion: reduce`.
