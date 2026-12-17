//! Opções de conversão escolhidas pelo usuário (serializáveis para presets).

use serde::{Deserialize, Serialize};

use crate::format::Format;
use crate::imaging::{Depth, ImageOptions};

/// Família tipográfica para paginação de texto (fontes embutidas, ver D-A2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FontFamily {
    #[default]
    Serif,
    SansSerif,
    Monospace,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextOptions {
    pub font: FontFamily,
    /// Tamanho da fonte em pontos tipográficos.
    pub font_size: f32,
    /// Margens em milímetros.
    pub margin_mm: f32,
    /// Espaçamento entre linhas (multiplicador).
    pub line_height: f32,
    pub justify: bool,
    pub hyphenate: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            font: FontFamily::Serif,
            font_size: 9.0,
            margin_mm: 3.0,
            line_height: 1.3,
            justify: true,
            hyphenate: true,
        }
    }
}

impl TextOptions {
    pub fn sanitized(mut self) -> Self {
        let fix = |v: f32, lo: f32, hi: f32, def: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { def }
        };
        let d = Self::default();
        self.font_size = fix(self.font_size, 4.0, 40.0, d.font_size);
        self.margin_mm = fix(self.margin_mm, 0.0, 30.0, d.margin_mm);
        self.line_height = fix(self.line_height, 0.8, 3.0, d.line_height);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OcrOptions {
    /// Permite usar OCR quando a origem não tem texto.
    pub enabled: bool,
    /// Idiomas do Tesseract, separados por "+".
    pub languages: String,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            languages: "por+eng".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConvertOptions {
    pub target: Format,
    pub image: ImageOptions,
    /// Profundidade de cor para PDF e BMP (XTC é sempre 1 bit e XTCH, 4 tons).
    pub depth: Depth,
    pub text: TextOptions,
    pub ocr: OcrOptions,
    /// Grava o sumário (capítulos) quando a origem tiver.
    pub include_chapters: bool,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            target: Format::Xtch,
            image: ImageOptions::default(),
            depth: Depth::Gray4,
            text: TextOptions::default(),
            ocr: OcrOptions::default(),
            include_chapters: true,
        }
    }
}

impl ConvertOptions {
    /// Profundidade efetiva para o formato de destino.
    pub fn effective_depth(&self) -> Depth {
        match self.target {
            Format::Xtc => Depth::Mono,
            Format::Xtch => Depth::Gray4,
            _ => self.depth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_follows_target() {
        let mut o = ConvertOptions {
            depth: Depth::Gray8,
            ..Default::default()
        };
        o.target = Format::Xtc;
        assert_eq!(o.effective_depth(), Depth::Mono);
        o.target = Format::Xtch;
        assert_eq!(o.effective_depth(), Depth::Gray4);
        o.target = Format::Pdf;
        assert_eq!(o.effective_depth(), Depth::Gray8);
    }

    #[test]
    fn json_round_trip_with_partial_input() {
        let o: ConvertOptions =
            serde_json::from_str(r#"{"target":"pdf","image":{"contrast":20}}"#).unwrap();
        assert_eq!(o.target, Format::Pdf);
        assert_eq!(o.image.contrast, 20);
        assert!(o.image.dither);
        let back: ConvertOptions =
            serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
        assert_eq!(back, o);
    }

    #[test]
    fn text_options_are_clamped() {
        let t = TextOptions {
            font_size: f32::NAN,
            margin_mm: -5.0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(t.font_size, TextOptions::default().font_size);
        assert_eq!(t.margin_mm, 0.0);
    }
}
