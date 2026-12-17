//! Formatos Xteink: páginas XTG/XTH e contêineres XTC/XTCH.

pub mod container;
pub mod page;

pub use container::{ContainerKind, XtcInfo, XtcReader, XtcWriter};
pub use page::PageKind;
