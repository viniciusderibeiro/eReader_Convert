//! Núcleo de conversão do eReader Convert.
//!
//! Crate independente do Tauri. Cada formato tem um leitor e um escritor que passam pelo modelo
//! intermediário de [`model`]; o [`pipeline`] faz a ponte entre conteúdo paginado e refluível.

#![forbid(unsafe_code)]

pub mod bmp;
pub mod epub;
pub mod error;
pub mod format;
pub mod hash;
pub mod imaging;
pub mod layout;
pub mod limits;
pub mod model;
pub mod ocr;
pub mod options;
pub mod output;
pub mod pdf;
pub mod pipeline;
pub mod profile;
pub mod progress;
pub mod temp;
pub mod txt;
pub mod xtc;

pub use error::{CoreError, Result};
pub use format::Format;
pub use limits::Limits;
pub use options::ConvertOptions;
pub use pipeline::{ConvertReport, ConvertRequest, convert, inspect};
