//! Modelo intermediário comum a todos os formatos.
//!
//! Todo leitor produz um [`Document`] e todo escritor consome um. Há duas formas de conteúdo:
//!
//! - [`Content::Paged`]: páginas renderizadas sob demanda (PDF, XTC, XTCH, BMP). Nada é carregado
//!   em memória além da página pedida.
//! - [`Content::Flow`]: texto refluível com títulos, parágrafos e imagens (EPUB, TXT, e PDF com
//!   texto quando refluído).
//!
//! O pipeline converte uma forma na outra quando necessário (paginação ou extração/OCR), de modo
//! que não existe um conversor por par de formatos.

use image::GrayImage;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::progress::CancelToken;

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
    /// Parágrafo ou título com estilo vindo da origem (fonte, negrito, itálico, alinhamento).
    Text(TextBlock),
    /// Linhas recortadas da foto da página (código-fonte de livro digitalizado).
    Facsimile(Facsimile),
    /// Quebra de página explícita (início de capítulo ou de página de origem).
    PageBreak,
}

impl Block {
    /// Texto puro de um bloco textual.
    pub fn text(&self) -> Option<String> {
        match self {
            Block::Heading { text, .. } | Block::Paragraph(text) => Some(text.clone()),
            Block::Text(t) => Some(t.plain()),
            Block::Facsimile(f) => Some(f.text.clone()),
            Block::Image { .. } | Block::PageBreak => None,
        }
    }

    /// Nível do título, se o bloco for um.
    pub fn heading_level(&self) -> Option<u8> {
        match self {
            Block::Heading { level, .. } => Some(*level),
            Block::Text(t) => t.heading,
            _ => None,
        }
    }
}

/// Alinhamento de um bloco na origem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

/// Trecho de texto com o mesmo estilo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// Largura fixa na origem (código-fonte).
    pub mono: bool,
}

/// Bloco de texto com estilo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextBlock {
    /// Nível de título (1 é o mais alto); `None` em parágrafos.
    pub heading: Option<u8>,
    /// O título abre um capítulo (quebra de página e entrada no sumário do aparelho).
    pub chapter: bool,
    /// Código-fonte: cada linha é mantida, com o recuo em espaços.
    pub code: bool,
    /// `None`: segue a opção do usuário.
    pub align: Option<Align>,
    pub spans: Vec<Span>,
}

impl TextBlock {
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    /// Texto numa linha só, para o sumário: "Capítulo 1" / "O sino" → "Capítulo 1 — O sino".
    pub fn title(&self) -> String {
        let mut out = String::new();
        for line in self.plain().split('\n').map(str::trim) {
            if !out.is_empty() && !line.is_empty() {
                let punctuated = out.ends_with(|c: char| c.is_ascii_punctuation() || c == '—');
                out.push_str(if punctuated { " " } else { " — " });
            }
            out.push_str(line);
        }
        out
    }
}

/// Bloco recortado da foto da página, linha a linha.
#[derive(Debug, Clone, PartialEq)]
pub struct Facsimile {
    pub rows: Vec<FacsimileRow>,
    /// Pixels por caractere nas imagens.
    pub pitch: f32,
    /// Texto do OCR, para destinos sem imagem.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FacsimileRow {
    pub image: EncodedImage,
    /// Recuo em pixels, a partir da linha mais à esquerda do bloco.
    pub indent: u32,
    /// Início e fim de cada palavra na imagem: onde a linha pode ser quebrada.
    pub words: Vec<(u32, u32)>,
    /// Havia uma linha em branco antes.
    pub gap: bool,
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
        for text in self.blocks.iter().filter_map(Block::text) {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(&text);
        }
        out
    }

    pub fn has_text(&self) -> bool {
        self.blocks
            .iter()
            .filter_map(Block::text)
            .any(|t| !t.trim().is_empty())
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

    /// Largura e altura da página, em qualquer unidade: só a proporção importa.
    fn page_size(&mut self, index: usize) -> Result<(f32, f32)> {
        let img = self.render_page(
            index,
            RenderHint {
                max_width: 256,
                max_height: 256,
            },
        )?;
        Ok((img.width() as f32, img.height() as f32))
    }

    /// Verdadeiro se a página pode ser renderizada em qualquer tamanho sem perder definição.
    fn is_scalable(&self) -> bool {
        false
    }

    /// Verdadeiro se as páginas já foram diagramadas para a tela do aparelho (EPUB e TXT).
    fn is_laid_out(&self) -> bool {
        false
    }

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

    /// Texto refluível com títulos, estilos, imagens e fontes, quando a origem permitir extrair
    /// (PDF com texto). `None`: a origem deve continuar paginada.
    fn reflow(&mut self, _cancel: &CancelToken) -> Result<Option<FlowDocument>> {
        Ok(None)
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
#[path = "model_test.rs"]
mod tests;
