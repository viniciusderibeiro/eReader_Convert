//! Modelo intermediário comum a todos os formatos.
//!
//! Todo leitor produz um [`Document`] e todo escritor consome um. Há duas formas de conteúdo:
//!
//! - [`Content::Paged`]: páginas renderizadas sob demanda (PDF, XTC, XTCH, BMP). Nada é carregado
//!   em memória além da página pedida.
//! - [`Content::Flow`]: texto refluível com títulos, parágrafos e imagens (EPUB, TXT).
//!
//! O pipeline converte uma forma na outra quando necessário (paginação ou extração/OCR), de modo
//! que não existe um conversor por par de formatos.

use image::GrayImage;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Metadados do documento.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
}

impl Metadata {
    pub fn author_line(&self) -> Option<String> {
        (!self.authors.is_empty()).then(|| self.authors.join(", "))
    }
}

/// Imagem codificada (PNG, JPEG, GIF, WebP, BMP), mantida como bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct EncodedImage {
    pub bytes: Vec<u8>,
    pub mime: String,
}

impl std::fmt::Debug for EncodedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncodedImage")
            .field("mime", &self.mime)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

impl EncodedImage {
    /// Extensão de arquivo associada ao tipo MIME.
    pub fn extension(&self) -> &'static str {
        match self.mime.as_str() {
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/bmp" => "bmp",
            _ => "png",
        }
    }
}

/// Bloco de texto refluível.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Título de seção; nível 1 é o mais alto.
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    Image {
        image: EncodedImage,
        alt: String,
    },
    /// Quebra de página explícita (início de capítulo ou de página de origem).
    PageBreak,
}

/// Documento refluível.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowDocument {
    pub metadata: Metadata,
    pub cover: Option<EncodedImage>,
    pub blocks: Vec<Block>,
}

impl FlowDocument {
    /// Texto puro, na ordem de leitura.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            match block {
                Block::Heading { text, .. } | Block::Paragraph(text) => {
                    if !out.is_empty() {
                        out.push_str("\n\n");
                    }
                    out.push_str(text);
                }
                Block::Image { .. } | Block::PageBreak => {}
            }
        }
        out
    }

    pub fn has_text(&self) -> bool {
        self.blocks.iter().any(|b| match b {
            Block::Heading { text, .. } | Block::Paragraph(text) => !text.trim().is_empty(),
            _ => false,
        })
    }

    pub fn image_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|b| matches!(b, Block::Image { .. }))
            .count()
    }
}

/// Entrada de sumário para documentos paginados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub title: String,
    /// Primeira página do capítulo, base 0.
    pub start_page: usize,
}

/// Página renderizada em tons de cinza (8 bits), antes do processamento para o aparelho.
pub type PageImage = GrayImage;

/// Tamanho máximo em que uma página deve ser renderizada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderHint {
    pub max_width: u32,
    pub max_height: u32,
}

/// Fonte paginada com acesso a uma página por vez.
pub trait PagedSource: Send {
    fn page_count(&self) -> usize;

    fn metadata(&self) -> Metadata {
        Metadata::default()
    }

    fn chapters(&self) -> Vec<Chapter> {
        Vec::new()
    }

    /// Renderiza a página `index` (base 0) em tons de cinza, cabendo em `hint` quando a origem
    /// for vetorial. Fontes rasterizadas podem devolver o tamanho nativo.
    fn render_page(&mut self, index: usize, hint: RenderHint) -> Result<PageImage>;

    /// Texto embutido na página, quando existir (PDF com texto).
    fn page_text(&mut self, _index: usize) -> Result<Option<String>> {
        Ok(None)
    }

    /// Indica se a origem pode ter texto embutido em alguma página.
    fn may_have_text(&self) -> bool {
        false
    }

    /// Verdadeiro se as páginas já são 1 bit ou 4 tons (XTC/XTCH): os tons perdidos não voltam.
    fn is_reduced_palette(&self) -> Option<u8> {
        None
    }
}

/// Conteúdo de um documento.
pub enum Content {
    Paged(Box<dyn PagedSource>),
    Flow(FlowDocument),
}

impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Paged(p) => write!(f, "Paged({} páginas)", p.page_count()),
            Self::Flow(d) => write!(f, "Flow({} blocos)", d.blocks.len()),
        }
    }
}

/// Fonte paginada em memória; útil para testes e para imagens já carregadas.
pub struct MemoryPages {
    pub pages: Vec<PageImage>,
    pub metadata: Metadata,
}

impl PagedSource for MemoryPages {
    fn page_count(&self) -> usize {
        self.pages.len()
    }

    fn metadata(&self) -> Metadata {
        self.metadata.clone()
    }

    fn render_page(&mut self, index: usize, _hint: RenderHint) -> Result<PageImage> {
        self.pages
            .get(index)
            .cloned()
            .ok_or_else(|| crate::error::CoreError::corrupt(format!("página {index} inexistente")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_joins_blocks_in_order() {
        let doc = FlowDocument {
            blocks: vec![
                Block::Heading {
                    level: 1,
                    text: "Título".into(),
                },
                Block::PageBreak,
                Block::Paragraph("Um.".into()),
                Block::Paragraph("Dois.".into()),
            ],
            ..Default::default()
        };
        assert_eq!(doc.plain_text(), "Título\n\nUm.\n\nDois.");
        assert!(doc.has_text());
    }

    #[test]
    fn memory_pages_out_of_range_is_error() {
        let mut m = MemoryPages {
            pages: vec![GrayImage::new(2, 2)],
            metadata: Metadata::default(),
        };
        let hint = RenderHint {
            max_width: 10,
            max_height: 10,
        };
        assert!(m.render_page(0, hint).is_ok());
        assert!(m.render_page(1, hint).is_err());
    }
}
