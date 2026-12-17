//! Erros do núcleo de conversão.
//!
//! Cada variante tem um código estável (`CoreError::code`) que a interface usa para traduzir a
//! mensagem. O texto de `Display` é um detalhe técnico em pt-BR, usado como complemento.

use std::path::PathBuf;

/// Resultado padrão do núcleo.
pub type Result<T, E = CoreError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("arquivo não encontrado: {0}")]
    NotFound(PathBuf),

    #[error("erro de leitura ou gravação: {0}")]
    Io(#[from] std::io::Error),

    #[error("formato não reconhecido ou não suportado")]
    UnsupportedFormat,

    #[error("a extensão .{extension} não corresponde ao conteúdo ({detected})")]
    ExtensionMismatch { extension: String, detected: String },

    #[error("arquivo corrompido: {0}")]
    Corrupt(String),

    #[error("limite excedido: {0}")]
    LimitExceeded(String),

    #[error("o PDF é protegido por senha")]
    PasswordRequired,

    #[error("senha incorreta")]
    WrongPassword,

    #[error("o arquivo é protegido por DRM")]
    Drm,

    #[error("codificação de texto inválida: {0}")]
    InvalidEncoding(String),

    #[error("conversão cancelada")]
    Cancelled,

    #[error("tempo de processamento excedido")]
    Timeout,

    #[error("conversão não suportada: {0}")]
    UnsupportedConversion(String),

    #[error("o formato {format} não é aceito pelo perfil {profile}")]
    FormatNotAllowed { format: String, profile: String },

    #[error("biblioteca PDFium indisponível: {0}")]
    PdfiumUnavailable(String),

    #[error("OCR indisponível: {0}")]
    OcrUnavailable(String),

    #[error("falha no OCR: {0}")]
    Ocr(String),

    #[error("falha na diagramação do texto: {0}")]
    Layout(String),

    #[error("falha ao processar PDF: {0}")]
    Pdf(String),

    #[error("falha ao processar imagem: {0}")]
    Image(String),

    #[error("configuração inválida: {0}")]
    InvalidConfig(String),

    #[error("o destino já existe: {0}")]
    OutputExists(PathBuf),
}

impl CoreError {
    /// Código estável, independente de idioma, enviado à interface.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::Io(_) => "io",
            Self::UnsupportedFormat => "unsupported_format",
            Self::ExtensionMismatch { .. } => "extension_mismatch",
            Self::Corrupt(_) => "corrupt",
            Self::LimitExceeded(_) => "limit_exceeded",
            Self::PasswordRequired => "password_required",
            Self::WrongPassword => "wrong_password",
            Self::Drm => "drm",
            Self::InvalidEncoding(_) => "invalid_encoding",
            Self::Cancelled => "cancelled",
            Self::Timeout => "timeout",
            Self::UnsupportedConversion(_) => "unsupported_conversion",
            Self::FormatNotAllowed { .. } => "format_not_allowed",
            Self::PdfiumUnavailable(_) => "pdfium_unavailable",
            Self::OcrUnavailable(_) => "ocr_unavailable",
            Self::Ocr(_) => "ocr_failed",
            Self::Layout(_) => "layout_failed",
            Self::Pdf(_) => "pdf_failed",
            Self::Image(_) => "image_failed",
            Self::InvalidConfig(_) => "invalid_config",
            Self::OutputExists(_) => "output_exists",
        }
    }

    pub fn corrupt(msg: impl Into<String>) -> Self {
        Self::Corrupt(msg.into())
    }

    pub fn limit(msg: impl Into<String>) -> Self {
        Self::LimitExceeded(msg.into())
    }
}

impl From<image::ImageError> for CoreError {
    fn from(e: image::ImageError) -> Self {
        match e {
            image::ImageError::IoError(io) => Self::Io(io),
            image::ImageError::Limits(l) => Self::LimitExceeded(l.to_string()),
            image::ImageError::Decoding(d) => Self::Corrupt(d.to_string()),
            other => Self::Image(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable_snake_case() {
        let samples = [
            CoreError::UnsupportedFormat,
            CoreError::corrupt("x"),
            CoreError::Cancelled,
            CoreError::PasswordRequired,
        ];
        for e in samples {
            let code = e.code();
            assert!(
                code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{code}"
            );
        }
    }
}
