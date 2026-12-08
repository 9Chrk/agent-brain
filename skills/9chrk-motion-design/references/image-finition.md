# Finition image : typo, yeux, personnages, lumière, optique, coupes

Valeurs validées sur le gabarit de démonstration (critique tours 1-5, retours utilisateur). Code : `assets/template/`.

## Typo cinétique façon Insyder (`lib/kit.js` → `words()`)
- Un mot à la fois, déclenché sur l'instant MESURÉ du mot dans la voix, **80 ms d'avance**.
- Entrée par mise au point : flou → net (~0,1 s) + petite montée + opacité ; sortie par le même flou.
- **Jamais de pavé surligné** : le mot clé est en COULEUR (dégradé doux rouge alarme sur sombre, bleu marque
  sur clair). Les pavés font « sous-titres TikTok » (rejeté).
- Tailles sobres : 44-76 px en 1080p, graisse 560, interlettrage -2 % ; centré quand le texte est seul à
  l'écran ; 96-150 px était trop gros (rejeté).
- Deux faces : sans-serif de la marque (Inter) partout ; serif italique (New York / Newsreader) seulement pour
  les mots « premium » (« tu dors », « confirmé », signature).
- Glyphes hors Latin de base (✓, flèches) : dessinés en tracés, pas en texte.

## Yeux (`lib/eye.js`) : l'angoisse en gros plan
Paramètres : `open` 0 → 1,4 (terreur, sclère visible au-dessus de l'iris), `look` (saccades), `pupil` 0,2 tête
d'épingle → 0,65 dilatée, `veins` (injecté), `reflect(ctx)` (l'écran reflété sur la cornée), `brow`.
Plans qui ont marché :
1. Ouverture : l'horloge plein cadre est en fait le **reflet dans une pupille** → dézoom log jusqu'à l'œil
   injecté de sang ; secousse à chaque seconde.
2. Mur de 5 paires d'yeux (peaux et iris variés) qui fixent la même chose, presque synchrones.
3. Une paire plein cadre : pupilles qui suivent le curseur meneur ; juste avant l'heure H tout se fige, pupilles
   en tête d'épingle, puis ça claque.
4. Le spinner qui tourne DANS les pupilles (reflet ×1,3-1,55 sinon illisible).
5. Raccord : un œil vaincu se ferme → la paupière fait la transition vers la scène suivante.
Détails : cils fins et nombreux au-delà de 420 px (épais et rares = araignée), pendants quand la paupière se
ferme ; ligne humide sur les paupières ; clignements nerveux.

## Personnages dessinés en code (`scenes/bedroom.js`)
- Une fonction `breath(u)` pilote tout : couverture qui monte, tête, bouche qui s'ouvre, bulles « z/Zz/Zzz »
  nées à l'expiration ; le son (ronflement) lit la même fonction (`snoreAt(k)`).
- Le décor raconte le temps : fenêtre nuit → jour (étoiles, lune qui se couche, soleil), réveil sur la table
  de nuit (02:14 → 08:00 → 08:47), téléphone qui s'allume à l'heure H pendant que le personnage dort encore.
- Réutiliser le même dessin en carte (`roomCard`) pour les plans partagés.

## UI : réelle + reconstruite
- Réelle (captures 2x) comme décor ou preuve ; reconstruite en code (couleurs/rayons/tailles lus dans le
  DOM) quand il faut animer (cases qui changent d'état, carte qui se remplit, switch qui s'arme).
- Ne reconstruire que des fonctions qui existent vraiment ; données de démonstration seulement.

## Lumière (jamais sur l'UI)
- Bloom sur les hautes lumières seulement (horloge dans l'œil, « 08:00 », yeux) ; jamais sur les cartes d'UI.
- Lumière d'écran froide sur les visages, qui scintille à chaque clic ; nuit bleutée + rayon de lune par la
  fenêtre (meneau compris) ; rayon de soleil chaud au réveil ; halo de marque derrière le logo.
- Vignettage d'alarme : `multiply` + éclat `screen` au tic, dessiné SOUS l'UI ; sur noir, liseré coloré.
- Fond « un seul monde » : grille fine qui s'efface vers les bords (clair comme sombre).

## Optique / caméra
- Mise au point (flou → net ~0,1 s) à chaque coupe.
- Aberration chromatique décroissante sur les impacts (heure H, perte, mot choc, logo) — attention : elle
  floute le mot ~0,15 s s'il apparaît au même instant ; décaler le mot ou l'aberration.
- Caméra tenue à la main (bruit seedé) sur les plans d'yeux ; zooms en espace log ; grain fin en `post()`.
- Secousse décroissante sur les impacts (`shake`).

## Coupes
- La première image après la coupe est déjà composée : lancer l'élément suivant 1 à 1,3 temps avant.
- Gros changements sur les temps forts ; un vrai silence (≈1,5 s) avant la bascule émotionnelle.
- Poussée vers un détail : éviter le dégradé gris « boueux » au centre (reste à corriger sur le gabarit).
