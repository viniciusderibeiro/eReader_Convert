//! PDF: leitura/renderização com PDFium e escrita própria em streaming.

mod chapters;
mod flow;
pub mod reader;
mod scan;
pub mod writer;

pub use reader::{PDFIUM_ENV, PdfSource, is_available, pdfium};
pub use writer::PdfPageWriter;
