//! Testes de `writer.rs`.

use super::*;
use image::Luma;
use std::io::Cursor;

fn build(depth: Depth, pages: usize, text: Option<&str>) -> Vec<u8> {
    let meta = Metadata {
        title: Some("Título ç".into()),
        ..Default::default()
    };
    let chapters = vec![Chapter {
        title: "Cap. 1".into(),
        start_page: 0,
    }];
    let mut w =
        PdfPageWriter::begin(Cursor::new(Vec::new()), pages, depth, 217, meta, chapters).unwrap();
    for i in 0..pages {
        let img = GrayImage::from_pixel(48, 80, Luma([(i * 80 % 256) as u8]));
        w.write_page(&img, text).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn structure_is_consistent() {
    let pdf = build(Depth::Gray4, 3, Some("Olá (mundo)\nlinha 2"));
    let s = String::from_utf8_lossy(&pdf);
    assert!(s.starts_with("%PDF-1.7"));
    assert!(s.contains("/Count 3"));
    assert!(s.contains("/BitsPerComponent 2"));
    assert!(s.contains("/Outlines"));
    assert!(s.trim_end().ends_with("%%EOF"));
    // Cada offset do xref aponta para "N 0 obj".
    let xref = s.rfind("xref\n").unwrap();
    let table = &s[xref..];
    for (n, line) in table
        .lines()
        .skip(3)
        .take_while(|l| l.ends_with(" n "))
        .enumerate()
    {
        let off: usize = line[..10].parse().unwrap();
        assert!(
            s[off..].starts_with(&format!("{} 0 obj", n + 1)),
            "objeto {}",
            n + 1
        );
    }
}

#[test]
fn pack_bits_maps_extremes() {
    let mut img = GrayImage::from_pixel(9, 1, Luma([255]));
    img.put_pixel(0, 0, Luma([0]));
    assert_eq!(pack_bits(&img, 1), vec![0b0111_1111, 0b1000_0000]);
    let img = GrayImage::from_fn(4, 1, |x, _| Luma([[0, 85, 170, 255][x as usize]]));
    assert_eq!(pack_bits(&img, 2), vec![0b00_01_10_11]);
}

#[test]
fn escapes_text() {
    assert_eq!(winansi_literal("a(b)\\ç"), "(a\\(b\\)\\\\\\347)");
    assert_eq!(pdf_text_string("Aé"), "<FEFF004100E9>");
}

#[test]
fn page_count_enforced() {
    let w = PdfPageWriter::begin(
        Cursor::new(Vec::new()),
        2,
        Depth::Mono,
        217,
        Metadata::default(),
        vec![],
    )
    .unwrap();
    assert!(w.finish().is_err());
}
