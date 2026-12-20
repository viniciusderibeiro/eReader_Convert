//! Testes de `layout.rs`.

use super::*;
use crate::profile::x4_classic;

fn doc(paragraphs: usize) -> FlowDocument {
    let mut blocks = vec![Block::Heading {
        level: 1,
        text: "Capítulo \"um\" #1 [x]".into(),
    }];
    for i in 0..paragraphs {
        blocks.push(Block::Paragraph(format!(
            "Parágrafo {i}: texto de exemplo com acentuação — ação, coração; símbolos * _ $ # \\ @ <x>."
        )));
    }
    blocks.push(Block::Heading {
        level: 2,
        text: "Capítulo dois".into(),
    });
    blocks.push(Block::Paragraph("Verso A\nVerso B".into()));
    FlowDocument {
        metadata: Metadata {
            title: Some("Teste".into()),
            language: Some("pt-BR".into()),
            ..Default::default()
        },
        cover: None,
        blocks,
    }
}

#[test]
fn escapes_literals() {
    assert_eq!(lit("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
}

#[test]
fn paginates_to_device_size_with_chapters() {
    let mut src = paginate(
        &doc(40),
        &x4_classic(),
        &ConvertOptions::default(),
        &CancelToken::new(),
    )
    .unwrap();
    assert!(src.page_count() >= 2);
    let ch = src.chapters();
    assert_eq!(ch.len(), 2);
    assert_eq!(ch[0].start_page, 0);
    assert!(ch[1].start_page > 0);
    let img = src
        .render_page(
            0,
            RenderHint {
                max_width: 480,
                max_height: 800,
            },
        )
        .unwrap();
    assert!(
        (479..=481).contains(&img.width()) && (799..=801).contains(&img.height()),
        "{:?}",
        img.dimensions()
    );
    assert!(
        img.pixels().any(|p| p.0[0] < 100),
        "deve haver texto escuro"
    );
}

#[test]
fn larger_font_means_more_pages() {
    let small = paginate(
        &doc(30),
        &x4_classic(),
        &ConvertOptions::default(),
        &CancelToken::new(),
    )
    .unwrap()
    .page_count();
    let mut big = ConvertOptions::default();
    big.text.font_size = 16.0;
    let large = paginate(&doc(30), &x4_classic(), &big, &CancelToken::new())
        .unwrap()
        .page_count();
    assert!(large > small, "{large} > {small}");
}

#[test]
fn pdf_has_text_and_pages() {
    let mut out = Vec::new();
    let n = write_pdf(
        &doc(5),
        &x4_classic(),
        &ConvertOptions::default(),
        &mut out,
        &CancelToken::new(),
    )
    .unwrap();
    assert!(n >= 1);
    assert!(out.starts_with(b"%PDF-"));
}

#[test]
fn all_fonts_work() {
    for font in [
        FontFamily::Serif,
        FontFamily::SansSerif,
        FontFamily::Monospace,
    ] {
        let mut o = ConvertOptions::default();
        o.text.font = font;
        assert!(paginate(&doc(2), &x4_classic(), &o, &CancelToken::new()).is_ok());
    }
    assert!(fonts().book.contains_family("atkinson hyperlegible"));
}
