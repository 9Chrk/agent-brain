# vk-ingest

**Rôle** : étapes `Detect` (extension + octets magiques), `Convert` (registre de convertisseurs) et `Redact` (`redact::Redactor`).

Convertisseurs : md/txt, PDF (`pdf-extract`, isolé contre les paniques), DOCX/ODT (XML du zip, borné contre les bombes), HTML (scripts retirés, **aucune ressource téléchargée**), CSV/TSV → tableau, JSON, exports ChatGPT/Claude (une note par conversation), images/audio → `NeedsTool` (OCR/whisper optionnels via `vk-agents`). Une URL déposée est **refusée** (P1).

**Texte et JSON**. Le convertisseur md/txt reconnaît l’UTF-8 avec ou sans BOM, l’UTF-16 LE/BE avec BOM et le Latin-1. Il refuse les caractères de contrôle hors tabulation, fins de ligne et saut de page. `.jsonl` et `.ndjson` acceptent un enregistrement JSON valide par ligne non vide. `.json` essaie d’abord un document JSON complet, avec détection des exports de conversation, puis le même repli par lignes.

**Invariants** : aucune IO ; tailles max (`MAX_INPUT`, `MAX_TEXT`, `MAX_UNZIPPED`) ; masquage = motifs intégrés (clés API, IBAN, n° de registre national, JWT, clés privées, cartes avec Luhn) + entropie + motifs utilisateur.

**Étendre** : `docs/extending/add-converter.md`.

**Tests** : `cargo test -p vk-ingest`

**Synchro de cours** : `courses.rs` (pur, port de `hooks/watch_courses.py`) — `parse_course_folder`, `prettify_extracted_text`, `slugify_legacy` (même slug que le script, pour retrouver les fiches existantes), `strip_frontmatter`, `truncate_body` (`MAX_BODY`), `file_uri`, `nfc`, `course_context(rel_dir)` → année / thème / cours + chemins des MOC.

**PDF** (`pdf.rs`, ADR 0008) : `analyze` = texte `pdf-extract` → réparation de xref (`repair_xref`, scan linéaire) → `NeedsTool("ocr")` si vide/illisible mais rasterisable ; erreur « PDF illisible même après réparation » sinon. `PdfRaster` (hayro, pur, `catch_unwind`) : `open`, `page_count`, `render_png(i, échelle)`. Bornes de l'OCR dans `pdf::limits`. Fixtures : `tests/fixtures/pdf/README.md`.
