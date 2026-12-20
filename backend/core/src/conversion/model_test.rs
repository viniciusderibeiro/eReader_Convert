//! Testes de `model.rs`.

use super::*;

#[test]
fn plain_text_joins_blocks_in_order() {
    let doc = FlowDocument {
        blocks: vec![
            Block::Heading {
                level: 1,
                text: "Título".into(),
            },
            Block::PageBreak,
            Block::Paragraph("Um.".into()),
            Block::Paragraph("Dois.".into()),
        ],
        ..Default::default()
    };
    assert_eq!(doc.plain_text(), "Título\n\nUm.\n\nDois.");
    assert!(doc.has_text());
}

#[test]
fn memory_pages_out_of_range_is_error() {
    let mut m = MemoryPages {
        pages: vec![GrayImage::new(2, 2)],
        metadata: Metadata::default(),
    };
    let hint = RenderHint {
        max_width: 10,
        max_height: 10,
    };
    assert!(m.render_page(0, hint).is_ok());
    assert!(m.render_page(1, hint).is_err());
}
