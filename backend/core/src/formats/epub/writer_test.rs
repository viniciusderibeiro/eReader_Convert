//! Testes de `writer.rs`.

use super::*;
use crate::epub::read_from;
use crate::limits::Limits;
use crate::model::Metadata;
use std::io::Cursor;

fn sample() -> FlowDocument {
    let png = {
        let mut c = Cursor::new(Vec::new());
        image::GrayImage::from_pixel(20, 30, image::Luma([90]))
            .write_to(&mut c, image::ImageFormat::Png)
            .unwrap();
        c.into_inner()
    };
    FlowDocument {
        metadata: Metadata {
            title: Some("Livro <teste> & cia".into()),
            authors: vec!["Ana".into(), "Bia".into()],
            language: Some("pt-BR".into()),
            ..Default::default()
        },
        cover: Some(EncodedImage {
            bytes: png.clone(),
            mime: "image/png".into(),
        }),
        blocks: vec![
            Block::Heading {
                level: 1,
                text: "Capítulo 1".into(),
            },
            Block::Paragraph("Primeiro parágrafo com <tags> & símbolos.".into()),
            Block::Image {
                image: EncodedImage {
                    bytes: png,
                    mime: "image/png".into(),
                },
                alt: "Fig".into(),
            },
            Block::Heading {
                level: 1,
                text: "Capítulo 2".into(),
            },
            Block::Paragraph("Verso 1\nVerso 2".into()),
        ],
    }
}

#[test]
fn write_then_read_round_trip() {
    let mut buf = Cursor::new(Vec::new());
    write(&sample(), &mut buf).unwrap();
    let bytes = buf.into_inner();
    assert_eq!(crate::format::sniff(&bytes), Some(crate::Format::Epub));
    assert_eq!(&bytes[30..38], b"mimetype");
    let (doc, warnings) = read_from(Cursor::new(bytes), &Limits::default()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(doc.metadata.title.as_deref(), Some("Livro <teste> & cia"));
    assert_eq!(doc.metadata.authors, ["Ana", "Bia"]);
    assert!(doc.cover.is_some());
    let text: Vec<_> = doc
        .blocks
        .iter()
        .filter(|b| !matches!(b, Block::Image { .. }))
        .cloned()
        .collect();
    assert_eq!(
        text,
        vec![
            Block::Heading {
                level: 1,
                text: "Capítulo 1".into()
            },
            Block::Paragraph("Primeiro parágrafo com <tags> & símbolos.".into()),
            Block::PageBreak,
            Block::Heading {
                level: 1,
                text: "Capítulo 2".into()
            },
            Block::Paragraph("Verso 1\nVerso 2".into()),
        ]
    );
    assert_eq!(doc.image_count(), 1);
}

#[test]
fn iso_dates() {
    assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_utc(1_798_675_200), "2026-12-31T00:00:00Z");
}
