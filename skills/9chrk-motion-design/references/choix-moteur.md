# Choix du moteur de motion

| Moteur | Quand | Limites |
|---|---|---|
| **motion-reel** (canvas déterministe, défaut) | Sync son/image mesurée, boucle de critique intégrée, 3D optionnelle, plusieurs formats | SFX/musique synthétisés par défaut (on les remplace/complète ici) |
| **Remotion** (skill officiel `remotion:*`) | Production réutilisable en React, Lottie, Remotion Studio pour prévisualiser | Licence payante pour une entreprise au-delà d'un petit seuil ; rendu lent |
| **HyperFrames** (HeyGen, Apache 2.0, HTML + GSAP) | Motion rapide piloté par agent, libre de droits | Récent (avril 2026), moins d'exemples éprouvés |
| Videowright (HTML/SVG + overlays PNG transparents + ffmpeg) | Superposer des animations à des enregistrements réels | Peu de présets de motion |

Règle : partir de motion-reel sauf besoin explicite. Ne pas changer de moteur en cours de projet. Le modèle ne choisit pas toujours le framework demandé : l'imposer dans le prompt.

Écartés : After Effects (hors flux Claude), Motion Canvas (explainers de code), Theatre.js (3D sans intégration vidéo), Rive (interactif, pas vidéo).

Sources non indépendantes : blogs et listes de skills, pas de test comparatif neutre. Valider par un prototype de 10 s avant d'engager la vidéo complète.
