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
}
