# Critique — LIC Booking « Pendant que tu dors »

Scores 1-10 : accroche · lisibilité mobile · qualité du mouvement · variété · fidélité à la marque · sync son.
Acte 1 retravaillé sur timings PROVISOIRES (VO pas encore reçue) ; son pas encore construit.

## Tour 1 — acte 1 « yeux » (18 nov.)
Scores : accroche 8 · lisibilité 7 · mouvement 7 · variété 8 · marque 6 · son —
Pires points :
1. Vignettage rouge en `source-over` : lave l'image en rose, blanchit la grille (effet « lueur sur l'UI »).
2. Cils trop épais et trop rares sur l'œil géant (araignée) ; fermés, ils pointent vers le haut.
3. Le cut sur « Ils sont tous là » arrive sur un cadre presque noir (bandes encore en vol).
Corrections : vignettage en `multiply` + éclat `screen` au tic ; cils fins et nombreux au-delà de 420 px,
pendants quand la paupière se ferme ; bandes lancées 1,1 temps avant le cut (2-3 déjà posées).

## Tour 2
Scores : accroche 9 · lisibilité 8 · mouvement 8 · variété 8 · marque 7 · son —
Pires points :
1. Le spinner reflété dans les pupilles (« Ça rame ») illisible : reflet trop petit.
2. Grille de la ruée : bande grise (dégradé de nuit sur la carte) + teinte rose (vignettage par-dessus l'UI).
3. « Le doigt sur la souris » : « souris » n'a pas le temps d'apparaître avant 08:00 (timing provisoire).
Corrections : reflet ×1,55 (×1,3 sur la paire) ; vignettage dessiné SOUS la carte pendant la ruée,
dégradé de nuit seulement pendant la poussée ; 3 → reporté au recalage VO (mot par mot mesuré).

## Tour 3
Scores : accroche 9 · lisibilité 8 · mouvement 8 · variété 9 · marque 8 · son —
Pires points restants :
1. Sur fond noir, le `multiply` ne montre aucun rouge : ajout d'un liseré rouge sang (`glow`) sur le mur
   d'yeux et la ruée.
2. Petite horloge rouge du coin peu lisible au téléphone (secondaire, assumé).
3. Poussée vers la case : dégradé gris boueux au centre de la grille (hérité du v1 validé) — à revoir si
   Jawad le remarque.

## Tour 4 — film entier sur la vraie voix (Fish « Morpheus », `audio/vo_fish.wav`) + partition/SFX sur mesure
Image recalée sur la prise : 08:00 sur « 8 heures » (temps 17), « Partie » 31,5, dormeur 35, logo 77,2.
Son vérifié PAR MESURE (pas à l'oreille) : mix -14,1 LUFS / -1,3 dBTP ; sync.py 17/20 accents à ≤ 20 ms
(médiane 4 ms ; manquants : 35 = coupe volontairement muette, 6 et 24,5 à -27/-23 ms) ; ronflements à
±50 ms de `snoreAt(k)` ; notes de verre à ≤ 2 ms de `mineAt(i)` ; Whisper sur le mix : 76/80 mots.
Scores : accroche 9 · lisibilité 8 · mouvement 8 · variété 9 · marque 8 · son 8
Pires points :
1. « Partie » entendu « T'arri » dans le mix : le clic de perte + le choc masquent le P. → case et clic 75 ms
   avant le mot, choc 50 ms après (sur la voyelle) ; re-mesuré : « Partie » entendu.
2. Cut vers « La veille » : premier cadre vide (fenêtre encore en vol). → fenêtre lancée 1,3 temps avant.
3. « LIC » prononcé « lik » par la prise (Whisper : « League Booking », 2 fois). Choix de Jawad : garder,
   ou regénérer ces 2 phrases avec une graphie phonétique (« L.I.C. » / « èl-i-cé »).

## Tour 5 — finition après retour de Jawad (« le texte fait sous-titres TikTok », « plus travaillé »)
Corrections :
- Typo refaite façon Insyder : plus de pavés surlignés ; mot-clé en couleur (dégradé doux rouge / bleu),
  graisse 560, tailles 44-76 px (au lieu de 96-150), centré sur les plans d'yeux, entrée et sortie par mise au
  point (flou → net, légère montée), 80 ms d'avance sur la voix.
- Fond « un seul monde » : grille fine qui s'efface vers les bords (clair et sombre), comme la référence.
- Lumière : bloom sur les hautes lumières (horloge dans l'œil, 08:00, yeux ; jamais sur l'UI), lumière d'écran
  froide sur les visages qui scintille à chaque clic, ligne humide sur les paupières, nuit bleutée + rayon de lune
  par la fenêtre (meneau compris), rayon de soleil chaud au réveil, halo bleu derrière le logo.
- Optique : mise au point (flou → net en ~0,1 s) à chaque coupe, aberration chromatique décroissante sur les
  impacts (08:00, case perdue, « Partie », logo), caméra tenue à la main sur les plans d'yeux, grain.
- Carte de fin : logo + nom centrés.
Scores : accroche 9 · lisibilité 9 · mouvement 8 · variété 9 · marque 9 · son 8
Restent (prochaine passe) :
1. Poussée vers la case perdue : dégradé gris au centre de la grille, un peu boueux.
2. L'aberration sur « Partie. » rend le mot flou ~0,15 s au moment où il apparaît.
3. « LIC » prononcé « lik » (choix de Jawad).
