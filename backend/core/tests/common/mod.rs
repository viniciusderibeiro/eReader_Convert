//! Utilidades dos testes de integração. Todo material de teste é gerado aqui (sem direitos de
//! terceiros).
#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use ereader_core::pipeline::{ConvertReport, ConvertRequest};
use ereader_core::profile::x4_classic;
use ereader_core::progress::{CancelToken, NoProgress};
use ereader_core::{ConvertOptions, Format, Limits};
use image::{GrayImage, Luma};

/// Configura o caminho do PDFium baixado por `scripts/fetch-pdfium.*`, se não houver um definido.
pub fn setup_pdfium() {
    if std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH").is_some() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = if cfg!(windows) {
        root.join("vendor/pdfium/win-x64/bin")
    } else {
        root.join("vendor/pdfium/linux-x64/lib")
    };
    ereader_core::pdf::reader::set_library_dir(dir);
}

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// PDF mínimo com texto real (Helvetica), `pages` páginas, cada uma com "Pagina N".
pub fn text_pdf(path: &Path, pages: usize) {
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
    objs.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            kids.join(" ")
        )
        .into_bytes(),
    );
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    for i in 0..pages {
        let content = format!(
            "BT /F1 28 Tf 72 700 Td (Pagina {}) Tj 0 -40 Td /F1 14 Tf \
             (Texto de exemplo gerado para testes do conversor.) Tj ET \
             0 0 0 rg 72 100 200 200 re f",
            i + 1
        );
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                5 + i * 2
            )
            .into_bytes(),
        );
        objs.push(
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
        );
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    std::fs::write(path, out).unwrap();
}

/// BMP de 8 bits com um número grande desenhado como barras (para conferir a ordem).
pub fn numbered_bmp(path: &Path, n: u32) {
    let img = GrayImage::from_fn(200, 300, |x, _| {
        if x / 10 < n * 2 && (x / 10) % 2 == 0 {
            Luma([0])
        } else {
            Luma([255])
        }
    });
    let mut f = std::fs::File::create(path).unwrap();
    ereader_core::bmp::write_gray_bmp(&mut f, &img).unwrap();
}

pub fn request(inputs: Vec<PathBuf>, target: Format, out: &Path) -> ConvertRequest {
    ConvertRequest {
        inputs,
        output_dir: Some(out.to_path_buf()),
        output_stem: None,
        profile: x4_classic(),
        options: ConvertOptions {
            target,
            ..Default::default()
        },
        conflict: Default::default(),
        limits: Limits::default(),
        password: None,
    }
}

pub fn run(req: &ConvertRequest) -> ereader_core::Result<ConvertReport> {
    ereader_core::convert(req, &NoProgress, &CancelToken::new())
}

/// Lista arquivos de uma pasta (inclui temporários ocultos).
pub fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}
