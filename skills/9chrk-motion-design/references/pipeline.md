# Pipeline : commandes exactes

`<skill>` = dossier du skill motion-reel (affiché à son chargement). Lancer depuis le dossier qui contient le
film (ex. `~/Documents/ChatGPT/9chrk-motion-design-prototype/`). `export PATH=/opt/homebrew/bin:$PATH`.

## Démarrer
```bash
node <skill>/scripts/scaffold.mjs <film> --title "..." --duration 45 --formats 16x9
cp -R ~/.claude/skills/9chrk-motion-design/assets/template/. <film>/   # gabarit LIC (puis changer le récit)
node <skill>/scripts/reference.mjs <video_reference.mp4> <film>        # rythme de la référence
uv run <skill>/scripts/beats.py <film> --synth --bpm 120 --tonic D --mode minor   # grille provisoire
```
Le gabarit importe `timing_vo.js` (écrit par `vo_place.py`) : avant la voix, créer
`export const PLACED = {};` dans `<film>/timing_vo.js`.

## Captures de l'app (banc d'aperçu, données simulées)
Lancer le serveur d'aperçu de l'app, capturer en Playwright headless (`deviceScaleFactor: 2`, viewport 1920×1080),
lire les styles via `getComputedStyle` en parcourant les `shadowRoot`, puis **arrêter le serveur**
(`lsof -ti:<port> | xargs kill`).

## Contrôle image
```bash
node <skill>/scripts/render.mjs --film <film> --contact --every 3 --noblur      # planche-contact
node <skill>/scripts/render.mjs --film <film> --at 20.8,43 --noblur             # images fixes
node <skill>/scripts/render.mjs --film <film> --video-only --noblur --fps 30    # brouillon rapide (~3 min)
```

## Voix
```bash
uv run <film>/audio/vo_align.py <film>/audio/vo_fish.wav
uv run <film>/audio/vo_place.py            # -> audio/vo.wav + timing_vo.js
```

## Son
```bash
node <film>/audio/events.mjs && MOTION_REEL_SKILL=<skill> uv run <film>/audio/score.py
MOTION_REEL_SKILL=<skill> uv run <film>/audio/mixdown.py      # -> audio/mix.wav + mix_nosfx.wav
node <skill>/scripts/render.mjs --film <film> --hits && uv run <skill>/scripts/sync.py <film>
uv run <film>/audio/vo_check.py <film>/audio/mix.wav
```

## Final
```bash
node <skill>/scripts/render.mjs --film <film> --format 16x9 --video-only        # 60 fps, flou de mouvement
ffmpeg -i out/<film>/video_16x9.mp4 -i <film>/audio/mix.wav -c:v copy -c:a aac -b:a 320k -shortest final.mp4
ffmpeg -i out/<film>/video_16x9.mp4 -i <film>/audio/mix_nosfx.wav -c:v copy -c:a aac -b:a 320k -shortest final_sans_sfx.mp4
node <skill>/scripts/render.mjs --film <film> --poster 39
ffprobe -v error -show_entries format=duration:stream=codec_name,r_frame_rate,pix_fmt final.mp4
```
Vérifier : durée, 60 fps, yuv420p, audio présent ; extraire une image du MP4 encodé. Version web légère
(CRF plus haut) pour le site, servie en `<video preload="none" poster=…>`.
