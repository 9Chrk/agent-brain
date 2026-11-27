# Fixtures PDF

Fixtures minuscules pour les régressions PDF (`crates/vk-ingest/tests/pdf.rs`, `vk-engine`).

| Fichier | Contenu | Génération |
|---|---|---|
| `scanne.pdf` | 2 pages **image seule** (« Page un : theoreme de Pythagore », « Page deux : integrale de Riemann ») | PIL : texte Arial 44 px sur une image 1100×300 en niveaux de gris, une image par page, puis `Image.save("scanne.pdf", save_all=True, append_images=[…])` |
| `texte.pdf` | texte extractible (« Cours de test : la suite de Fibonacci ») | `gs -sDEVICE=pdfwrite -dCompatibilityLevel=1.4 -dCompressPages=false texte.ps` |
| `xref-casse.pdf` | `texte.pdf` dont `startxref` est remplacé par `999999` (même erreur `Xref(Start)` que le vrai `Cours10.pdf`) | remplacement de la valeur après `startxref` par `999999` |
| `texte.ps` | source PostScript de `texte.pdf` | — |

Régressions couvertes : (1) un scan n'est jamais passé brut à tesseract (rasterisation `hayro` puis OCR page par page) ;
(2) une xref cassée n'est plus « PDF illisible » (réparation de la table xref, sinon OCR rasterisé).
