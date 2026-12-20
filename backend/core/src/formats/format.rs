//! Formatos suportados e detecção pelo conteúdo (assinatura), não pela extensão.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::{CoreError, Result};
use crate::limits::Limits;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Pdf,
    Xtc,
    Xtch,
    Epub,
    Txt,
    Bmp,
}

impl Format {
    pub const ALL: [Format; 6] = [
        Format::Pdf,
        Format::Xtc,
        Format::Xtch,
        Format::Epub,
        Format::Txt,
        Format::Bmp,
    ];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Xtc => "xtc",
            Self::Xtch => "xtch",
            Self::Epub => "epub",
            Self::Txt => "txt",
            Self::Bmp => "bmp",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.extension().eq_ignore_ascii_case(ext))
    }

    /// Formatos cuja saída é paginada (diagramação fixa).
    pub fn is_paged(self) -> bool {
        matches!(self, Self::Pdf | Self::Xtc | Self::Xtch | Self::Bmp)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Xtc => "XTC",
            Self::Xtch => "XTCH",
            Self::Epub => "EPUB",
            Self::Txt => "TXT",
            Self::Bmp => "BMP",
        }
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Assinaturas mágicas.
pub const XTC_MAGIC: [u8; 4] = *b"XTC\0";
pub const XTCH_MAGIC: [u8; 4] = *b"XTCH";

const SNIFF_LEN: usize = 4096;

/// Identifica o formato a partir dos primeiros bytes.
pub fn sniff(head: &[u8]) -> Option<Format> {
    if head.len() >= 4 {
        if head[..4] == XTC_MAGIC {
            return Some(Format::Xtc);
        }
        if head[..4] == XTCH_MAGIC {
            return Some(Format::Xtch);
        }
    }
    // PDF: "%PDF-" deve aparecer no primeiro 1 KB (tolerância da especificação).
    let pdf_window = &head[..head.len().min(1024)];
    if pdf_window.windows(5).any(|w| w == b"%PDF-") {
        return Some(Format::Pdf);
    }
    if head.starts_with(b"BM") && head.len() >= 26 {
        return Some(Format::Bmp);
    }
    // EPUB: ZIP cuja primeira entrada é "mimetype" com "application/epub+zip".
    if head.starts_with(b"PK\x03\x04") {
        if head.len() >= 30 {
            let name_len = u16::from_le_bytes([head[26], head[27]]) as usize;
            let extra_len = u16::from_le_bytes([head[28], head[29]]) as usize;
            let name = head.get(30..30 + name_len);
            let data_start = 30 + name_len + extra_len;
            if name == Some(b"mimetype".as_slice())
                && head
                    .get(data_start..)
                    .is_some_and(|d| d.starts_with(b"application/epub+zip"))
            {
                return Some(Format::Epub);
            }
        }
        // ZIP sem "mimetype" na frente: a validação completa do EPUB decide depois.
        return Some(Format::Epub);
    }
    if looks_like_text(head) {
        return Some(Format::Txt);
    }
    None
}

/// Heurística para texto: sem bytes nulos (exceto UTF-16 com BOM) e com poucos caracteres de
/// controle.
pub fn looks_like_text(head: &[u8]) -> bool {
    if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) {
        return true;
    }
    if head.is_empty() {
        return true;
    }
    if head.contains(&0) {
        return false;
    }
    let control = head
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\n' | b'\r' | b'\t' | 0x0C | 0x1B))
        .count();
    control * 100 <= head.len()
}

/// Resultado da inspeção de um arquivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detected {
    pub format: Format,
    pub size: u64,
}

/// Abre o arquivo, confere tamanho e assinatura e verifica se a extensão bate com o conteúdo.
pub fn detect_file(path: &Path, limits: &Limits) -> Result<Detected> {
    let meta = std::fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => CoreError::NotFound(path.to_path_buf()),
        _ => CoreError::Io(e),
    })?;
    if !meta.is_file() {
        return Err(CoreError::UnsupportedFormat);
    }
    limits.check_file_size(meta.len())?;

    let mut head = Vec::with_capacity(SNIFF_LEN);
    File::open(path)?
        .take(SNIFF_LEN as u64)
        .read_to_end(&mut head)?;
    let detected = sniff(&head).ok_or(CoreError::UnsupportedFormat)?;

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    match Format::from_extension(ext) {
        Some(by_ext) if by_ext == detected => {}
        // Arquivos de texto podem ter qualquer extensão textual; só aceitamos .txt.
        Some(by_ext) => {
            return Err(CoreError::ExtensionMismatch {
                extension: by_ext.extension().into(),
                detected: detected.label().into(),
            });
        }
        None => return Err(CoreError::UnsupportedFormat),
    }
    Ok(Detected {
        format: detected,
        size: meta.len(),
    })
}

#[cfg(test)]
#[path = "format_test.rs"]
mod tests;
