//! Testes de `reader.rs`.

use super::*;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        z.start_file(*name, SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

const CONTAINER: &[u8] =
    b"<container><rootfiles><rootfile full-path=\"c.opf\"/></rootfiles></container>";
const OPF: &[u8] = b"<package><metadata><title>X</title></metadata><manifest><item id=\"a\" href=\"a.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine><itemref idref=\"a\"/></spine></package>";

#[test]
fn rejects_drm() {
    let enc = b"<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#aes128-cbc\"/></EncryptedData></encryption>";
    let z = build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER),
        ("META-INF/encryption.xml", enc),
        ("c.opf", OPF),
        ("a.xhtml", b"<html><body><p>oi</p></body></html>"),
    ]);
    assert_eq!(
        read_from(Cursor::new(z), &Limits::default())
            .unwrap_err()
            .code(),
        "drm"
    );
    // Ofuscação de fonte não é DRM.
    let font = b"<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.idpf.org/2008/embedding\"/></EncryptedData></encryption>";
    let z = build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER),
        ("META-INF/encryption.xml", font),
        ("c.opf", OPF),
        ("a.xhtml", b"<html><body><p>oi</p></body></html>"),
    ]);
    assert!(read_from(Cursor::new(z), &Limits::default()).is_ok());
}

#[test]
fn rejects_malicious_paths_and_bombs() {
    let z = build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("../../evil.txt", b"x"),
    ]);
    assert_eq!(
        read_from(Cursor::new(z), &Limits::default())
            .unwrap_err()
            .code(),
        "corrupt"
    );

    let big = vec![b'a'; 4 * 1024 * 1024];
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("mimetype", SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"application/epub+zip").unwrap();
    z.start_file(
        "bomba.xhtml",
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
    )
    .unwrap();
    z.write_all(&big).unwrap();
    let z = z.finish().unwrap().into_inner();
    assert_eq!(
        read_from(Cursor::new(z), &Limits::default())
            .unwrap_err()
            .code(),
        "limit_exceeded"
    );
}

#[test]
fn rejects_missing_mimetype_and_empty_spine() {
    let z = build_zip(&[("META-INF/container.xml", CONTAINER)]);
    assert_eq!(
        read_from(Cursor::new(z), &Limits::default())
            .unwrap_err()
            .code(),
        "corrupt"
    );
}

#[test]
fn warns_about_scripts_and_external() {
    let z = build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER),
        ("c.opf", OPF),
        ("a.xhtml", b"<html><body><script>x()</script><p>oi <a href=\"http://x.com\">l</a></p><img src=\"http://x.com/a.png\"/></body></html>"),
    ]);
    let (doc, w) = read_from(Cursor::new(z), &Limits::default()).unwrap();
    assert_eq!(doc.plain_text(), "oi l");
    let codes: Vec<_> = w.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes, ["scripts_ignored", "external_ignored"]);
}

#[test]
fn resolves_hrefs_safely() {
    assert_eq!(
        resolve_href("OEBPS/text/a.xhtml", "../img/x%20y.png#f").as_deref(),
        Some("OEBPS/img/x y.png")
    );
    assert_eq!(resolve_href("a.xhtml", "../../x.png"), None);
    assert_eq!(resolve_href("a/b.xhtml", "/etc/passwd"), None);
    assert_eq!(resolve_href("a/b.xhtml", "C:\\x"), None);
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]
    #[test]
    fn reader_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..800)) {
        let _ = read_from(Cursor::new(data), &Limits::default());
    }
}
