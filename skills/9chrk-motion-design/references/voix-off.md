# Voix off : génération, alignement, placement, contrôle

Choix recommandé : voix masculine charismatique, française, **mi-percutante mi-premium**.

## 1. Générer
### ElevenLabs (connecteur claude.ai, d'abord)
- `voice_id` uniquement depuis `creative_list_voices` (`languages: ["fr"]`, `gender: "male"`) ou l'utilisateur.
- Tester d'abord un appel simple ; s'il échoue (« Tool execution failed » alors que le connecteur est
  « connecté »), ne pas boucler : nouvelle session, sinon Fish Audio.
- Crédits : une génération à la fois, jamais relancer pour « réessayer ».

### Fish Audio (repli éprouvé, voix « Morpheus »)
Option retenue : **l'utilisateur génère lui-même la prise sur fish.audio** (il choisit la voix à l'oreille) et dépose
le fichier ; l'agent transcrit et recale. Autres options possibles : variable `FISH_API_KEY` lue par un script
sans jamais l'afficher, ou serveur MCP Fish. Ne jamais demander de clé dans le chat.
Script avec balises audio (une balise d'émotion par phrase, `[pause]` et « … » pour les silences voulus) :
```text
[tense] 7 h 59.
[whispering] Ils sont tous là. Les yeux sur l'écran. Le doigt sur la souris.
[urgent] 8 heures !
[fast] Ça clique. Bloc par bloc. [frustrated] Ça rame.
[tense] Et la salle que tu voulais ? [pause] [disappointed] Partie.
[pause] [calm] Pendant ce temps… [soft] toi, tu dors.
[confident] La veille, tu dis à D.M.O. Booking ce que tu veux. Une salle. Une heure. [smiling] C'est tout.
[confident] À l'ouverture, il réserve pour toi. En quelques secondes. [proud] Avant tout le monde.
[soft] Tu te réveilles. [satisfied] C'est confirmé.
[pause] [warm] D.M.O. Booking. Réserve pendant que tu dors.
```
- Si une balise est prononcée, la retirer. Vérifier l'accent français (« Bloc par bloc », « Réserve »).
- Écrire les sigles lettre par lettre (« D.M.O. ») : sinon un sigle risque d'être lu comme un mot.
- Plusieurs prises acceptées : les convertir et les concaténer (48 kHz mono, 0,6 s de silence entre) :
```bash
ffmpeg -i prise1.mp3 -ar 48000 -ac 1 audio/vo/take1.wav
ffmpeg -i prise2.mp3 -ar 48000 -ac 1 audio/vo/take2.wav
ffmpeg -i audio/vo/take1.wav -f lavfi -t 0.6 -i anullsrc=r=48000:cl=mono -i audio/vo/take2.wav -filter_complex "[0][1][2]concat=n=3:v=0:a=1" audio/vo_fish.wav
```

## 2. Aligner (`audio/vo_align.py`, faster-whisper)
`uv run <film>/audio/vo_align.py <film>/audio/vo_fish.wav` → `audio/vo_words.json` (mot, ligne du script,
t0/t1, score), imprimé à côté du script : chaque mot, et le nom de marque, doit être réellement dit. Un mot
faux se signale à l'utilisateur (on ne le masque pas).

## 3. Placer (`audio/vo_place.py`)
Chaque phrase (= une entrée de `timing.js`) est découpée aux bornes alignées (pré-roll court, queue en fondu)
et posée pour que son attaque tombe sur sa cible `TARGET` (au demi-temps). Une phrase qui chevaucherait est
poussée plus tard (imprimé) ; `--move clé=beat` force une cible. Écrit `audio/vo.wav` (temps du film) et
`timing_vo.js` (`at` + `w` = beat de chaque mot) → l'image se recale toute seule.
Prise trop longue : raccourcir les pauses (garder les silences dramatiques), sinon allonger le film ; ne pas
accélérer au-delà de 1,1x ; réécrire plutôt que presser.

## 4. Contrôler (`audio/vo_check.py`)
Transcrire le MIX final (musique + SFX sous la voix) et le comparer mot à mot au script : objectif 100 %
hors défaut de prise connu (réf. démo : 78/80). Si un mot disparaît sous un impact : déplacer
l'impact (voir sfx.md), pas monter la voix.
