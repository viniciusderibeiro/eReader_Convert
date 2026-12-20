//! EPUB: leitura segura e escrita EPUB 3.

pub mod html;
pub mod reader;
pub mod writer;

pub use reader::{read, read_from, resolve_href};
pub use writer::{escape, write};
