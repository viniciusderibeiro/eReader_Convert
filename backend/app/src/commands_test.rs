//! Testes de `commands.rs`.

use super::*;

#[test]
fn only_existing_converted_files_can_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| {
        let p = dir.path().join(name);
        std::fs::write(&p, b"x").unwrap();
        p
    };
    assert!(check_output(&file("livro.XTCH")).is_ok());
    for name in ["virus.exe", "script.bat", "sem-extensao", "livro.pdf.lnk"] {
        let e = check_output(&file(name)).unwrap_err();
        assert_eq!(e.code, "unsupported_format", "{name}");
    }
    let gone = check_output(&dir.path().join("apagado.pdf")).unwrap_err();
    assert_eq!(gone.code, "not_found");
    let folder = dir.path().join("pasta.pdf");
    std::fs::create_dir(&folder).unwrap();
    assert_eq!(check_output(&folder).unwrap_err().code, "not_found");
}

#[test]
fn core_errors_keep_their_code() {
    let e = CommandError::from(CoreError::WrongPassword);
    assert_eq!(e.code, "wrong_password");
    assert!(!e.message.is_empty());
}

#[test]
fn preview_is_a_png_in_base64() {
    let encoded = png_base64(&image::GrayImage::new(2, 2)).unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
}

#[test]
fn bmps_are_sorted_naturally() {
    let sorted = natural_sort(["p10.bmp", "p2.bmp"].map(PathBuf::from).to_vec());
    assert_eq!(sorted, ["p2.bmp", "p10.bmp"].map(PathBuf::from));
}

#[test]
fn text_preview_is_laid_out_once_per_file_and_text_options() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("livro.txt");
    std::fs::write(&path, "Um parágrafo de teste.\n\n".repeat(200)).unwrap();
    let mut request = PreviewRequest {
        inputs: vec![path],
        page: 0,
        profile: ereader_core::profile::x4_classic(),
        options: ConvertOptions::default(),
        password: None,
    };
    let cache = PreviewCache::default();
    let key = || cache.0.lock().unwrap().as_ref().map(|(k, _)| k.clone());
    let limits = Limits::default();

    let first = render_preview(&request, &limits, &cache).unwrap();
    assert!(first.page_count > 2);
    let k1 = key().expect("texto diagramado fica guardado");

    // Outra página e outro contraste reaproveitam a diagramação; outra fonte, não.
    request.page = 1;
    request.options.image.contrast = 20;
    let second = render_preview(&request, &limits, &cache).unwrap();
    assert_eq!((second.page, key().as_ref()), (1, Some(&k1)));
    assert_ne!(first.simulated, second.simulated);
    request.options.text.font_size = 16.0;
    let bigger = render_preview(&request, &limits, &cache).unwrap();
    assert!(bigger.page_count > first.page_count);
    assert_ne!(key(), Some(k1));
}
