//! PDF: leitura/renderização com PDFium e escrita própria em streaming.

pub mod reader;
pub mod writer;

pub use reader::{PDFIUM_ENV, PdfSource, is_available, pdfium};
pub use writer::PdfPageWriter;
