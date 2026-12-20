//! Testes de `container.rs`.

use super::*;
use image::Luma;
use std::io::Cursor;

fn page(v: u8) -> GrayImage {
    GrayImage::from_pixel(480, 800, Luma([v]))
}

fn sample_info() -> XtcInfo {
    XtcInfo {
        metadata: Metadata {
            title: Some("Dom Casmurro — edição de teste".into()),
            authors: vec!["Autor".into()],
            language: Some("pt-BR".into()),
            ..Default::default()
        },
        chapters: vec![
            Chapter {
                title: "Um".into(),
                start_page: 0,
            },
            Chapter {
                title: "Dois".into(),
                start_page: 2,
            },
        ],
        cover_page: Some(0),
        created: Some(1_700_000_000),
        ..Default::default()
    }
}

fn build(kind: ContainerKind, pages: &[GrayImage]) -> Vec<u8> {
    let mut w =
        XtcWriter::begin(Cursor::new(Vec::new()), kind, pages.len(), &sample_info()).unwrap();
    for p in pages {
        w.write_page(p).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn layout_matches_spec() {
    let bytes = build(ContainerKind::Xtc, &[page(0), page(255), page(0)]);
    assert_eq!(&bytes[..4], b"XTC\0");
    assert_eq!(u16_at(&bytes, 4), 0x0100);
    assert_eq!(u16_at(&bytes, 6), 3);
    assert_eq!(bytes[0x09], 1);
    assert_eq!(bytes[0x0B], 1);
    assert_eq!(u64_at(&bytes, 0x10), 56);
    assert_eq!(u64_at(&bytes, 0x30), 56 + 256);
    let index = u64_at(&bytes, 0x18);
    assert_eq!(index, 56 + 256 + 2 * 96);
    let data = u64_at(&bytes, 0x20);
    assert_eq!(data, index + 3 * 16);
    // Primeira entrada do índice aponta para a área de dados e inclui o cabeçalho de 22 bytes.
    assert_eq!(u64_at(&bytes, index as usize), data);
    assert_eq!(u32_at(&bytes, index as usize + 8), 22 + 60 * 800);
    assert_eq!(&bytes[data as usize..data as usize + 4], b"XTG\0");
    // Capítulo 1 termina na página anterior ao capítulo 2.
    let c0 = (56 + 256) as usize;
    assert_eq!((u16_at(&bytes, c0 + 80), u16_at(&bytes, c0 + 82)), (0, 1));
    let c1 = c0 + 96;
    assert_eq!((u16_at(&bytes, c1 + 80), u16_at(&bytes, c1 + 82)), (2, 2));
}

#[test]
fn round_trip_xtch() {
    let pages = [page(0), page(85), page(170), page(255)];
    let bytes = build(ContainerKind::Xtch, &pages);
    assert_eq!(&bytes[..4], b"XTCH");
    let mut r = XtcReader::new(Cursor::new(bytes), &Limits::default()).unwrap();
    assert_eq!(r.page_count(), 4);
    assert_eq!(
        r.header().metadata.title.as_deref(),
        Some("Dom Casmurro — edição de teste")
    );
    assert_eq!(r.header().cover_page, Some(0));
    assert_eq!(r.chapters().len(), 2);
    for (i, p) in pages.iter().enumerate() {
        assert_eq!(&r.read_page(i).unwrap(), p);
    }
    assert!(r.read_page(4).is_err());
}

#[test]
fn utf8_fields_truncate_on_char_boundary() {
    let mut buf = [0u8; 16];
    put_str(&mut buf, "ááááááááááá"); // 2 bytes cada
    assert_eq!(buf[15], 0);
    assert!(std::str::from_utf8(&buf[..buf.iter().position(|&b| b == 0).unwrap()]).is_ok());
}

#[test]
fn rejects_corrupt_containers() {
    let good = build(ContainerKind::Xtc, &[page(0)]);
    let limits = Limits::default();
    assert!(XtcReader::new(Cursor::new(good[..40].to_vec()), &limits).is_err());
    let mut bad_magic = good.clone();
    bad_magic[0] = b'Y';
    assert!(XtcReader::new(Cursor::new(bad_magic), &limits).is_err());
    let mut zero_pages = good.clone();
    zero_pages[6] = 0;
    assert!(XtcReader::new(Cursor::new(zero_pages), &limits).is_err());
    let mut bad_index = good.clone();
    let idx = u64_at(&good, 0x18) as usize;
    bad_index[idx..idx + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(XtcReader::new(Cursor::new(bad_index), &limits).is_err());
    let truncated = good[..good.len() - 10].to_vec();
    assert!(XtcReader::new(Cursor::new(truncated), &limits).is_err());
}

#[test]
fn writer_enforces_page_count() {
    let mut w = XtcWriter::begin(
        Cursor::new(Vec::new()),
        ContainerKind::Xtc,
        1,
        &XtcInfo::default(),
    )
    .unwrap();
    w.write_page(&page(0)).unwrap();
    assert!(w.write_page(&page(0)).is_err());
    let w = XtcWriter::begin(
        Cursor::new(Vec::new()),
        ContainerKind::Xtc,
        2,
        &XtcInfo::default(),
    )
    .unwrap();
    assert!(w.finish().is_err());
    assert!(
        XtcWriter::begin(
            Cursor::new(Vec::new()),
            ContainerKind::Xtc,
            0,
            &XtcInfo::default()
        )
        .is_err()
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(256))]
    #[test]
    fn reader_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..600)) {
        let _ = XtcReader::new(Cursor::new(data), &Limits::default());
    }
}
