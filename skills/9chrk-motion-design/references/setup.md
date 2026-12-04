# Prérequis et diagnostic

Installés sur le Mac de Jawad depuis le 18 nov. 2026 (Homebrew) : `ffmpeg`/`ffprobe` 9, `uv`, `pnpm` ; `node` 26
(nvm) ; Playwright + Chromium dans le dossier du projet vidéo. Les scripts Python (`uv run`) installent leurs
dépendances eux-mêmes (librosa, faster-whisper…). Réinstaller seulement si la vérification échoue, et avec
l'accord de Jawad.

## Vérification
```bash
export PATH=/opt/homebrew/bin:$PATH
for c in node pnpm ffmpeg ffprobe uv python3; do printf "%s: " $c; command -v $c || echo MISSING; done
ffmpeg -hide_banner -encoders | grep -E "libx264|aac"
```

## Installation (si besoin)
```bash
HOMEBREW_NO_AUTO_UPDATE=1 brew install ffmpeg uv pnpm
```
Dans le dossier du projet vidéo (jamais dans le dépôt du produit) :
```bash
npm init -y && npm i -D playwright && npx playwright install chromium
```

## Notes
- Rendu 3D : GPU Metal sur M1 ; « SwiftShader » = logiciel (≈ 80x plus lent).
- motion-reel lit `<film>/` et écrit `out/<film>/` relativement au dossier courant.
- Polices locales utiles : Inter variable (`~/Library/Application Support/obsidian/.../InterVariable.woff2`
  ou Google Fonts), New York (`/System/Library/Fonts/NewYork.ttf`).
- Rendu complet 45 s : ~3 min en brouillon 30 fps sans flou ; nettement plus en 60 fps avec flou (lancer en
  arrière-plan).
