//! Testes de `format.rs`.

use super::*;
use std::io::Write;

#[test]
fn sniffs_signatures() {
    assert_eq!(sniff(b"%PDF-1.7\n..."), Some(Format::Pdf));
    assert_eq!(sniff(b"XTC\0\x00\x01"), Some(Format::Xtc));
    assert_eq!(sniff(b"XTCH\x00\x01"), Some(Format::Xtch));
    let mut bmp = b"BM".to_vec();
    bmp.resize(54, 0);
    assert_eq!(sniff(&bmp), Some(Format::Bmp));
    assert_eq!(sniff("Olá, mundo!\n".as_bytes()), Some(Format::Txt));
    assert_eq!(sniff(&[0u8, 1, 2, 3, 0, 0]), None);
}

#[test]
fn sniffs_epub_mimetype() {
    let mut z = b"PK\x03\x04".to_vec();
    z.extend_from_slice(&[0u8; 22]);
    z.extend_from_slice(&8u16.to_le_bytes());
    z.extend_from_slice(&0u16.to_le_bytes());
    z.extend_from_slice(b"mimetype");
    z.extend_from_slice(b"application/epub+zip");
    assert_eq!(sniff(&z), Some(Format::Epub));
}

#[test]
fn extension_must_match_content() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("falso.pdf");
    std::fs::File::create(&p)
        .unwrap()
        .write_all(b"apenas texto")
        .unwrap();
    let err = detect_file(&p, &Limits::default()).unwrap_err();
    assert_eq!(err.code(), "extension_mismatch");

    let ok = dir.path().join("ok.txt");
    std::fs::write(&ok, "texto").unwrap();
    assert_eq!(
        detect_file(&ok, &Limits::default()).unwrap().format,
        Format::Txt
    );
}

#[test]
fn missing_file_is_not_found() {
    let err = detect_file(Path::new("nao/existe.pdf"), &Limits::default()).unwrap_err();
    assert_eq!(err.code(), "not_found");
}

#[test]
fn size_limit_is_enforced() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.txt");
    std::fs::write(&p, vec![b'a'; 2048]).unwrap();
    let limits = Limits {
        max_file_bytes: 1024,
        ..Limits::default()
    };
    assert_eq!(
        detect_file(&p, &limits).unwrap_err().code(),
        "limit_exceeded"
    );
}

proptest::proptest! {
    #[test]
    fn sniff_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..512)) {
        let _ = sniff(&data);
    }
}
