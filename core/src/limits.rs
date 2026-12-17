//! Limites configuráveis de segurança.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Limits {
    /// Tamanho máximo de cada arquivo de entrada, em bytes (padrão 500 MB).
    pub max_file_bytes: u64,
    /// Número máximo de páginas (padrão 5.000).
    pub max_pages: u32,
    /// Maior dimensão (largura ou altura) de renderização, em pixels.
    pub max_render_dimension: u32,
    /// Maior área de imagem decodificada, em pixels.
    pub max_image_pixels: u64,
    /// Tempo máximo de processamento por arquivo, em segundos (0 = sem limite).
    pub max_seconds: u64,
    /// Tamanho máximo descompactado de um EPUB, em bytes.
    pub max_unpacked_bytes: u64,
    /// Número máximo de entradas em um EPUB.
    pub max_archive_entries: u32,
    /// Razão máxima de compressão de uma entrada de EPUB (proteção contra zip bomb).
    pub max_compression_ratio: u32,
}

pub const MB: u64 = 1024 * 1024;

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: 500 * MB,
            max_pages: 5_000,
            max_render_dimension: 8_000,
            max_image_pixels: 64_000_000,
            max_seconds: 3_600,
            max_unpacked_bytes: 1_024 * MB,
            max_archive_entries: 20_000,
            max_compression_ratio: 200,
        }
    }
}

impl Limits {
    pub fn timeout(&self) -> Option<Duration> {
        (self.max_seconds > 0).then(|| Duration::from_secs(self.max_seconds))
    }

    pub fn check_file_size(&self, size: u64) -> Result<()> {
        if size > self.max_file_bytes {
            return Err(CoreError::limit(format!(
                "o arquivo tem {} MB; o máximo é {} MB",
                size.div_ceil(MB),
                self.max_file_bytes / MB
            )));
        }
        Ok(())
    }

    pub fn check_pages(&self, pages: usize) -> Result<()> {
        if pages as u64 > u64::from(self.max_pages) {
            return Err(CoreError::limit(format!(
                "o documento tem {pages} páginas; o máximo é {}",
                self.max_pages
            )));
        }
        Ok(())
    }

    pub fn check_dimensions(&self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 {
            return Err(CoreError::corrupt("imagem com dimensão zero"));
        }
        if width > self.max_render_dimension || height > self.max_render_dimension {
            return Err(CoreError::limit(format!(
                "imagem de {width}×{height} px; a maior dimensão permitida é {}",
                self.max_render_dimension
            )));
        }
        if u64::from(width) * u64::from(height) > self.max_image_pixels {
            return Err(CoreError::limit(format!(
                "imagem de {width}×{height} px é grande demais"
            )));
        }
        Ok(())
    }

    /// Garante valores mínimos razoáveis vindos de configuração do usuário.
    pub fn validate(&self) -> Result<()> {
        if self.max_file_bytes == 0 || self.max_pages == 0 || self.max_render_dimension < 100 {
            return Err(CoreError::InvalidConfig(
                "limites zerados ou pequenos demais".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_requirements() {
        let l = Limits::default();
        assert_eq!(l.max_file_bytes, 500 * MB);
        assert_eq!(l.max_pages, 5_000);
        assert!(l.validate().is_ok());
    }

    #[test]
    fn rejects_over_limits() {
        let l = Limits::default();
        assert!(l.check_file_size(501 * MB).is_err());
        assert!(l.check_file_size(500 * MB).is_ok());
        assert!(l.check_pages(5_001).is_err());
        assert!(l.check_dimensions(0, 10).is_err());
        assert!(l.check_dimensions(9_000, 10).is_err());
        assert!(l.check_dimensions(480, 800).is_ok());
    }

    #[test]
    fn partial_json_uses_defaults() {
        let l: Limits = serde_json::from_str(r#"{"maxPages": 10}"#).unwrap_or_default();
        assert_eq!(l.max_pages, 10);
        assert_eq!(l.max_file_bytes, 500 * MB);
    }
}
