//! Testes de `reader.rs`. Exigem o PDFium baixado por `scripts/fetch-pdfium.*`.

use super::*;

fn setup() {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium");
    set_library_dir(vendor.join(if cfg!(windows) {
        "win-x64/bin"
    } else {
        "linux-x64/lib"
    }));
}

fn protected() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/protegido.pdf")
}

fn open_error(path: &Path, password: Option<&str>) -> &'static str {
    match PdfSource::open(path, password, &Limits::default()) {
        Ok(_) => panic!("deveria falhar"),
        Err(e) => e.code(),
    }
}

#[test]
fn password_is_required_and_checked() {
    setup();
    assert_eq!(open_error(&protected(), None), "password_required");
    assert_eq!(open_error(&protected(), Some("")), "password_required");
    assert_eq!(open_error(&protected(), Some("errada")), "wrong_password");
}

#[test]
fn reads_text_and_renders_within_the_hint() {
    setup();
    let mut src = PdfSource::open(&protected(), Some("senha123"), &Limits::default()).unwrap();
    assert_eq!(src.page_count(), 1);
    let text = src.page_text(0).unwrap().unwrap();
    assert!(text.contains("Documento protegido"), "{text:?}");
    let hint = RenderHint {
        max_width: 480,
        max_height: 800,
    };
    let img = src.render_page(0, hint).unwrap();
    assert_eq!(img.width(), 480);
    assert!(img.height() <= 800);
    assert!(img.pixels().any(|p| p.0[0] < 128), "página em branco");
    assert!(src.render_page(1, hint).is_err(), "página inexistente");
}

#[test]
fn rejects_files_that_are_not_pdf() {
    setup();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), b"%PDF-1.4\nlixo").unwrap();
    assert_eq!(open_error(file.path(), None), "corrupt");
}

#[test]
fn cleans_metadata_values() {
    assert_eq!(clean(" T\u{ed}tulo\0 ").as_deref(), Some("T\u{ed}tulo"));
    assert_eq!(clean(" \0 "), None);
}
