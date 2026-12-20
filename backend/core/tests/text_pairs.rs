//! Integração: pares envolvendo TXT e EPUB (paginação, extração e validação EPUBCheck).
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Cursor;
use std::path::{Path, PathBuf};

use common::*;
use ereader_core::model::{Block, EncodedImage, FlowDocument, Metadata, PagedSource};
use ereader_core::pdf::PdfSource;
use ereader_core::xtc::XtcReader;
use ereader_core::{Format, Limits};

const LONG_TEXT: &str = "Capítulo primeiro\n\nEste texto foi escrito para os testes do conversor. \
Ele tem acentuação — ação, coração, pão — e aspas “curvas”.\n\n";

fn txt(dir: &Path, name: &str, paragraphs: usize) -> PathBuf {
    let mut s = LONG_TEXT.to_string();
    for i in 0..paragraphs {
        s.push_str(&format!(
            "Parágrafo {i}. Uma frase comprida e própria, repetida para encher a página. \n\n"
        ));
    }
    let p = dir.join(name);
    std::fs::write(&p, s).unwrap();
    p
}

fn sample_epub(dir: &Path) -> PathBuf {
    let png = {
        let mut c = Cursor::new(Vec::new());
        image::GrayImage::from_fn(300, 200, |x, _| image::Luma([(x % 255) as u8]))
            .write_to(&mut c, image::ImageFormat::Png)
            .unwrap();
        c.into_inner()
    };
    let mut blocks = vec![Block::Heading {
        level: 1,
        text: "Um".into(),
    }];
    for i in 0..30 {
        blocks.push(Block::Paragraph(format!(
            "Texto do capítulo um, parágrafo {i}, com conteúdo suficiente."
        )));
    }
    blocks.push(Block::Image {
        image: EncodedImage {
            bytes: png.clone(),
            mime: "image/png".into(),
        },
        alt: "gráfico".into(),
    });
    blocks.push(Block::Heading {
        level: 1,
        text: "Dois".into(),
    });
    blocks.push(Block::Paragraph("Fim do livro de teste.".into()));
    let doc = FlowDocument {
        metadata: Metadata {
            title: Some("Livro de Teste".into()),
            authors: vec!["Autora Fictícia".into()],
            language: Some("pt-BR".into()),
            ..Default::default()
        },
        cover: Some(EncodedImage {
            bytes: png,
            mime: "image/png".into(),
        }),
        blocks,
    };
    let p = dir.join("livro.epub");
    let mut f = std::fs::File::create(&p).unwrap();
    ereader_core::epub::write(&doc, &mut f).unwrap();
    p
}

/// Valida com o EPUBCheck quando disponível (EPUBCHECK_JAR ou vendor/epubcheck).
fn epubcheck(path: &Path) {
    let jar = std::env::var_os("EPUBCHECK_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../vendor/epubcheck/epubcheck-5.4.0/epubcheck.jar")
        });
    if !jar.exists() {
        eprintln!("EPUBCheck ausente; validação pulada (scripts/fetch-epubcheck.sh)");
        return;
    }
    let out = std::process::Command::new("java")
        .arg("-jar")
        .arg(&jar)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "EPUBCheck falhou:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn txt_to_every_format() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = txt(dir.path(), "texto.txt", 80);

    let xtc = run(&request(vec![src.clone()], Format::Xtc, dir.path())).unwrap();
    assert!(xtc.pages >= 3, "páginas: {}", xtc.pages);
    let r = XtcReader::open(&xtc.outputs[0].path, &Limits::default()).unwrap();
    assert_eq!(r.page_count(), xtc.pages);
    assert_eq!(r.chapters().len(), 0, "TXT não tem títulos");

    let xtch = run(&request(vec![src.clone()], Format::Xtch, dir.path())).unwrap();
    assert_eq!(xtch.pages, xtc.pages, "mesma paginação para 1 bit e 4 tons");

    let pdf = run(&request(vec![src.clone()], Format::Pdf, dir.path())).unwrap();
    let mut p = PdfSource::open(&pdf.outputs[0].path, None, &Limits::default()).unwrap();
    assert_eq!(p.page_count(), pdf.pages);
    let text = p.page_text(0).unwrap().unwrap();
    assert!(
        text.contains("Capítulo primeiro"),
        "PDF de texto deve ser pesquisável: {text:?}"
    );

    let bmp = run(&request(vec![src.clone()], Format::Bmp, dir.path())).unwrap();
    assert_eq!(bmp.outputs.len(), xtc.pages);

    let epub = run(&request(vec![src.clone()], Format::Epub, dir.path())).unwrap();
    epubcheck(&epub.outputs[0].path);
    let (doc, _) = ereader_core::epub::read(&epub.outputs[0].path, &Limits::default()).unwrap();
    assert!(doc.plain_text().contains("Parágrafo 79."));
}

#[test]
fn epub_to_text_pdf_and_xtc() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = sample_epub(dir.path());
    epubcheck(&src);

    let t = run(&request(vec![src.clone()], Format::Txt, dir.path())).unwrap();
    assert!(t.warnings.iter().any(|w| w.code == "images_lost"));
    let text = std::fs::read_to_string(&t.outputs[0].path).unwrap();
    let a = text.find("parágrafo 0,").unwrap();
    let b = text.find("Fim do livro").unwrap();
    assert!(a < b);

    let x = run(&request(vec![src.clone()], Format::Xtch, dir.path())).unwrap();
    let r = XtcReader::open(&x.outputs[0].path, &Limits::default()).unwrap();
    assert_eq!(r.header().metadata.title.as_deref(), Some("Livro de Teste"));
    let ch = r.chapters();
    assert_eq!(
        ch.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        ["Um", "Dois"]
    );
    assert!(ch[0].start_page >= 1, "a capa ocupa a primeira página");

    let pdf = run(&request(vec![src.clone()], Format::Pdf, dir.path())).unwrap();
    assert!(pdf.pages >= 2);

    // EPUB → EPUB também é válido (reempacota de forma simplificada).
    let e = run(&request(vec![src], Format::Epub, dir.path())).unwrap();
    epubcheck(&e.outputs[0].path);
}

#[test]
fn pdf_with_text_to_epub() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("texto.pdf");
    text_pdf(&src, 3);
    let e = run(&request(vec![src], Format::Epub, dir.path())).unwrap();
    epubcheck(&e.outputs[0].path);
    let (doc, _) = ereader_core::epub::read(&e.outputs[0].path, &Limits::default()).unwrap();
    assert!(doc.plain_text().contains("Pagina 3"));
}

#[test]
fn text_options_change_pagination() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = txt(dir.path(), "fonte.txt", 60);
    let small = run(&request(vec![src.clone()], Format::Xtc, dir.path()))
        .unwrap()
        .pages;
    let mut req = request(vec![src], Format::Xtc, dir.path());
    req.options.text.font_size = 14.0;
    req.options.text.margin_mm = 8.0;
    let large = run(&req).unwrap().pages;
    assert!(large > small, "{large} > {small}");
}

#[test]
fn invalid_text_files_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("binario.txt");
    std::fs::write(&bin, [0u8, 159, 146, 150, 0, 1, 2, 3]).unwrap();
    let err = run(&request(vec![bin], Format::Xtc, dir.path())).unwrap_err();
    assert!(
        matches!(err.code(), "unsupported_format" | "invalid_encoding"),
        "{}",
        err.code()
    );

    let fake = dir.path().join("falso.epub");
    std::fs::write(&fake, b"PK\x03\x04 lixo que nao e zip").unwrap();
    assert_eq!(
        run(&request(vec![fake], Format::Txt, dir.path()))
            .unwrap_err()
            .code(),
        "corrupt"
    );
}

/// Gera um PDF "escaneado" (só imagens) a partir de texto diagramado.
fn scanned_pdf(dir: &Path) -> PathBuf {
    let src = txt(dir, "fonte_ocr.txt", 0);
    let mut req = request(vec![src], Format::Bmp, dir);
    req.options.depth = ereader_core::imaging::Depth::Gray8;
    req.options.image.dither = false;
    req.options.text.font_size = 14.0;
    let bmp = run(&req).unwrap();
    let mut pdf_req = request(
        bmp.outputs.iter().map(|o| o.path.clone()).collect(),
        Format::Pdf,
        dir,
    );
    pdf_req.output_stem = Some("escaneado".into());
    pdf_req.options.depth = ereader_core::imaging::Depth::Gray8;
    pdf_req.options.image.dither = false;
    run(&pdf_req).unwrap().outputs[0].path.clone()
}

#[test]
fn scanned_input_without_ocr_is_reported() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let pdf = scanned_pdf(dir.path());
    let info = ereader_core::inspect(&pdf, None, &Limits::default()).unwrap();
    assert_eq!(info.has_text, Some(false));
    let w = ereader_core::pipeline::plan_warnings(
        Format::Pdf,
        Some(false),
        &ereader_core::ConvertOptions {
            target: Format::Txt,
            ..Default::default()
        },
    );
    assert!(w.iter().any(|w| w.code == "ocr"));
    let mut req = request(vec![pdf], Format::Txt, dir.path());
    req.options.ocr.enabled = false;
    assert_eq!(run(&req).unwrap_err().code(), "ocr_unavailable");
}

#[test]
fn scanned_pdf_to_txt_with_ocr_when_available() {
    setup_pdfium();
    if ereader_core::ocr::Tesseract::locate().is_err() {
        eprintln!("Tesseract ausente; teste de OCR ponta a ponta pulado");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let pdf = scanned_pdf(dir.path());
    let report = run(&request(vec![pdf], Format::Txt, dir.path())).unwrap();
    assert!(report.warnings.iter().any(|w| w.code == "ocr_used"));
    let text = std::fs::read_to_string(&report.outputs[0].path)
        .unwrap()
        .to_lowercase();
    assert!(text.contains("conversor"), "{text}");
}
