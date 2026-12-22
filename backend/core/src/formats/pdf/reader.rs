//! Leitura e renderização de PDF com o PDFium (carregado dinamicamente).
//!
//! O PDFium distribuído (bblanchon/pdfium-binaries) não inclui o V8: JavaScript embutido nunca é
//! executado. Anexos e links são ignorados; apenas o conteúdo das páginas é renderizado.

use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::{CoreError, Result};
use crate::limits::Limits;
use crate::model::{Chapter, FlowDocument, Metadata, PageImage, PagedSource, RenderHint};
use crate::progress::CancelToken;

/// Variável de ambiente com a pasta (ou o arquivo) da biblioteca PDFium.
pub const PDFIUM_ENV: &str = "PDFIUM_DYNAMIC_LIB_PATH";

static PDFIUM: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();
static LIBRARY_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Pasta alternativa onde procurar o PDFium (por exemplo, os recursos do aplicativo instalado).
/// Tem efeito apenas se chamada antes do primeiro uso; a variável de ambiente tem prioridade.
pub fn set_library_dir(dir: PathBuf) {
    let _ = LIBRARY_DIR.set(dir);
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let env = std::env::var_os(PDFIUM_ENV).filter(|p| !p.is_empty());
    let configured = LIBRARY_DIR
        .get()
        .map(Pdfium::pdfium_platform_library_name_at_path);
    if let Some(p) = env {
        let p = PathBuf::from(p);
        if p.is_file() {
            out.push(p);
        } else {
            out.push(Pdfium::pdfium_platform_library_name_at_path(&p));
        }
    }
    out.extend(configured);
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        for sub in ["", "pdfium", "resources/pdfium", "lib"] {
            out.push(Pdfium::pdfium_platform_library_name_at_path(&dir.join(sub)));
        }
    }
    out
}

fn bind() -> std::result::Result<Pdfium, String> {
    let mut errors = Vec::new();
    for path in candidate_paths() {
        if !path.is_file() {
            continue;
        }
        match Pdfium::bind_to_library(&path) {
            Ok(b) => {
                tracing::info!(path = %path.display(), "PDFium carregado");
                return Ok(Pdfium::new(b));
            }
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    match Pdfium::bind_to_system_library() {
        Ok(b) => Ok(Pdfium::new(b)),
        Err(e) => {
            errors.push(format!("biblioteca do sistema: {e}"));
            Err(format!(
                "defina {PDFIUM_ENV}. Tentativas: {}",
                errors.join("; ")
            ))
        }
    }
}

/// Instância global do PDFium, carregada na primeira chamada.
pub fn pdfium() -> Result<&'static Pdfium> {
    PDFIUM
        .get_or_init(bind)
        .as_ref()
        .map_err(|e| CoreError::PdfiumUnavailable(e.clone()))
}

/// Verifica se o PDFium pode ser carregado.
pub fn is_available() -> bool {
    pdfium().is_ok()
}

fn map_load_error(e: PdfiumError, had_password: bool) -> CoreError {
    match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            if had_password {
                CoreError::WrongPassword
            } else {
                CoreError::PasswordRequired
            }
        }
        PdfiumError::PdfiumLibraryInternalError(
            PdfiumInternalError::FormatError | PdfiumInternalError::FileError,
        ) => CoreError::corrupt("PDF inválido ou danificado"),
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::SecurityError) => {
            CoreError::Drm
        }
        PdfiumError::IoError(io) => CoreError::Io(io),
        other => CoreError::Pdf(other.to_string()),
    }
}

/// PDF aberto para leitura página a página.
pub struct PdfSource {
    doc: PdfDocument<'static>,
    page_count: usize,
    limits: Limits,
}

impl PdfSource {
    /// Abre o PDF. A senha é usada apenas em memória e nunca armazenada.
    pub fn open(path: &Path, password: Option<&str>, limits: &Limits) -> Result<Self> {
        let pdfium = pdfium()?;
        let password = password.filter(|p| !p.is_empty());
        let doc = pdfium
            .load_pdf_from_file(path, password)
            .map_err(|e| map_load_error(e, password.is_some()))?;
        let page_count = usize::try_from(doc.pages().len()).unwrap_or(0);
        if page_count == 0 {
            return Err(CoreError::corrupt("PDF sem páginas"));
        }
        limits.check_pages(page_count)?;
        Ok(Self {
            doc,
            page_count,
            limits: *limits,
        })
    }

    fn page(&self, index: usize) -> Result<PdfPage<'_>> {
        let i = PdfPageIndex::try_from(index)
            .map_err(|_| CoreError::corrupt("índice de página inválido"))?;
        self.doc
            .pages()
            .get(i)
            .map_err(|e| CoreError::Pdf(e.to_string()))
    }
}

fn clean(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('\0').trim();
    (!s.is_empty()).then(|| s.to_string())
}

impl PagedSource for PdfSource {
    fn page_count(&self) -> usize {
        self.page_count
    }

    fn metadata(&self) -> Metadata {
        let m = self.doc.metadata();
        let get = |t| m.get(t).and_then(|tag| clean(tag.value()));
        Metadata {
            title: get(PdfDocumentMetadataTagType::Title),
            authors: get(PdfDocumentMetadataTagType::Author)
                .into_iter()
                .collect(),
            language: None,
            publisher: None,
            description: get(PdfDocumentMetadataTagType::Subject),
        }
    }

    fn chapters(&self) -> Vec<Chapter> {
        let mut out: Vec<Chapter> = self
            .doc
            .bookmarks()
            .iter()
            .take(2_000)
            .filter_map(|b| {
                let title = clean(&b.title()?)?;
                let page = b.destination()?.page_index().ok()?;
                let start_page = usize::try_from(page).ok()?;
                (start_page < self.page_count).then_some(Chapter { title, start_page })
            })
            .collect();
        out.sort_by_key(|c| c.start_page);
        out
    }

    fn page_size(&mut self, index: usize) -> Result<(f32, f32)> {
        let i = PdfPageIndex::try_from(index)
            .map_err(|_| CoreError::corrupt("índice de página inválido"))?;
        let size = self
            .doc
            .pages()
            .page_size(i)
            .map_err(|e| CoreError::Pdf(e.to_string()))?;
        Ok((size.width().value, size.height().value))
    }

    fn is_scalable(&self) -> bool {
        true
    }

    fn render_page(&mut self, index: usize, hint: RenderHint) -> Result<PageImage> {
        let page = self.page(index)?;
        let (wp, hp) = (page.width().value.max(1.0), page.height().value.max(1.0));
        let scale = f32::min(hint.max_width as f32 / wp, hint.max_height as f32 / hp);
        let w = ((wp * scale).round() as u32).max(1);
        let h = ((hp * scale).round() as u32).max(1);
        self.limits.check_dimensions(w, h)?;
        let config = PdfRenderConfig::new()
            .set_target_size(w as Pixels, h as Pixels)
            .render_form_data(true);
        let bitmap = page
            .render_with_config(&config)
            .map_err(|e| CoreError::Pdf(e.to_string()))?;
        let img = bitmap
            .as_image()
            .map_err(|e| CoreError::Pdf(e.to_string()))?;
        // Renderizado em cores; a luminância é calculada aqui (RGBA → 8 bits).
        Ok(img.to_luma8())
    }

    fn page_text(&mut self, index: usize) -> Result<Option<String>> {
        let page = self.page(index)?;
        let text = page
            .text()
            .map_err(|e| CoreError::Pdf(e.to_string()))?
            .all();
        let text = text.replace('\r', "\n");
        Ok((!text.trim().is_empty()).then_some(text))
    }

    fn may_have_text(&self) -> bool {
        true
    }

    fn reflow(&mut self, cancel: &CancelToken) -> Result<Option<FlowDocument>> {
        let chapters = self.chapters();
        super::flow::extract(&self.doc, self.metadata(), &chapters, cancel)
    }
}

#[cfg(test)]
#[path = "reader_test.rs"]
mod tests;
