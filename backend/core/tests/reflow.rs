//! Integração: PDF de livro com texto → refluxo para o aparelho (issue #6, D-A15).
//!
//! O livro de teste é gerado aqui mesmo pelo typst, em A5, com títulos em três tamanhos e imagem; depois é aberto pelo PDFium como qualquer PDF.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Cursor;
use std::path::{Path, PathBuf};

use common::*;
use ereader_core::model::{Block, EncodedImage, FlowDocument, Metadata, PagedSource, RenderHint};
use ereader_core::options::{ConvertOptions, FontFamily, PdfLayout};
use ereader_core::pdf::PdfSource;
use ereader_core::profile::DeviceProfile;
use ereader_core::progress::CancelToken;
use ereader_core::xtc::XtcReader;
use ereader_core::{Format, Limits};

fn a5() -> DeviceProfile {
    DeviceProfile {
        id: "a5".into(),
        name: "A5".into(),
        width: 420,
        height: 595,
        ppi: 72,
        formats: Format::ALL.to_vec(),
        default_format: Format::Pdf,
        confirmed: true,
        notes: None,
    }
}

fn book_pdf(dir: &Path) -> PathBuf {
    let png = {
        let mut c = Cursor::new(Vec::new());
        image::GrayImage::from_fn(400, 260, |x, y| image::Luma([((x + y) % 255) as u8]))
            .write_to(&mut c, image::ImageFormat::Png)
            .unwrap();
        c.into_inner()
    };
    let mut blocks = Vec::new();
    for (n, name) in ["Um", "Dois", "Três"].iter().enumerate() {
        blocks.push(Block::Heading {
            level: 1,
            text: format!("Capítulo {name}"),
        });
        for i in 0..12 {
            blocks.push(Block::Paragraph(format!(
                "Parágrafo {n}.{i} do livro, com uma frase longa o bastante para ocupar mais de \
                 uma linha na página A5 e testar a junção das linhas do mesmo parágrafo."
            )));
        }
        blocks.push(Block::Heading {
            level: 3,
            text: format!("Seção do capítulo {name}"),
        });
        for i in 0..4 {
            blocks.push(Block::Paragraph(format!("Texto da seção {n}.{i}, curto.")));
        }
        if n == 1 {
            blocks.push(Block::Image {
                image: EncodedImage {
                    bytes: png.clone(),
                    mime: "image/png".into(),
                },
                alt: String::new(),
            });
        }
    }
    let doc = FlowDocument {
        metadata: Metadata {
            title: Some("Livro de Teste".into()),
            language: Some("pt-BR".into()),
            ..Default::default()
        },
        blocks,
        ..Default::default()
    };
    let options = ConvertOptions {
        text: ereader_core::options::TextOptions {
            font: FontFamily::Serif,
            font_size: 10.0,
            margin_mm: 15.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let path = dir.join("livro.pdf");
    let mut f = std::fs::File::create(&path).unwrap();
    ereader_core::layout::write_pdf(&doc, &a5(), &options, &mut f, &CancelToken::new()).unwrap();
    path
}

#[test]
fn book_pdf_is_reflowed_with_hierarchy_and_images() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let pdf = book_pdf(dir.path());
    let mut src = PdfSource::open(&pdf, None, &Limits::default()).unwrap();
    let doc = src
        .reflow(&CancelToken::new())
        .unwrap()
        .expect("PDF com texto");

    let texts: Vec<_> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    let chapters: Vec<String> = texts
        .iter()
        .filter(|t| t.chapter)
        .map(|t| t.plain())
        .collect();
    assert_eq!(
        chapters,
        ["Capítulo Um", "Capítulo Dois", "Capítulo Três"],
        "{:#?}",
        texts
            .iter()
            .map(|t| (t.heading, t.plain()))
            .collect::<Vec<_>>()
    );
    let sections: Vec<_> = texts
        .iter()
        .filter(|t| t.heading.is_some() && !t.chapter)
        .collect();
    assert_eq!(sections.len(), 3);
    assert!(sections.iter().all(|t| t.heading > Some(1)));
    assert!(sections[0].plain().starts_with("Seção do capítulo Um"));

    // Parágrafos inteiros, com as linhas unidas.
    let p = texts
        .iter()
        .find(|t| t.plain().starts_with("Parágrafo 0.3 "))
        .expect("parágrafo 0.3");
    assert!(p.plain().ends_with("mesmo parágrafo."), "{}", p.plain());
    assert_eq!(
        texts
            .iter()
            .filter(|t| t.plain().starts_with("Parágrafo "))
            .count(),
        36
    );
    assert_eq!(doc.image_count(), 1);
}

fn render_all(src: &mut PdfSource) -> Vec<image::GrayImage> {
    let hint = RenderHint {
        max_width: 420,
        max_height: 595,
    };
    (0..src.page_count())
        .map(|i| src.render_page(i, hint).unwrap())
        .collect()
}

#[test]
fn extraction_leaves_the_pages_untouched_and_keeps_the_picture() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let pdf = book_pdf(dir.path());
    let mut src = PdfSource::open(&pdf, None, &Limits::default()).unwrap();
    let before = render_all(&mut src);
    let doc = src.reflow(&CancelToken::new()).unwrap().unwrap();
    assert!(
        render_all(&mut src) == before,
        "a extração alterou a página"
    );

    // A figura do livro é um degradê: precisa ter tons claros, médios e escuros.
    let picture = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::Image { image, .. } => Some(image::load_from_memory(&image.bytes).unwrap()),
            _ => None,
        })
        .unwrap()
        .to_luma8();
    let ratio = f64::from(picture.width()) / f64::from(picture.height());
    assert!((ratio - 400.0 / 260.0).abs() < 0.02, "proporção {ratio}");
    let share = |lo: u8, hi: u8| {
        let n = picture
            .pixels()
            .filter(|p| (lo..=hi).contains(&p.0[0]))
            .count();
        n as f64 / picture.pixels().len() as f64
    };
    for (lo, hi) in [(0, 84), (85, 169), (170, 255)] {
        assert!(share(lo, hi) > 0.2, "tons {lo}–{hi}: {}", share(lo, hi));
    }
}

/// PDF só com imagens: continua paginado e não pode sair em branco.
#[test]
fn scanned_pdf_stays_as_visible_pages() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let bmp = dir.path().join("pagina.bmp");
    numbered_bmp(&bmp, 1);
    let mut req = request(vec![bmp], Format::Pdf, dir.path());
    req.output_stem = Some("escaneado".into());
    let pdf = run(&req).unwrap().outputs[0].path.clone();

    let mut src = PdfSource::open(&pdf, None, &Limits::default()).unwrap();
    let before = render_all(&mut src);
    assert!(
        before[0].pixels().any(|p| p.0[0] < 128),
        "página com conteúdo"
    );
    assert!(src.reflow(&CancelToken::new()).unwrap().is_none());
    assert!(render_all(&mut src) == before);
}

#[test]
fn reflowed_pdf_becomes_xtc_with_chapters() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let pdf = book_pdf(dir.path());
    let out = dir.path().join("saida");
    std::fs::create_dir(&out).unwrap();

    let reflow = run(&request(vec![pdf.clone()], Format::Xtc, &out)).unwrap();
    assert!(reflow.warnings.iter().any(|w| w.code == "pdf_reflow"));
    let r = XtcReader::open(&reflow.outputs[0].path, &Limits::default()).unwrap();
    let titles: Vec<String> = r.chapters().into_iter().map(|c| c.title).collect();
    assert_eq!(titles, ["Capítulo Um", "Capítulo Dois", "Capítulo Três"]);
    // Letras no tamanho do aparelho: mais telas que as páginas A5 de origem.
    let original = PdfSource::open(&pdf, None, &Limits::default())
        .unwrap()
        .page_count();
    assert!(reflow.pages > original, "{} <= {original}", reflow.pages);

    let mut req = request(vec![pdf], Format::Xtc, &out);
    req.options.pdf_layout = PdfLayout::Page;
    let page = run(&req).unwrap();
    assert_eq!(page.pages, original, "página inteira: uma tela por página");
}
