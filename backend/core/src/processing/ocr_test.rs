//! Testes de `ocr.rs`.

use super::*;

#[test]
fn validates_languages() {
    assert_eq!(parse_languages("por+eng").unwrap(), ["por", "eng"]);
    assert!(parse_languages("por; rm -rf /").is_err());
    assert!(parse_languages("--psm").is_err());
    assert!(parse_languages("").is_err());
}

#[test]
fn parses_language_list() {
    let out = "List of available languages in \"C:\\tessdata/\" (3):\neng\nosd\npor\n";
    assert_eq!(parse_list_langs(out), ["eng", "osd", "por"]);
    assert!(parse_list_langs("erro").is_empty());
}

#[test]
fn usable_languages_filters_missing() {
    let t = Tesseract {
        exe: PathBuf::from("x"),
        languages: vec!["eng".into()],
    };
    assert_eq!(t.usable_languages("por+eng").unwrap(), "eng");
    assert_eq!(
        t.usable_languages("por").unwrap_err().code(),
        "ocr_unavailable"
    );
}

#[test]
fn cleans_output() {
    assert_eq!(clean_output("  Olá\n\u{c}".as_bytes()), "Olá");
}

/// Executa apenas quando o Tesseract está instalado.
#[test]
fn recognizes_rendered_text_when_available() {
    let Ok(t) = Tesseract::locate() else {
        eprintln!("Tesseract ausente; teste de OCR real pulado");
        return;
    };
    let doc = crate::model::FlowDocument {
        blocks: vec![crate::model::Block::Paragraph(
            "Conversor de livros para leitura".into(),
        )],
        ..Default::default()
    };
    let mut opts = crate::options::ConvertOptions::default();
    opts.text.font_size = 14.0;
    let mut src = crate::layout::paginate(
        &doc,
        &crate::profile::x4_classic(),
        &opts,
        &CancelToken::new(),
    )
    .unwrap();
    let img = src
        .render_page(
            0,
            crate::model::RenderHint {
                max_width: 1440,
                max_height: 2400,
            },
        )
        .unwrap();
    let text = t.recognize(&img, "por+eng", &CancelToken::new()).unwrap();
    assert!(text.to_lowercase().contains("conversor"), "{text:?}");
}
