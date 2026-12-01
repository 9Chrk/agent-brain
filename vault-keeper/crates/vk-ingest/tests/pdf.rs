//! Régressions PDF : scans (image seule) et xref cassée. Fixtures : `tests/fixtures/pdf/README.md`.

use vk_ingest::pdf::{repair_xref, PdfRaster};
use vk_ingest::{Converted, Registry};

fn fixture(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/fixtures/pdf/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn convert(name: &str, bytes: &[u8]) -> vk_types::VkResult<Converted> {
    Registry::default().convert(name, bytes).map(|(_, c)| c)
}

#[test]
fn pdf_texte_est_extrait() {
    match convert("texte.pdf", &fixture("texte.pdf")).unwrap() {
        Converted::Docs(d) => assert!(d[0].text.contains("Fibonacci"), "{}", d[0].text),
        other => panic!("attendu Docs, obtenu {other:?}"),
    }
}

#[test]
fn pdf_scanne_demande_l_ocr_et_se_rasterise() {
    let b = fixture("scanne.pdf");
    assert_eq!(convert("scanne.pdf", &b).unwrap(), Converted::NeedsTool("ocr".into()));
    let r = PdfRaster::open(&b).unwrap();
    assert_eq!(r.page_count(), 2);
    for i in 0..2 {
        let png = r.render_png(i, 2.0).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
    assert!(r.render_png(2, 2.0).is_err());
}

/// Régression : `startxref` invalide (`Xref(Start)`) faisait échouer le job « PDF illisible ».
#[test]
fn pdf_xref_cassee_n_est_plus_illisible() {
    let b = fixture("xref-casse.pdf");
    assert!(vk_ingest::pdf::extract_text(&b).is_err(), "la fixture doit reproduire l'erreur d'origine");
    match convert("xref-casse.pdf", &b).unwrap() {
        Converted::Docs(d) => assert!(d[0].text.contains("Fibonacci"), "{}", d[0].text),
        Converted::NeedsTool(t) => {
            assert_eq!(t, "ocr");
            assert!(PdfRaster::open(&b).unwrap().page_count() >= 1);
        }
    }
}

#[test]
fn reparation_xref_retrouve_le_texte() {
    let fixed = repair_xref(&fixture("xref-casse.pdf")).expect("réparation");
    let t = vk_ingest::pdf::extract_text(&fixed).unwrap();
    assert!(t.contains("Fibonacci"), "{t}");
}

#[test]
fn octets_aleatoires_donnent_une_erreur_claire() {
    let junk: Vec<u8> = (0..4096u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let mut b = b"%PDF-1.4\n".to_vec();
    b.extend_from_slice(&junk);
    let e = convert("x.pdf", &b).unwrap_err().to_string();
    assert!(e.contains("PDF illisible même après réparation"), "{e}");
    assert!(convert("y.pdf", &junk).is_err());
    assert!(vk_ingest::pdf::analyze_pages(&b).is_err());
    assert!(vk_ingest::pdf::analyze_pages(&junk).is_err());
}

fn build_pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len() + 1);
    offsets.push(0usize);
    for (idx, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", idx + 1).as_bytes());
        out.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"endobj\n");
    }
    let xref_off = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for off in &offsets[1..] {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

fn pdf_stream(dict_extra: &str, data: &[u8]) -> Vec<u8> {
    let mut s = if dict_extra.is_empty() {
        format!("<< /Length {} >>\nstream\n", data.len()).into_bytes()
    } else {
        format!("<< {dict_extra} /Length {} >>\nstream\n", data.len()).into_bytes()
    };
    s.extend_from_slice(data);
    s.extend_from_slice(b"\nendstream");
    s
}

fn synthetic_mixed_3page_pdf() -> Vec<u8> {
    let page1_stream = b"BT /F1 12 Tf 20 100 Td (Page 1 digital text) Tj ET";
    let page2_stream = b"q 100 0 0 100 10 10 cm /Im0 Do Q";
    build_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 6 0 R >> >> /Contents 7 0 R >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im0 8 0 R >> >> /Contents 9 0 R >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        pdf_stream("", page1_stream),
        pdf_stream("/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", &[0x80]),
        pdf_stream("", page2_stream),
    ])
}

fn synthetic_malformed_cmap_pdf() -> Vec<u8> {
    let bad_cmap = b"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n1 beginbfchar\n<41> <ZZZZ>\nendbfchar\nendcmap\n";
    let content = b"BT /F1 12 Tf 20 100 Td <41> Tj ET";
    build_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 5 0 R >>".to_vec(),
        pdf_stream("", bad_cmap),
        pdf_stream("", content),
    ])
}

#[test]
fn analyze_pages_detects_mixed_digital_and_scanned_pages() {
    use vk_ingest::pdf::{analyze_pages, PdfPageAnalysis};

    let pdf = synthetic_mixed_3page_pdf();
    assert_eq!(PdfRaster::open(&pdf).unwrap().page_count(), 3);
    match analyze_pages(&pdf).unwrap() {
        PdfPageAnalysis::Mixed { pages, missing_pages } => {
            assert_eq!(pages.len(), 3);
            assert!(pages[0].as_deref().unwrap_or("").contains("Page 1 digital text"), "{pages:?}");
            assert!(pages[1].is_none(), "{pages:?}");
            assert!(pages[2].is_none(), "{pages:?}");
            assert_eq!(missing_pages, vec![1, 2]);
        }
        other => panic!("attendu PdfPageAnalysis::Mixed, obtenu {other:?}"),
    }

    match analyze_pages(&fixture("texte.pdf")).unwrap() {
        PdfPageAnalysis::Text(t) => assert!(t.contains("Fibonacci"), "{t}"),
        other => panic!("attendu PdfPageAnalysis::Text, obtenu {other:?}"),
    }
    assert_eq!(analyze_pages(&fixture("scanne.pdf")).unwrap(), PdfPageAnalysis::NeedsOcr);
}

#[test]
fn malformed_cmap_hexstring_is_caught_without_aborting() {
    use vk_ingest::pdf::{analyze_pages, extract_text, extract_text_by_pages, PdfPageAnalysis};

    let pdf = synthetic_malformed_cmap_pdf();
    // Si pdf-extract panique sur la CMap malformée, catch_unwind convertit en Err proprement.
    let _ = extract_text(&pdf);
    let _ = extract_text_by_pages(&pdf);
    match analyze_pages(&pdf) {
        Ok(PdfPageAnalysis::NeedsOcr | PdfPageAnalysis::Text(_) | PdfPageAnalysis::Mixed { .. }) | Err(_) => {}
    }
}
