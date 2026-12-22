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

fn styled(text: &str, heading: Option<u8>, chapter: bool, align: Option<Align>) -> Block {
    Block::Text(TextBlock {
        heading,
        chapter,
        code: false,
        align,
        spans: vec![
            Span {
                text: text.into(),
                ..Default::default()
            },
            Span {
                text: " com negrito".into(),
                bold: true,
                italic: true,
                ..Default::default()
            },
        ],
    })
}

fn styled_doc() -> FlowDocument {
    let mut blocks = vec![
        styled("Capítulo um", Some(1), true, Some(Align::Center)),
        styled("Seção", Some(3), false, None),
    ];
    for _ in 0..30 {
        blocks.push(styled(
            "Texto corrido do livro, longo o bastante para ocupar várias linhas",
            None,
            false,
            Some(Align::Justify),
        ));
    }
    blocks.push(styled("Fim, à direita", None, false, Some(Align::Right)));
    blocks.push(styled("Capítulo dois", Some(1), true, Some(Align::Center)));
    blocks.push(styled(
        "Um parágrafo final.",
        None,
        false,
        Some(Align::Left),
    ));
    FlowDocument {
        blocks,
        ..Default::default()
    }
}

#[test]
fn styled_blocks_keep_hierarchy_alignment_and_chapters() {
    let doc = styled_doc();
    let built = build(&doc, &x4_classic(), &TextOptions::default()).unwrap();
    let src = built.world.main.text();
    assert_eq!(
        built.chapters,
        ["Capítulo um com negrito", "Capítulo dois com negrito"]
    );
    assert!(src.contains("#align(center)[#heading(level: 1,"), "{src}");
    assert!(
        src.contains("#align(right)[#set text(hyphenate: false)\n#par(justify: false,"),
        "{src}"
    );
    // Um parágrafo à direita e um à esquerda na origem; os demais, justificados.
    assert_eq!(src.matches("#par(justify: false, ").count(), 2, "{src}");
    assert!(src.contains("weight: \"bold\", style: \"italic\""));
    // Títulos em tamanhos diferentes por nível.
    assert!(src.contains("15.30pt, 13.05pt, 11.25pt"), "{src}");

    let src = paginate(
        &doc,
        &x4_classic(),
        &ConvertOptions::default(),
        &CancelToken::new(),
    )
    .unwrap();
    let ch = src.chapters();
    assert_eq!(ch.len(), 2);
    assert!(ch[1].start_page > ch[0].start_page);
    assert!(src.page_count() >= 2);
}

#[test]
fn alignment_option_overrides_only_body_text() {
    let doc = styled_doc();
    let text = TextOptions {
        align: TextAlign::Justify,
        ..Default::default()
    };
    let built = build(&doc, &x4_classic(), &text).unwrap();
    let src = built.world.main.text();
    assert_eq!(src.matches("#par(justify: false, ").count(), 1, "{src}");
    assert!(src.contains("#align(right)[#set text(hyphenate: false)\n#par(justify: false,"));
}

#[test]
fn code_keeps_lines_indentation_and_fixed_width() {
    let doc = FlowDocument {
        blocks: vec![Block::Text(TextBlock {
            code: true,
            spans: vec![Span {
                text: "if (x) {\n    y();\n}".into(),
                mono: true,
                ..Default::default()
            }],
            ..Default::default()
        })],
        ..Default::default()
    };
    let built = build(&doc, &x4_classic(), &TextOptions::default()).unwrap();
    let src = built.world.main.text();
    assert_eq!(src.matches("#pad(left: ").count(), 3, "{src}");
    assert!(
        src.contains("#pad(left: 1.00em, par(text(font: (\"DejaVu Sans Mono\""),
        "{src}"
    );
    compile(&built.world).unwrap();
}

#[test]
fn facsimile_rows_become_full_width_images() {
    let mut png = Cursor::new(Vec::new());
    GrayImage::from_pixel(200, 24, image::Luma([0]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let row = crate::model::FacsimileRow {
        image: crate::model::EncodedImage {
            bytes: png.into_inner(),
            mime: "image/png".into(),
        },
        indent: 0,
        words: vec![(0, 90), (110, 200)],
        gap: false,
    };
    let doc = FlowDocument {
        blocks: vec![Block::Facsimile(crate::model::Facsimile {
            rows: vec![row; 60],
            pitch: 14.0,
            text: String::new(),
        })],
        ..Default::default()
    };
    let src = paginate(
        &doc,
        &x4_classic(),
        &ConvertOptions::default(),
        &CancelToken::new(),
    )
    .unwrap();
    assert!(src.page_count() >= 2, "as linhas podem mudar de página");
}
