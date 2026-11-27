# Ajouter un format de fichier

**Contexte** : `vk-ingest` transforme des octets en texte (`Converted::Docs`). Aucun réseau, aucune écriture.

**Fichiers**
1. `crates/vk-ingest/src/lib.rs` : variante de `FileKind` + détection dans `detect()` (extension **et** octets magiques).
2. `crates/vk-ingest/src/converters.rs` : un `impl Converter`.
3. `Registry::default()` : l'enregistrer.
4. `crates/vk-ingest/src/tests.rs` : un test avec un fichier minimal construit en mémoire.

**Squelette**
```rust
pub struct EpubConverter;
impl Converter for EpubConverter {
    fn id(&self) -> &'static str { "epub" }
    fn accepts(&self, k: FileKind) -> bool { k == FileKind::Epub }
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted> {
        // ex. lire les chapitres XHTML du zip avec read_zip_entry (borné) puis html2text
        Ok(Converted::Docs(vec![Doc { title: title_from_name(name), text, meta: vec![] }]))
    }
}
```

**Format nécessitant un outil local (`NeedsTool`)** : renvoyer `Converted::NeedsTool("ocr")` quand le texte n'est pas extractible (ex. PDF scanné). Le moteur (`vk-engine/src/ocr.rs`) exécute l'outil via `vk-agents`, **depuis l'artefact `raw`** ; un PDF est rasterisé page par page (`vk_ingest::pdf::PdfRaster`) puis OCRisé image par image, jamais passé brut à tesseract (ADR 0008). Bornes : `vk_ingest::pdf::limits`.

**Vérifier** : `cargo test -p vk-ingest && just lint`

**Checklist sécurité**
- [ ] Aucune requête réseau (pas de résolution d'images / feuilles de style distantes).
- [ ] Taille bornée (`MAX_UNZIPPED`, lecture via `take()`), pas de panique non capturée.
- [ ] Pas d'entités XML externes résolues.
- [ ] Le texte produit passe ensuite par `Redact` (automatique).
