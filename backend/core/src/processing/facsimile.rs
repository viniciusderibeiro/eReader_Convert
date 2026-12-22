//! Diagrama linhas recortadas da foto da página (código-fonte de livro digitalizado) na largura da
//! tela, quebrando entre palavras e mantendo o recuo.

use image::imageops::{self, FilterType};
use image::{GrayImage, Luma};

use crate::model::Facsimile;

/// Uma faixa da largura pedida. `gap`: havia uma linha em branco antes.
pub struct Strip {
    pub image: GrayImage,
    pub gap: bool,
}

/// Compõe as linhas para `width` pixels, com `pitch` pixels por caractere.
pub fn compose(block: &Facsimile, width: u32, pitch: f32) -> Vec<Strip> {
    let scale = pitch / block.pitch.max(1.0);
    let mut out = Vec::new();
    for row in &block.rows {
        let Ok(img) = image::load_from_memory(&row.image.bytes) else {
            continue;
        };
        let img = img.to_luma8();
        // O recuo encolhe um pouco: sobra espaço para o código.
        let indent = (row.indent as f32 * scale * 0.7).min(width as f32 * 0.5);
        let hanging = (indent + pitch * 2.0).min(width as f32 * 0.55);
        let mut gap = row.gap;
        let mut start = 0;
        while start < row.words.len() {
            let x = if start == 0 { indent } else { hanging } as u32;
            let room = (width - x) as f32 / scale;
            let from = row.words[start].0;
            // Ao menos uma palavra; as demais enquanto couberem.
            let end = (start + 1..row.words.len())
                .find(|&i| (row.words[i].1 - from) as f32 > room)
                .unwrap_or(row.words.len());
            let (l, r) = (
                from.saturating_sub(2),
                (row.words[end - 1].1 + 3).min(img.width()),
            );
            start = end;
            if r <= l {
                continue;
            }
            // Palavra sozinha maior que a tela: reduz só ela.
            let w = ((r - l) as f32 * scale).min((width - x) as f32).max(1.0) as u32;
            let h = (img.height() as f32 * scale).max(1.0) as u32;
            let part = imageops::crop_imm(&img, l, 0, r - l, img.height()).to_image();
            let part = imageops::resize(&part, w, h, FilterType::CatmullRom);
            let mut strip = GrayImage::from_pixel(width, h + (pitch * 0.4) as u32, Luma([255]));
            imageops::replace(&mut strip, &part, i64::from(x), 0);
            out.push(Strip { image: strip, gap });
            gap = false;
        }
    }
    out
}

/// Todas as faixas numa imagem só (EPUB).
pub fn stack(strips: &[Strip]) -> Option<GrayImage> {
    let width = strips.first()?.image.width();
    let space = |s: &Strip| if s.gap { s.image.height() / 2 } else { 0 };
    let height = strips.iter().map(|s| s.image.height() + space(s)).sum();
    let mut out = GrayImage::from_pixel(width, height, Luma([255]));
    let mut y = 0;
    for s in strips {
        y += space(s);
        imageops::replace(&mut out, &s.image, 0, i64::from(y));
        y += s.image.height();
    }
    Some(out)
}

#[cfg(test)]
#[path = "facsimile_test.rs"]
mod tests;
