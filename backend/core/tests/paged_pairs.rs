//! Integração: pares entre formatos paginados (PDF, XTC, XTCH, BMP), validação e segurança.

#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use ereader_core::imaging::Split;
use ereader_core::model::{PagedSource, RenderHint};
use ereader_core::output::ConflictPolicy;
use ereader_core::pdf::PdfSource;
use ereader_core::pipeline::ScreenPlan;
use ereader_core::progress::{CancelToken, Progress};
use ereader_core::xtc::XtcReader;
use ereader_core::{Format, Limits};

const HINT: RenderHint = RenderHint {
    max_width: 960,
    max_height: 1600,
};

fn pdf_page_count(path: &std::path::Path) -> usize {
    PdfSource::open(path, None, &Limits::default())
        .unwrap()
        .page_count()
}

#[test]
fn pdf_to_xtc_and_xtch_keep_page_count_and_header() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("livro.pdf");
    text_pdf(&src, 5);
    let before = std::fs::read(&src).unwrap();

    for (target, magic, ext) in [
        (Format::Xtc, b"XTC\0", "xtc"),
        (Format::Xtch, b"XTCH", "xtch"),
    ] {
        let report = run(&request(vec![src.clone()], target, dir.path())).unwrap();
        assert_eq!(report.pages, 5);
        let out = &report.outputs[0];
        assert_eq!(out.path, dir.path().join(format!("livro.{ext}")));
        assert_eq!(out.sha256.len(), 64);
        let bytes = std::fs::read(&out.path).unwrap();
        assert_eq!(&bytes[..4], magic);
        let mut r = XtcReader::open(&out.path, &Limits::default()).unwrap();
        assert_eq!(r.page_count(), 5);
        let page = r.read_page(0).unwrap();
        assert_eq!(page.dimensions(), (480, 800));
        // O quadrado preto desenhado no PDF aparece na página convertida.
        assert!(page.pixels().filter(|p| p.0[0] == 0).count() > 1000);
    }
    assert_eq!(
        std::fs::read(&src).unwrap(),
        before,
        "o original não pode mudar"
    );
    assert_eq!(
        report_sources_hash(&src),
        ereader_core::hash::sha256_bytes(&before)
    );
}

fn report_sources_hash(p: &std::path::Path) -> String {
    ereader_core::hash::sha256_file(p).unwrap()
}

#[test]
fn xtc_to_xtch_to_pdf_to_bmp_chain() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("cadeia.pdf");
    text_pdf(&src, 3);
    let xtc = run(&request(vec![src], Format::Xtc, dir.path()))
        .unwrap()
        .outputs[0]
        .path
        .clone();
    let xtch = run(&request(vec![xtc.clone()], Format::Xtch, dir.path())).unwrap();
    assert!(
        xtch.warnings
            .iter()
            .any(|w| w.code == "tones_not_recovered")
    );
    let xtch = xtch.outputs[0].path.clone();
    let pdf = run(&request(vec![xtch], Format::Pdf, dir.path()))
        .unwrap()
        .outputs[0]
        .path
        .clone();
    assert_eq!(pdf_page_count(&pdf), 3);
    let bmp = run(&request(vec![pdf], Format::Bmp, dir.path())).unwrap();
    assert_eq!(bmp.outputs.len(), 3);
    let names: Vec<_> = bmp
        .outputs
        .iter()
        .map(|o| o.path.file_name().unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "cadeia (2)_001.bmp",
            "cadeia (2)_002.bmp",
            "cadeia (2)_003.bmp"
        ]
    );
}

#[test]
fn multiple_bmps_keep_given_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut inputs = Vec::new();
    for n in [3u32, 1, 2] {
        let p = dir.path().join(format!("p{n}.bmp"));
        numbered_bmp(&p, n);
        inputs.push(p);
    }
    ereader_core::bmp::natural_sort(&mut inputs);
    let mut req = request(inputs, Format::Xtc, dir.path());
    req.output_stem = Some("album".into());
    req.options.image.dither = false;
    let report = run(&req).unwrap();
    let mut r = XtcReader::open(&report.outputs[0].path, &Limits::default()).unwrap();
    // Página n tem n barras pretas: a quantidade de preto cresce com a ordem natural.
    let blacks: Vec<usize> = (0..3)
        .map(|i| {
            r.render_page(i, HINT)
                .unwrap()
                .pixels()
                .filter(|p| p.0[0] == 0)
                .count()
        })
        .collect();
    assert!(blacks[0] < blacks[1] && blacks[1] < blacks[2], "{blacks:?}");
}

#[test]
fn mixed_inputs_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let b = dir.path().join("a.bmp");
    numbered_bmp(&b, 1);
    let t = dir.path().join("a.txt");
    std::fs::write(&t, "texto").unwrap();
    let err = run(&request(vec![b, t], Format::Xtc, dir.path())).unwrap_err();
    assert_eq!(err.code(), "unsupported_conversion");
}

#[test]
fn corrupt_and_disguised_files_are_rejected() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("falso.pdf");
    std::fs::write(&fake, b"%PDF-1.7\nisto nao e um pdf de verdade").unwrap();
    assert_eq!(
        run(&request(vec![fake], Format::Xtc, dir.path()))
            .unwrap_err()
            .code(),
        "corrupt"
    );

    let renamed = dir.path().join("imagem.pdf");
    numbered_bmp(&renamed, 1);
    assert_eq!(
        run(&request(vec![renamed], Format::Xtc, dir.path()))
            .unwrap_err()
            .code(),
        "extension_mismatch"
    );

    let bad_xtc = dir.path().join("ruim.xtc");
    std::fs::write(&bad_xtc, b"XTC\0lixo").unwrap();
    assert_eq!(
        run(&request(vec![bad_xtc], Format::Pdf, dir.path()))
            .unwrap_err()
            .code(),
        "corrupt"
    );
    // Nenhuma saída nem temporário foi deixado.
    assert_eq!(files(dir.path()), ["falso.pdf", "imagem.pdf", "ruim.xtc"]);
}

#[test]
fn password_protected_pdf() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = fixture("protegido.pdf");
    let mut req = request(vec![src.clone()], Format::Xtc, dir.path());
    assert_eq!(run(&req).unwrap_err().code(), "password_required");
    req.password = Some("errada".into());
    assert_eq!(run(&req).unwrap_err().code(), "wrong_password");
    req.password = Some("senha123".into());
    let report = run(&req).unwrap();
    assert_eq!(report.pages, 1);
    let info = ereader_core::inspect(&src, None, &Limits::default()).unwrap();
    assert!(info.needs_password);
}

#[test]
fn cancellation_leaves_no_files() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("grande.pdf");
    text_pdf(&src, 30);
    let out = dir.path().join("saida");
    std::fs::create_dir(&out).unwrap();
    let req = request(vec![src], Format::Xtch, &out);
    let cancel = CancelToken::new();
    let c2 = cancel.clone();
    let progress = move |p: Progress| {
        if p.done >= 5 {
            c2.cancel();
        }
    };
    let err = ereader_core::convert(&req, &progress, &cancel).unwrap_err();
    assert_eq!(err.code(), "cancelled");
    assert!(files(&out).is_empty(), "{:?}", files(&out));
}

#[test]
fn page_limit_is_enforced() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("paginas.pdf");
    text_pdf(&src, 4);
    let mut req = request(vec![src], Format::Xtc, dir.path());
    req.limits.max_pages = 3;
    assert_eq!(run(&req).unwrap_err().code(), "limit_exceeded");
}

#[test]
fn conflict_policies() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("c.pdf");
    text_pdf(&src, 1);
    std::fs::write(dir.path().join("c.xtc"), b"antigo").unwrap();

    let mut req = request(vec![src.clone()], Format::Xtc, dir.path());
    req.conflict = ConflictPolicy::Skip;
    let r = run(&req).unwrap();
    assert!(r.skipped && r.outputs.is_empty());
    assert_eq!(std::fs::read(dir.path().join("c.xtc")).unwrap(), b"antigo");

    req.conflict = ConflictPolicy::Rename;
    assert_eq!(
        run(&req).unwrap().outputs[0].path,
        dir.path().join("c (2).xtc")
    );

    req.conflict = ConflictPolicy::Overwrite;
    run(&req).unwrap();
    assert_eq!(
        &std::fs::read(dir.path().join("c.xtc")).unwrap()[..4],
        b"XTC\0"
    );

    // Converter PDF → PDF na mesma pasta nunca sobrescreve o original.
    let mut same = request(vec![src.clone()], Format::Pdf, dir.path());
    same.conflict = ConflictPolicy::Overwrite;
    assert_eq!(
        run(&same).unwrap().outputs[0].path,
        dir.path().join("c (2).pdf")
    );
}

#[test]
fn pdf_output_is_readable_and_searchable() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("busca.pdf");
    text_pdf(&src, 2);
    let report = run(&request(vec![src], Format::Pdf, dir.path())).unwrap();
    let mut pdf = PdfSource::open(&report.outputs[0].path, None, &Limits::default()).unwrap();
    assert_eq!(pdf.page_count(), 2);
    let text = pdf.page_text(1).unwrap().unwrap_or_default();
    assert!(text.contains("Pagina 2"), "texto: {text:?}");
    let img = pdf.render_page(0, HINT).unwrap();
    assert!(img.width() > 0);
}

#[test]
fn pdf_with_text_to_txt() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("texto.pdf");
    text_pdf(&src, 2);
    let report = run(&request(vec![src], Format::Txt, dir.path())).unwrap();
    let txt = std::fs::read_to_string(&report.outputs[0].path).unwrap();
    let p1 = txt.find("Pagina 1").unwrap();
    let p2 = txt.find("Pagina 2").unwrap();
    assert!(p1 < p2, "ordem de leitura");
}

#[test]
fn split_pages_multiply_screens_and_keep_order_and_text() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("faixas.pdf");
    text_pdf(&src, 2);

    let mut req = request(vec![src.clone()], Format::Xtc, dir.path());
    req.options.image.split = Split::Three;
    req.options.pdf_layout = ereader_core::options::PdfLayout::Page;
    let report = run(&req).unwrap();
    assert_eq!(report.pages, 6);
    let mut r = XtcReader::open(&report.outputs[0].path, &Limits::default()).unwrap();
    assert_eq!(r.page_count(), 6);
    for i in 0..6 {
        assert_eq!(r.read_page(i).unwrap().dimensions(), (480, 800));
    }

    // A pré-visualização mostra exatamente o que foi gravado.
    let mut pdf = PdfSource::open(&src, None, &Limits::default()).unwrap();
    let plan = ScreenPlan::new(&mut pdf, &req.profile, &req.options).unwrap();
    assert_eq!(plan.screen_count(), 6);
    for i in [0, 2, 5] {
        assert_eq!(
            plan.preview(&mut pdf, i).unwrap().1,
            r.read_page(i).unwrap()
        );
    }
    assert!(plan.preview(&mut pdf, 6).is_err());

    req.options.target = Format::Pdf;
    let out = run(&req).unwrap().outputs[0].path.clone();
    let mut pdf = PdfSource::open(&out, None, &Limits::default()).unwrap();
    assert_eq!(pdf.page_count(), 6);
    let text = pdf.page_text(3).unwrap().unwrap_or_default();
    assert!(text.contains("Pagina 2"), "texto: {text:?}");
}

#[test]
fn split_respects_the_page_limit() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("limite.pdf");
    text_pdf(&src, 2);
    let mut req = request(vec![src], Format::Xtc, dir.path());
    req.options.image.split = Split::Three;
    req.options.pdf_layout = ereader_core::options::PdfLayout::Page;
    req.limits.max_pages = 5;
    assert_eq!(run(&req).unwrap_err().code(), "limit_exceeded");
}

#[test]
fn ready_pages_are_copied_without_loss() {
    setup_pdfium();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("pronto.pdf");
    text_pdf(&src, 2);
    let first = run(&request(vec![src], Format::Xtch, dir.path())).unwrap();
    let again = run(&request(
        vec![first.outputs[0].path.clone()],
        Format::Xtch,
        dir.path(),
    ))
    .unwrap();
    let mut a = XtcReader::open(&first.outputs[0].path, &Limits::default()).unwrap();
    let mut b = XtcReader::open(&again.outputs[0].path, &Limits::default()).unwrap();
    for i in 0..2 {
        assert_eq!(a.read_page(i).unwrap(), b.read_page(i).unwrap());
    }
}
