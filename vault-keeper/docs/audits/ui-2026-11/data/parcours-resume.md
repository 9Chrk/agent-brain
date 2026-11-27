# Parcours UI : résumé

Généré le 2026-11-27T17:37:22.417Z (chromium headless, http://127.0.0.1:1430). 210 captures dans `screens/`.

## Mesures globales

- Disparition du splash (médiane de 4 essais, mouvement normal) : **3087 ms** (essais : 3087, 3008, 2877, 6677)
- Accueil visible (titre « Ton cortex ») : **3092 ms** ; canvas du cortex : **3119 ms** ; FCP : 308 ms

## Par écran

### Accueil (`home`)

- Éléments énumérés : 47 ; cliqués : 32 ; doublons ignorés (au-delà de 3 par type) : 5 ; désactivés : 0.
- Ce qui s'ouvre/change : « Réduire la barre latérale » → écran/onglet changé : « Accueil Cortex » -> « Accueil Accueil ⌘0 Cortex » | « Rechercher » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Rechercher Rechercher ⌘F  » | « Déposer » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Déposer Déposer ⌘1 Fichiers » | « Historique » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Historique Historique ⌘4  » | « Sources » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Sources Sources ⌘5  » | « Aiguillage » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Aiguillage Aiguillage ⌘6  » | « Modèles » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Modèles Modèles ⌘7  » | « Coffres » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Coffres Coffres ⌘8  » | « Réglages » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Réglages Réglages ⌘9 Général » | « Daily/2026-11-26 / OUVRIR » → overlay ouvert : .cx-inspector:not([aria-hidden="true"]) | « Graphe » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Accueil Accueil ⌘0 Graphe » | « Isolé » → écran/onglet changé : « Accueil Accueil ⌘0 Cortex » -> « Accueil Accueil ⌘0 Isolé »
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : « Rechercher ⌘K » : clic impossible : locator.click: Timeout 2500ms exceeded. ; « VPN Local » : clic impossible : locator.click: Timeout 2500ms exceeded.
- Overlays qui ne se ferment pas à Échap : « Daily/2026-11-26 / OUVRIR » (.cx-inspector:not([aria-hidden="true"]))
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (17) : 1440x900: debordement-visible ol.hm-trail « transcript-reunion-12-11 (3).vtt en cours · travail · redact » | 1440x900: debordement-visible li.hm-node.t-live « transcript-reunion-12-11 (3).vtt en cours · travail · redact » | 1024x700: debordement-visible ol.hm-trail « Cours12 (2).pdf en cours · etude · garden Cours9 (2).pdf en  » | 1024x700: debordement-visible li.hm-node.t-live « Cours12 (2).pdf en cours · etude · garden » | 1024x700: tronque-ellipsis span.hm-node-name « Contrat bail Ixelles (4).pdf » | 1024x700: debordement-visible li.hm-node.t-done « TP1 (2).pdf appliqué · etude » | long: debordement-visible ol.hm-trail « TP5 — Introduction détaillée aux notions fondamentales du ch » | long: debordement-visible li.hm-node.t-live « TP5 — Introduction détaillée aux notions fondamentales du ch »
- Mesures : nœuds DOM normal 1440 = 639, 1024 = 662; many = 637; bascule normal/many = ?/? ms

### Rechercher (`search`)

- Éléments énumérés : 18 ; cliqués : 1 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 1.
- Ce qui s'ouvre/change : « Réindexer » → toast : Index mis à jour : 303 notes
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 182, 1024 = 214; many = 182; bascule normal/many = 170/255 ms

### Déposer (`drop`)

- Éléments énumérés : 23 ; cliqués : 7 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : « Chemins » → écran/onglet changé : « Déposer Fichiers » -> « Déposer Chemins » | « Texte » → écran/onglet changé : « Déposer Fichiers » -> « Déposer Texte » | « Voir les règles » → écran/onglet changé : « Déposer Fichiers » -> « Aiguillage  »
- Boutons sans retour visible (1) : « File complète → » (button)
- Clics impossibles (interceptés/masqués) : « File complète → » : clic impossible : locator.click: Timeout 2500ms exceeded.
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (6) : 1440x900: debordement-visible div#:r5:.panel-body « Cours5 (3).pdf en file etude · il y a 2 min TP4 (2).pdf en c » | long: debordement-visible div#:r5:.panel-body « Cours9 — Introduction détaillée aux notions fondamentales du » | long: tronque-ellipsis span.dp-name « Cours9 — Introduction détaillée aux notions fondamentales du » | errors: debordement-visible div#:r5:.panel-body « TP7.pdf en file etude · il y a 26 min TP9 (3).pdf à revoir e » | many: debordement-visible div#:r5:.panel-body « Notes rapides — séance 1 en cours perso · il y a 4 min Cours » | avalanche: debordement-visible div#:r5:.panel-body « Notes rapides — séance 6 en file etude · il y a 4 min Cours5 »
- Mesures : nœuds DOM normal 1440 = 385, 1024 = ?; many = 385; bascule normal/many = 623/554 ms

### À réviser (`review`)

- Éléments énumérés : 22 ; cliqués : 2 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : rien de notable
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 302, 1024 = ?; many = 245; bascule normal/many = 609/609 ms

### En cours (`queue`)

- Éléments énumérés : 353 ; cliqués : 17 ; doublons ignorés (au-delà de 3 par type) : 320 ; désactivés : 0.
- Ce qui s'ouvre/change : « En file900 » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 165 En file900 » | « En cours90 » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 165 En cours90 » | « 24 à réviser » → écran/onglet changé : « En cours 165 Tous248 » -> « À réviser 24  » ; overlay ouvert : .diff | « Terminés » → écran/onglet changé : « En cours 165 Tous248 » -> « Historique  » | « Prioriser » → toast : Priorité augmentée | « Annuler » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 164 Tous247 » ; toast : Annulé | « Prioriser » → toast : Priorité augmentée | « Annuler » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 164 Tous247 » ; toast : Annulé | « Prioriser » → toast : Priorité augmentée | « Annuler » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 164 Tous247 » ; toast : Annulé | « Réessayer » → écran/onglet changé : « En cours 165 Tous248 » -> « En cours 166 Tous248 » ; toast : Relancé | « Purger » → overlay ouvert : [role=alertdialog]
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : « 24 à réviser » (.diff), « Purger » ([role=alertdialog]), « Purger » ([role=alertdialog]), « Purger » ([role=alertdialog])
- Confirmation d'une action destructrice : « Purger » → toasts ["Purgé : 0 écriture(s) annulée(s), archive supprimée"] ; « Purger » → toasts ["Purgé : 0 écriture(s) annulée(s), archive supprimée"] ; « Purger » → toasts ["Purgé : 0 écriture(s) annulée(s), archive supprimée"]
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 5742, 1024 = ?; many = 3610; bascule normal/many = 671/614 ms

### Historique (`history`)

- Éléments énumérés : 70 ; cliqués : 5 ; doublons ignorés (au-delà de 3 par type) : 47 ; désactivés : 0.
- Ce qui s'ouvre/change : rien de notable
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : « 1 h » : clic impossible : locator.click: Timeout 2500ms exceeded.
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (1) : long: tronque-ellipsis span.hist-name « roadmap-q1 (2) — Introduction détaillée aux notions fondamen »
- Mesures : nœuds DOM normal 1440 = 624, 1024 = ?; many = 624; bascule normal/many = 620/606 ms

### Sources (`watch`)

- Éléments énumérés : 28 ; cliqués : 8 ; doublons ignorés (au-delà de 3 par type) : 4 ; désactivés : 0.
- Ce qui s'ouvre/change : « Enregistrer » → toast : Watchers enregistrés (redémarrage des watchers)
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (5) : 1440x900: coupe-hidden input «  » | errors: coupe-hidden input «  » | long: coupe-hidden input «  » | many: coupe-hidden input «  » | avalanche: coupe-hidden input «  »
- Mesures : nœuds DOM normal 1440 = 317, 1024 = ?; many = 317; bascule normal/many = 671/622 ms

### Aiguillage (`routing`)

- Éléments énumérés : 41 ; cliqués : 2 ; doublons ignorés (au-delà de 3 par type) : 9 ; désactivés : 1.
- Ce qui s'ouvre/change : rien de notable
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (5) : 1440x900: coupe-hidden input «  » | errors: coupe-hidden input «  » | long: coupe-hidden input «  » | many: coupe-hidden input «  » | avalanche: coupe-hidden input «  »
- Mesures : nœuds DOM normal 1440 = 385, 1024 = ?; many = 385; bascule normal/many = 604/714 ms

### Modèles (`models`)

- Éléments énumérés : 38 ; cliqués : 14 ; doublons ignorés (au-delà de 3 par type) : 3 ; désactivés : 5.
- Ce qui s'ouvre/change : « Désactiver ollama » → toast : ollama désactivé | « Tester » → toast : ollama répond en 340 ms | « Activer lmstudio » → toast : lmstudio activé | « Désactiver anthropic » → toast : anthropic désactivé | « Tester » → toast : ollama répond en 340 ms | « Désactiver openai » → toast : openai désactivé | « Tester » → toast : ollama répond en 340 ms | « Désactiver claude-code » → toast : claude-code désactivé | « Activer openrouter » → toast : openrouter activé
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 498, 1024 = ?; many = 498; bascule normal/many = 649/652 ms

### Coffres (`vaults`)

- Éléments énumérés : 38 ; cliqués : 17 ; doublons ignorés (au-delà de 3 par type) : 3 ; désactivés : 1.
- Ce qui s'ouvre/change : « Ajouter » → overlay ouvert : .vx-add | « Rapport qualité » → overlay ouvert : .vx-lint | « Jardiner » → toast : 3 fichier(s) mis à jour (annulable) | « Sources » → écran/onglet changé : « Coffres  » -> « Sources  » | « Aiguillage » → écran/onglet changé : « Coffres  » -> « Aiguillage  »
- Boutons sans retour visible (3) : « (sans nom) » (button), « Liens automatiques » (switch), « Instantané git » (switch)
- Clics impossibles (interceptés/masqués) : « (sans nom) » : clic impossible : locator.click: Timeout 2500ms exceeded. ; « Liens automatiques » : clic impossible : locator.click: Timeout 2500ms exceeded. ; « Instantané git » : clic impossible : locator.click: Timeout 2500ms exceeded.
- Overlays qui ne se ferment pas à Échap : « Ajouter » (.vx-add), « Rapport qualité » (.vx-lint)
- Éléments cliquables sans nom accessible : 1 (button.btn)
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (2) : long: tronque-ellipsis code « ~/Library/Mobile Documents/iCloud~md~obsidian/Documents/ULB  » | long: coupe-hidden input.vx-desc «  »
- Mesures : nœuds DOM normal 1440 = 504, 1024 = ?; many = 504; bascule normal/many = 641/620 ms

### Réglages (`settings`)

- Éléments énumérés : 30 ; cliqués : 6 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : « Machine » → écran/onglet changé : « Réglages Général » -> « Réglages Machine » | « Sécurité » → écran/onglet changé : « Réglages Général » -> « Réglages Sécurité »
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 214, 1024 = ?; many = 214; bascule normal/many = 636/661 ms

### Machine (`machine`)

- Éléments énumérés : 22 ; cliqués : 6 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : « Général » → écran/onglet changé : « Réglages Machine » -> « Réglages Général » | « Sécurité » → écran/onglet changé : « Réglages Machine » -> « Réglages Sécurité »
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 361, 1024 = ?; many = 361; bascule normal/many = 10/11 ms

### Sécurité (`audit`)

- Éléments énumérés : 22 ; cliqués : 6 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : « Général » → écran/onglet changé : « Réglages Sécurité » -> « Réglages Général » | « Machine » → écran/onglet changé : « Réglages Sécurité » -> « Réglages Machine »
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (1) : 1024x700: debordement-visible div#:r7:.panel-body « Heure Fournisseur Hôte ↑ octets ↓ octets Empreinte du conten »
- Mesures : nœuds DOM normal 1440 = 4224, 1024 = 4224; many = 5224; bascule normal/many = 9/5 ms

### Configuration guidée (`onboarding`)

- Éléments énumérés : 17 ; cliqués : 1 ; doublons ignorés (au-delà de 3 par type) : 0 ; désactivés : 0.
- Ce qui s'ouvre/change : « Continuer → » → écran/onglet changé : « Où se trouve ton coffre Obsidian ?  » -> « À quoi va servir ton coffre principalement 
- Boutons sans retour visible (0) : aucun
- Clics impossibles (interceptés/masqués) : aucun
- Overlays qui ne se ferment pas à Échap : aucun
- Console (erreurs/avertissements uniques) : aucun
- Débordements/troncatures (0) : aucun
- Mesures : nœuds DOM normal 1440 = 257, 1024 = 257; many = 257; bascule normal/many = ?/? ms

## Clavier

- Ordre de focus (25 Tab) : 1:Réduire la barre latérale → 2:Rechercher ⌘K → 3:Pause → 4:Accueil → 5:Rechercher → 6:Déposer → 7:Activité → 8:À réviser 24 → 9:En cours 165 → 10:Historique → 11:Configuration → 12:Sources → 13:Aiguillage → 14:Modèles → 15:Coffres → 16:Réglages → 17:Cortex de tes coffres : 260 notes. Note focale : Daily/2026-11-26. I ouvre le détail, flèches pour passer aux voisins, R recentre, Espace met la rotation en pause. → 18:Jellyfin → 19:VPN Local → 20:Homelab RPi5 → 21:Backups → 22:Sync Vault → 23:GitHub 9Chrk → 24:Projects → 25:Flex LIC
- Tab sans indicateur de focus visible : 6 (18: button Jellyfin ; 19: button VPN Local ; 20: button Homelab RPi5 ; 21: button Backups ; 22: button Sync Vault ; 23: button GitHub 9Chrk)
- Palette ⌘K : ouverture {"overlay":{"[role=dialog]":1,"[role=listbox]":1,".palette":1},"focus":"input:"}, Échap ferme : true, Ctrl+K ouvre : true, clic fond ferme : true; options après « cours » : 1; après Entrée : {"ecran":"En cours 165","h1":"En cours\nEn cours","overlay":{},"toasts":[]}
- ⌘⇧P : {"avant":"Pause","apres":"Reprendre","toasts":["Appliqué : TP1 (2).pdf","Appliqué : attestation-assurance-habitation (4).pdf"]}
- ⌘0..9/F : Meta+0→Accueil (attendu home) ; Meta+1→Déposer (attendu drop) ; Meta+2→À réviser 24 (attendu review) ; Meta+3→En cours 162 (attendu queue) ; Meta+4→Historique (attendu history) ; Meta+5→Sources (attendu watch) ; Meta+6→Aiguillage (attendu routing) ; Meta+7→Modèles (attendu models) ; Meta+8→Coffres (attendu vaults) ; Meta+9→Réglages (attendu settings) ; Meta+f→Rechercher (attendu search)
- ⌘B : {"largeur_nav_avant":228,"apres":52,"capture":"clavier__barre-laterale-reduite.webp"}
- Cortex touche I : {"inspecteur_ouvert_par_I":true,"capture":"clavier__cortex-inspecteur.webp","echap_ferme":true}

## Onboarding (vaults=0)

- 24 étapes capturées ; dernière : écran final NON atteint 

  - étape 1 : Où se trouve ton coffre Obsidian ? 
  - étape 2 : À quoi va servir ton coffre principalement ? 
  - étape 3 : Quelle organisation de dossiers veux-tu ? 
  - étape 4 : Quel moteur d'IA veux-tu utiliser ? 
  - étape 5 : Quel modèle local utiliser ? 
  - étape 6 : Par défaut, tes notes sont plutôt… 
  - étape 7 : Quel niveau d'automatisation ? 
  - étape 8 : Quels types de fichiers vas-tu déposer ? 
  - étape 9 : Un dossier à surveiller ? 
  - étape 10 : Langue des notes générées ? 
  - étape 11 : Budget mensuel maximum pour les IA cloud ? 
  - étape 12 : Un besoin que ces options ne couvrent pas ? 
  - étape 13 : Ton cortex 
  - étape 14 : Déposer
Déposer 
  - étape 15 : Déposer
Déposer 
  - étape 16 : Déposer
Déposer 
  - étape 17 : Déposer
Déposer 
  - étape 18 : Déposer
Déposer 
  - étape 19 : Déposer
Déposer 
  - étape 20 : Déposer
Déposer 
  - étape 21 : Déposer
Déposer 
  - étape 22 : Déposer
Déposer 
  - étape 23 : Déposer
Déposer 
  - étape 24 : Déposer
Déposer 

## Scénario avalanche

Accueil saturé d'échecs (`?scenario=avalanche`) : ≈ 900 en attente, ~90 en cours, ~210 en échec, rafale de 17 échecs récents en tête de `listJobs`, moteur en pause globale, nouvel échec toutes les ~2 s.

### Accueil 1024x700

- État : En pause — l'IA attend, la conversion continue. ; boutons pause/reprise : ["Reprendre"] ; compteurs : À réviser 24 ton accord est attendu | En cours 151 ≈ 15,0 M tok en attente | Appliqués aujourd'hui 22 80 en échec
- Fil Activité : 8 ligne(s), dont 8 d'échec ; lignes tronquées : 0
  - `hm-node t-fail` Cours4.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours4.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours3.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours3.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours2.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours2.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours1.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours1.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours2.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours2.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours3.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours3.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours4.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours4.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours5.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours5.pdf Error in pixRead: image file not f
- Barre du bas : ·18:37 Échec : Cours4.pdf ·18:37 Échec : Cours4.pdf — tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours4.pdf Error in pixRead: image file not found ·18:37 Échec : Cours3.pdf ·18:37 Échec : Cours3.pdf — tesseract : Error in pixReadStream: Pdf reading is n

### Accueil 1440x900

- État : En pause — l'IA attend, la conversion continue. ; boutons pause/reprise : ["Reprendre"] ; compteurs : À réviser 24 ton accord est attendu | En cours 152 ≈ 15,0 M tok en attente | Appliqués aujourd'hui 22 79 en échec
- Fil Activité : 8 ligne(s), dont 8 d'échec ; lignes tronquées : 0
  - `hm-node t-fail` Cours3.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours3.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours2.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours2.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours1.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours1.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours2.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours2.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours3.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours3.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours4.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours4.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours5.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours5.pdf Error in pixRead: image file not f
  - `hm-node t-fail` Cours6.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours6.pdf Error in pixRead: image file not f
- Barre du bas : ·18:37 Échec : Cours3.pdf ·18:37 Échec : Cours3.pdf — tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours3.pdf Error in pixRead: image file not found ·18:37 Échec : Cours2.pdf ·18:37 Échec : Cours2.pdf — tesseract : Error in pixReadStream: Pdf reading is n

### Interactions

- clic_ligne_echec : {"ligne":"Cours5.pdf échec · etude tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB -","h1":"Ton cortex","toasts":["Échec : Cours5.pdf","Échec : Cours5.pdf — tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Cours5.pdf Error in pixRead: image file not found","Échec : Cours4.pdf"],"titre_attr":"Voir sa note dans le cortex"}
- reprendre : {"etat":"148 fichier(s) en route vers tes coffres","bouton_apres":["Pause"]}
- n_en_echec : {"libelle":"Appliqués aujourd'hui 22 78 en échec","h1_apres":"Historique\nHistorique"}

Captures : `home__avalanche__1024x700.webp`, `home__avalanche__1440x900-2x.webp`, `home__avalanche__fil-activite.webp`, `home__avalanche__barre-du-bas.webp`, `home__avalanche__clic-ligne-echec.webp`, `home__avalanche__apres-reprendre.webp`, `home__avalanche__clic-n-en-echec.webp`

## Requêtes réseau externes

- aucune vers un hôte autre que 127.0.0.1/localhost
