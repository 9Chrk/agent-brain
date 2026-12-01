use super::*;
use std::io::Write;

fn docs(c: Converted) -> Vec<Doc> {
    match c {
        Converted::Docs(d) => d,
        other => panic!("attendu Docs, reçu {other:?}"),
    }
}

fn make_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (n, c) in entries {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn detect_uses_magic_bytes() {
    assert_eq!(detect("a.pdf", b"%PDF-1.7"), FileKind::Pdf);
    assert_ne!(detect("fake.pdf", b"not a pdf"), FileKind::Pdf);
    assert_eq!(detect("x.bin", b"%PDF-1.4"), FileKind::Pdf);
    assert_eq!(detect("conversations.json", b"[]"), FileKind::ChatExport);
    assert_eq!(detect("lien", b"https://example.com"), FileKind::Url);
    assert_eq!(detect("blob", &[0xff, 0xfe, 0x00, 0x01]), FileKind::Unknown);
}

#[test]
fn markdown_title_from_heading() {
    let r = Registry::default();
    let (_, c) = r.convert("x.md", "---\ntitle: t\n---\n# Mon titre\ncorps".as_bytes()).unwrap();
    assert_eq!(docs(c)[0].title, "Mon titre");
}

#[test]
fn markdown_refuse_le_contenu_binaire() {
    let registry = Registry::default();
    for bytes in [b"# Titre\n\0corps".as_slice(), b"\x8d\x94\x03\xfe"] {
        let error = registry.convert("note.md", bytes).unwrap_err();
        assert!(error.to_string().contains("contenu binaire"), "{error}");
    }
}

#[test]
fn texte_decode_les_bom_utf8_utf16_et_le_latin1() {
    let registry = Registry::default();
    let content = "# Café\nThé 🍵";
    let utf8_bom = [b"\xEF\xBB\xBF", content.as_bytes()].concat();
    let utf16le = [b"\xFF\xFE".to_vec(), content.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
    let utf16be = [b"\xFE\xFF".to_vec(), content.encode_utf16().flat_map(u16::to_be_bytes).collect()].concat();
    for bytes in [&utf8_bom, &utf16le, &utf16be] {
        let converted = docs(registry.convert("note.md", bytes).unwrap().1);
        assert_eq!(converted[0].text, content);
        assert_eq!(converted[0].title, "Café");
    }
    let latin1 = docs(registry.convert("note.txt", b"D\xe9j\xe0 vu\r\n").unwrap().1);
    assert_eq!(latin1[0].text, "Déjà vu\r\n");
}

#[test]
fn texte_refuse_un_encodage_annonce_invalide() {
    let registry = Registry::default();
    for bytes in [b"\xFF\xFE\x61".as_slice(), b"\xFE\xFF\xD8\x00", b"\xEF\xBB\xBF\xFF"] {
        let error = registry.convert("note.txt", bytes).unwrap_err();
        assert!(error.to_string().contains("encodage du texte invalide"), "{error}");
    }
}

#[test]
fn docx_extraction() {
    let xml = r#"<?xml version="1.0"?><w:document xmlns:w="w"><w:body><w:p><w:r><w:t>Bonjour</w:t></w:r><w:r><w:tab/><w:t>monde</w:t></w:r></w:p><w:p><w:r><w:t>L2 &amp; plus</w:t></w:r></w:p></w:body></w:document>"#;
    let z = make_zip(&[("word/document.xml", xml)]);
    let (k, c) = Registry::default().convert("Cours_1.docx", &z).unwrap();
    assert_eq!(k, FileKind::Docx);
    let d = docs(c);
    assert_eq!(d[0].text, "Bonjour\tmonde\nL2 & plus\n");
    assert_eq!(d[0].title, "Cours 1");
}

#[test]
fn odt_extraction() {
    let xml = r#"<office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text><text:h>Titre</text:h><text:p>Para <text:span>gras</text:span></text:p></office:text></office:body></office:document-content>"#;
    let z = make_zip(&[("content.xml", xml)]);
    let d = docs(Registry::default().convert("a.odt", &z).unwrap().1);
    assert_eq!(d[0].text, "Titre\nPara gras\n");
}

#[test]
fn docx_xxe_is_not_resolved() {
    // quick-xml ne résout pas les entités externes : pas de lecture de fichier local.
    let xml = r#"<?xml version="1.0"?><!DOCTYPE d [<!ENTITY x SYSTEM "file:///etc/passwd">]><w:document xmlns:w="w"><w:body><w:p><w:r><w:t>&x;</w:t></w:r></w:p></w:body></w:document>"#;
    let z = make_zip(&[("word/document.xml", xml)]);
    // refus = acceptable ; succès = sans contenu de fichier local
    if let Ok((_, c)) = Registry::default().convert("a.docx", &z) {
        assert!(!docs(c)[0].text.contains("root:"));
    }
}

#[test]
fn html_strips_scripts_and_never_fetches() {
    let html = r#"<html><head><title>Page</title><script>fetch("https://evil")</script></head><body><h1>Salut</h1><img src="https://tracker.example/p.gif"><p>texte</p></body></html>"#;
    let d = docs(Registry::default().convert("p.html", html.as_bytes()).unwrap().1);
    assert_eq!(d[0].title, "Page");
    assert!(d[0].text.contains("Salut") && d[0].text.contains("texte"));
    assert!(!d[0].text.contains("fetch"));
}

#[test]
fn csv_to_markdown_table() {
    let d = docs(Registry::default().convert("t.csv", b"a,b\n1,2|3\n").unwrap().1);
    assert_eq!(d[0].text, "| a | b |\n|---|---|\n| 1 | 2\\|3 |");
}

#[test]
fn ndjson_convertit_chaque_ligne_sous_les_extensions_reconnues() {
    let registry = Registry::default();
    let input = "{\"n\":1}\r\n\r\n{\"texte\":\"été\"}\r\n";
    for name in ["mesures.json", "mesures.jsonl", "mesures.ndjson"] {
        let (kind, converted) = registry.convert(name, input.as_bytes()).unwrap();
        assert_eq!(kind, FileKind::Json);
        let d = docs(converted);
        assert_eq!(d[0].text, "```jsonl\n{\"n\":1}\r\n\r\n{\"texte\":\"été\"}\n```");
        assert_eq!(d[0].meta, vec![("format".into(), "ndjson".into())]);
    }
}

#[test]
fn ndjson_refuse_les_lignes_invalides_et_preserve_les_erreurs_json() {
    let registry = Registry::default();
    let input = b"{\"n\":1}\n\n{\"n\":}\n";
    let error = registry.convert("mesures.ndjson", input).unwrap_err();
    assert!(error.to_string().contains("ligne 3"), "{error}");
    let error = registry.convert("mesures.json", input).unwrap_err();
    assert!(error.to_string().contains("trailing characters"), "{error}");
}

#[test]
fn json_multiligne_standard_reste_prioritaire() {
    let d = docs(Registry::default().convert("mesures.json", b"{\n  \"n\": 1\n}").unwrap().1);
    assert_eq!(d[0].text, "```json\n{\n  \"n\": 1\n}\n```");
    assert!(d[0].meta.is_empty());
}

#[test]
fn chatgpt_export() {
    let j = r#"[{"title":"Rust","mapping":{
        "a":{"message":{"author":{"role":"user"},"create_time":1,"content":{"parts":["Q?"]}}},
        "b":{"message":{"author":{"role":"assistant"},"create_time":2,"content":{"parts":["R."]}}},
        "c":{"message":{"author":{"role":"system"},"create_time":0,"content":{"parts":["sys"]}}}
    }}]"#;
    let d = docs(Registry::default().convert("conversations.json", j.as_bytes()).unwrap().1);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].text, "**Moi** : Q?\n\n**IA** : R.");
}

#[test]
fn chatgpt_zip_imports_all_numbered_parts() {
    let sample = |name: &str| {
        serde_json::json!([{
            "title": name,
            "mapping": {"a": {"message": {"author": {"role": "user"}, "content": {"parts": ["Bonjour"]}}}}
        }])
        .to_string()
    };
    let first = sample("Première");
    let second = sample("Seconde");
    let archive =
        make_zip(&[("dossier/conversations-002.json", &second), ("dossier/conversations-001.json", &first), ("index.html", "ignore")]);
    let (kind, converted) = Registry::default().convert("export.zip", &archive).unwrap();
    assert_eq!(kind, FileKind::ChatExport);
    assert_eq!(docs(converted).into_iter().map(|doc| doc.title).collect::<Vec<_>>(), ["Première", "Seconde"]);
    assert!(Registry::default().convert("wrong.zip", &make_zip(&[("index.html", "ignore")])).is_err());
}

#[test]
fn chat_export_does_not_stop_at_one_thousand_conversations() {
    let item = serde_json::json!({"name": "Conversation", "chat_messages": [{"sender": "human", "text": "Bonjour"}]});
    let export = serde_json::to_vec(&vec![item; 1001]).unwrap();
    assert_eq!(docs(Registry::default().convert("conversations.json", &export).unwrap().1).len(), 1001);
}

#[test]
fn claude_export_via_json() {
    let j = r#"[{"name":"C","chat_messages":[{"sender":"human","text":"hi"},{"sender":"assistant","text":"yo"}]}]"#;
    let d = docs(Registry::default().convert("export.json", j.as_bytes()).unwrap().1);
    assert_eq!(d[0].title, "C");
}

#[test]
fn url_is_refused_not_fetched() {
    let r = Registry::default().convert("lien.url", b"https://example.com/page");
    assert!(matches!(r, Err(VkError::Egress(_))));
}

#[test]
fn media_needs_tool() {
    let (_, c) = Registry::default().convert("photo.png", b"\x89PNG").unwrap();
    assert_eq!(c, Converted::NeedsTool("ocr".into()));
}

#[test]
fn oversize_refused() {
    let big = vec![b'a'; MAX_INPUT + 1];
    assert!(Registry::default().convert("big.txt", &big).is_err());
}

#[test]
fn malformed_pdf_does_not_panic() {
    assert!(Registry::default().convert("x.pdf", b"%PDF-1.7\n garbage").is_err());
}

#[test]
fn zip_bomb_header_lie_is_bounded() {
    // Entrée dont la taille réelle dépasse la limite : refusée.
    let huge = "a".repeat((MAX_UNZIPPED + 10) as usize);
    let z = make_zip(&[("word/document.xml", &huge)]);
    assert!(Registry::default().convert("b.docx", &z).is_err());
}

#[test]
fn custom_converter_takes_precedence() {
    struct Upper;
    impl Converter for Upper {
        fn id(&self) -> &'static str {
            "upper"
        }
        fn accepts(&self, k: FileKind) -> bool {
            k == FileKind::Text
        }
        fn convert(&self, _: &str, b: &[u8]) -> VkResult<Converted> {
            Ok(Converted::Docs(vec![Doc { title: "u".into(), text: String::from_utf8_lossy(b).to_uppercase(), meta: vec![] }]))
        }
    }
    let mut r = Registry::default();
    r.register(Box::new(Upper));
    assert_eq!(docs(r.convert("a.txt", b"abc").unwrap().1)[0].text, "ABC");
    assert_eq!(r.ids()[0], "upper");
}

#[test]
fn normalize_doc_borne_et_retire_les_nuls() {
    let mut d = Doc { title: "t".into(), text: format!("a\0b{}", "x".repeat(MAX_TEXT + 10)), meta: vec![] };
    normalize_doc(&mut d);
    assert!(d.text.chars().count() <= MAX_TEXT && !d.text.contains('\0'));
    assert!(d.meta.contains(&("tronque".into(), "oui".into())));
}

#[test]
fn html_eml_epub_handle_deep_blockquotes_and_wide_tables_without_panic() {
    let reg = Registry::default();
    let deep_bq = format!("{}Profond{}", "<blockquote>".repeat(60), "</blockquote>".repeat(60));
    let wide_cells = (0..60).map(|i| format!("<td>c{i}</td>")).collect::<String>();
    let payload = format!("<html><body>{deep_bq}<table><tr>{wide_cells}</tr></table></body></html>");

    // HTML
    let (_, c) = reg.convert("deep.html", payload.as_bytes()).unwrap();
    assert!(docs(c)[0].text.contains("Profond"));

    // EML
    let eml = format!("From: a@b.test\r\nSubject: Deep\r\n\r\n{payload}");
    let (_, c) = reg.convert("deep.eml", eml.as_bytes()).unwrap();
    assert!(docs(c)[0].text.contains("Profond"));

    // EPUB
    let container = r#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#;
    let opf = r#"<package><manifest><item id="c1" href="ch1.xhtml"/></manifest></package>"#;
    let epub = make_zip(&[("META-INF/container.xml", container), ("OEBPS/content.opf", opf), ("OEBPS/ch1.xhtml", &payload)]);
    let (_, c) = reg.convert("deep.epub", &epub).unwrap();
    assert!(docs(c)[0].text.contains("Profond"));
}

#[test]
fn epub_deduplicates_chapters_and_enforces_cumulative_budget() {
    let reg = Registry::default();
    let container = r#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#;
    let opf_dup = r#"<package><manifest>
        <item id="a" href="ch1.xhtml"/>
        <item id="b" href="ch1.xhtml"/>
        <item id="c" href="ch1.xhtml"/>
    </manifest></package>"#;
    let ch1 = "<html><body><p>ChapitreUnique42</p></body></html>";
    let epub_dup = make_zip(&[("META-INF/container.xml", container), ("OEBPS/content.opf", opf_dup), ("OEBPS/ch1.xhtml", ch1)]);
    let (_, c) = reg.convert("dup.epub", &epub_dup).unwrap();
    assert_eq!(docs(c)[0].text.matches("ChapitreUnique42").count(), 1);

    // Bombe cumulée : 3 chapitres de 24 Mio (< MAX_UNZIPPED chacun, > MAX_INPUT = 64 Mio au total)
    let big_comment = format!("<html><body><!--{}--><p>ok</p></body></html>", "x".repeat(24 * 1024 * 1024));
    let opf_bomb = r#"<package><manifest>
        <item id="a" href="c1.xhtml"/>
        <item id="b" href="c2.xhtml"/>
        <item id="c" href="c3.xhtml"/>
    </manifest></package>"#;
    let epub_bomb = make_zip(&[
        ("META-INF/container.xml", container),
        ("OEBPS/content.opf", opf_bomb),
        ("OEBPS/c1.xhtml", &big_comment),
        ("OEBPS/c2.xhtml", &big_comment),
        ("OEBPS/c3.xhtml", &big_comment),
    ]);
    assert!(epub_bomb.len() < MAX_INPUT, "archive compressée doit rester sous MAX_INPUT");
    assert!(reg.convert("bomb.epub", &epub_bomb).is_err());
}

#[test]
fn html_void_embed_does_not_swallow_following_body() {
    let html = r#"<html><body><p>Intro</p><embed src="x.pdf"><p>Important body</p><script>track()</script></body></html>"#;
    let d = docs(Registry::default().convert("embed.html", html.as_bytes()).unwrap().1);
    assert!(d[0].text.contains("Intro"), "{}", d[0].text);
    assert!(d[0].text.contains("Important body"), "{}", d[0].text);
    assert!(!d[0].text.contains("track()"), "{}", d[0].text);
}

#[test]
fn xlsx_and_ods_decode_xml_entities_and_preserve_empty_ods_cells() {
    let reg = Registry::default();

    // XLSX : entités dans sharedStrings et dans une cellule inline
    let shared = r#"<?xml version="1.0"?><sst><si><t>R&amp;D &lt; 100&#x20AC;</t></si></sst>"#;
    let sheet = r#"<?xml version="1.0"?><worksheet><sheetData><row><c t="s"><v>0</v></c><c t="inlineStr"><is><t>A &amp; B &gt; 0</t></is></c></row></sheetData></worksheet>"#;
    let xlsx = make_zip(&[("xl/sharedStrings.xml", shared), ("xl/worksheets/sheet1.xml", sheet)]);
    let d = docs(reg.convert("budget.xlsx", &xlsx).unwrap().1);
    assert!(d[0].text.contains("R&D < 100€"), "{}", d[0].text);
    assert!(d[0].text.contains("A & B > 0"), "{}", d[0].text);

    // ODS : entités + cellule vide <table:table-cell/> entre A et C + répétition en fin de ligne
    let ods_xml = r#"<?xml version="1.0"?><office:document-content xmlns:office="o" xmlns:table="tb" xmlns:text="tx"><office:body><office:spreadsheet><table:table table:name="Budget"><table:table-row><table:table-cell><text:p>A &amp; B</text:p></table:table-cell><table:table-cell/><table:table-cell><text:p>C</text:p></table:table-cell><table:table-cell table:number-columns-repeated="16380"/></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#;
    let ods = make_zip(&[("content.xml", ods_xml)]);
    let d = docs(reg.convert("budget.ods", &ods).unwrap().1);
    assert!(d[0].text.contains("| A & B |  | C |"), "{}", d[0].text);
}
