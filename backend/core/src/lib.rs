//! Núcleo de conversão do eReader Convert.
//!
//! Crate independente do servidor HTTP. Cada formato tem um leitor e um escritor que passam pelo modelo
//! intermediário de [`model`]; o [`pipeline`] faz a ponte entre conteúdo paginado e refluível.

#![forbid(unsafe_code)]

pub mod conversion;
pub mod formats;
pub mod processing;
pub mod support;

// Caminhos curtos (`ereader_core::pdf`, `ereader_core::pipeline`…) usados pelo servidor e pelos testes.
pub use conversion::{model, options, pipeline, profile, progress};
pub use formats::{bmp, epub, format, pdf, txt, xtc};
pub use processing::{imaging, layout, ocr};
pub use support::{error, hash, limits, output, temp};

pub use error::{CoreError, Result};
pub use format::Format;
pub use limits::Limits;
pub use options::ConvertOptions;
pub use pipeline::{ConvertReport, ConvertRequest, convert, inspect};
