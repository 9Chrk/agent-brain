---
name: 9chrk-motion-design
description: Workflow complet et éprouvé de Jawad (9chrk) pour produire une vidéo motion design de présentation d'app (promo, démo produit, lancement, teaser) — animation en code (moteur motion-reel), personnages et UI reconstruits en code, VFX (lumière, optique), voix off (ElevenLabs ou Fish Audio, voix homme charismatique), partition et SFX sur mesure non génériques, mix mesuré, ffmpeg. À utiliser dès que l'utilisateur parle de vidéo de présentation, motion design, promo d'app, teaser, démo animée, vidéo de lancement, vidéo pour le site, Remotion, HyperFrames, voix off, ou sound design pour une vidéo, même sans nommer ce skill.
---

# 9chrk-motion-design

Voie retenue : **E, hybride** — motion écrit en code (rendu déterministe, image par image), voix off générée
(ElevenLabs, sinon Fish Audio), partition + SFX sur mesure synthétisés et calés sur les événements de l'image,
mix statique mesuré, ffmpeg. L'UI montrée est celle du vrai produit ; les fragments reconstruits en code
reprennent ses couleurs mesurées.

Projet de référence (vidéo LIC Booking « Pendant que tu dors », 45 s, validée et en ligne le 18 nov. 2026) :
`~/Documents/ChatGPT/9chrk-motion-design-prototype/lic-launch/`. Gabarit copié dans `assets/template/`
(même code, utilisable si le prototype a disparu). Note Obsidian : `02-Architecture/skill-9chrk-motion-design`.

## Fichiers de référence (lire au bon moment)
- `references/setup.md` — prérequis, installation, vérification (avant tout).
- `references/choix-moteur.md` — motion-reel par défaut ; quand Remotion / HyperFrames.
- `references/image-finition.md` — typo façon Insyder, yeux, personnages, lumière, optique, coupes (avant de coder les scènes).
- `references/voix-off.md` — ElevenLabs, Fish Audio (balises, prises multiples), alignement, placement, contrôle (avant l'étape audio).
- `references/sfx.md` — partition + SFX sur mesure, mix statique et ses réglages chiffrés (avant le son).
- `references/pipeline.md` — commandes exactes, de la capture au MP4 final (pendant toute la production).

## Workflow (ordre éprouvé)

1. **Brief en un seul tour** : produit + URL, durée (30 s–1 min, défaut 45 s), format (16:9 défaut), ton,
   message en une phrase, 2-3 vidéos de référence (Jawad aime Insyder : typo cinétique, UI réelle, curseurs).
   Pré-remplir avec Obsidian `02-Architecture/gouts-design-jawad` ; ne pas reproposer ce qui a été rejeté.
2. **Analyser la référence** : `reference.mjs` de motion-reel (plans, rythme, `cuts.json`) → `docs/style_guide.md`
   en valeurs mesurables (durée médiane de plan, tailles de texte, easing), pas en adjectifs.
3. **Assets réels** : captures 2x depuis un banc d'aperçu à données simulées (jamais le compte réel de
   l'utilisateur), couleurs lues dans le DOM (`getComputedStyle`, en parcourant les `shadowRoot`), polices et
   logo de la marque. Mention discrète « Interface réelle · données de démonstration » sur les plans d'UI.
4. **Récit** : un contraste avant/après fort (ex. nuit/rouge/angoisse → jour/bleu/calme), une signature
   visuelle qui boucle (ex. 3 blocs réservés → 3 barres du logo). Promesses marketing : c'est Jawad qui
   tranche le wording ; jamais de chiffre inventé à l'écran.
5. **Script VO** (~2,5 mots/s, une idée par phrase) + **shot list** (temps, asset, mouvement, transition, son).
   STOP : faire valider script + storyboard.
6. **Brouillon muet** sur timings estimés (30 fps, sans flou) : c'est le vrai point de validation visuelle —
   Jawad valide sur un rendu, pas sur une description. Envoyer le MP4 (SendUserFile).
7. **Audio d'abord pour la suite** : générer la voix, l'aligner (Whisper), la placer phrase par phrase sur les
   cibles de `timing.js` (sans accélérer > 1,1x), recaler toute l'image sur les mots mesurés.
8. **Retravailler les scènes** selon les retours (ex. acte 1 « plus alarmiste avec des yeux »).
9. **Partition + SFX sur mesure** depuis les événements exportés de l'image (`events.mjs` → `score.py`),
   puis mix statique (`mixdown.py`).
10. **Boucle de critique** (≥ 3 tours, viser ≥ 8 partout) : accroche · lisibilité mobile · mouvement · variété ·
    marque · son. Noter chaque tour dans `docs/critique.md` (3 pires points → corrections → re-mesure).
11. **Rendu final** 60 fps avec flou, -14 LUFS / -1 dBTP, jumeau sans SFX, poster, version légère pour le
    web ; copie dans `~/Desktop/<Projet>-video-drafts/`. Intégration site : `<video preload="none" poster>`.
12. **Livraison** : chemins, scores du dernier tour, ce qui reste ; dire clairement que le son est vérifié par
    mesure (Whisper sur le mix, `sync.py`) et que Jawad doit l'écouter.

## Architecture du code (à reproduire)
```
<film>/timing.js       SOURCE UNIQUE des temps (beats, 120 bpm) : TARGET (où l'image veut chaque phrase),
                       VO = TARGET + PLACED (timing_vo.js écrit par vo_place.py : at + w = beat de chaque mot),
                       S = bornes des scènes. Rien n'est minuté ailleurs.
<film>/film.js         aiguillage des scènes + HITS + post (grain, bloom, aberration)
<film>/lib/kit.js      mots cinétiques, curseur, icônes en tracés, UI reconstruite, couleurs mesurées
<film>/lib/eye.js      œil humain paramétrique (ouverture, regard, pupille, veines, reflet d'écran, sourcil)
<film>/scenes/*.js     une scène par fichier ; exporte aussi les instants que le son doit voir (tickAt, snoreAt, mineAt…)
<film>/audio/          script.txt, vo_*.py, events.mjs, score.py, mixdown.py, vo.wav, music.wav, sfx.wav, mix*.wav
<film>/docs/           style_guide.md, shotlist.md, critique.md, HANDOFF.md
```

## Règles de qualité (ce qui distingue du template)
- Bannir : titre centré sur dégradé, fondus partout, lueurs sur l'UI, bobbing, rebond élastique par défaut,
  particules génériques, **pavés de texte surlignés (« sous-titres TikTok »)**, texte trop gros, faux écrans
  d'un concurrent, dashboards inventés.
- Exiger : UI réelle ou reconstruite à l'identique, un monde visuel unique, un accent par image, un
  événement neuf toutes les 2-4 s, première image de chaque cut déjà composée, 300-600 ms de calme avant
  une révélation, une caméra qui vit, son calé sur un événement visible.
- Détails chiffrés (typo, yeux, lumière, optique) : `references/image-finition.md`.

## Pièges connus
- Voix posée après l'animation → tout à recaler : audio d'abord dès le brouillon validé.
- `Infinity` dans un calcul d'opacité/durée → `NaN` → élément invisible : valeur finie (1e9).
- Cut sur image vide : lancer l'élément suivant 1 à 1,3 temps avant la coupe.
- Vignettage rouge en `source-over` = image lavée en rose et UI blanchie : `multiply` (+ `screen` pour les
  éclats), et dessiné SOUS l'UI ; sur fond noir le `multiply` ne se voit pas → liseré coloré dédié.
- Un impact sonore sur une plosive masque le mot (« Partie » entendu « T'arri ») : impact 75 ms avant le mot,
  choc ~50 ms après, sur la voyelle.
- Ducking = effets étouffés et pompage (refusé par Jawad) : mix statique.
- Sigle lu comme un mot par le TTS (« LIC » → « lik ») : l'écrire « L.I.C. » dans le texte TTS ; vérifier
  au Whisper (« League Booking » = mal prononcé).
- Connecteur « connecté » mais tous les appels échouent : ne pas boucler ; nouvelle session ou Fish Audio.
- Crédits ElevenLabs/Fish : une génération à la fois, jamais relancer pour « réessayer ».
- Captures d'une app userscript : shadow DOM ; arrêter tout serveur d'aperçu lancé.
- Ne jamais demander de clé API dans le chat ; ne jamais toucher au dépôt du produit pour la vidéo.
