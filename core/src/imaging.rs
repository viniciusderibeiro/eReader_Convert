//! Processamento de páginas para telas e-ink: recorte de margens, rotação, encaixe na resolução do
//! aparelho, contraste e quantização (1 bit, 4 tons ou 8 bits) com Floyd-Steinberg ajustável.
//!
//! Implementação própria (não derivada do xtctool).

use image::imageops::{self, FilterType};
use image::{GrayImage, Luma};
use serde::{Deserialize, Serialize};

/// Orientação da página na tela.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    /// Mantém a página como está.
    #[default]
    Portrait,
    /// Gira 90° no sentido horário (leitura com o aparelho deitado).
    Landscape,
    /// Gira apenas páginas mais largas que altas.
    Auto,
}

/// Profundidade de cor de saída.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Depth {
    /// 1 bit: preto e branco.
    Mono,
    /// 2 bits: 4 tons de cinza.
    Gray4,
    /// 8 bits: 256 tons de cinza.
    Gray8,
}

impl Depth {
    /// Níveis de cinza permitidos (0 = preto, 255 = branco).
    pub fn levels(self) -> &'static [u8] {
        match self {
            Self::Mono => &[0, 255],
            Self::Gray4 => &[0, 85, 170, 255],
            Self::Gray8 => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ImageOptions {
    pub orientation: Orientation,
    /// Recorta margens brancas automaticamente.
    pub crop_margins: bool,
    /// Contraste de -100 a 100 (0 = sem alteração).
    pub contrast: i32,
    /// Ativa o dithering Floyd-Steinberg.
    pub dither: bool,
    /// Intensidade do dithering, de 0,0 a 1,0.
    pub dither_strength: f32,
    /// Limiar do preto e branco sem dithering (0–255).
    pub threshold: u8,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            orientation: Orientation::Portrait,
            crop_margins: false,
            contrast: 0,
            dither: true,
            dither_strength: 0.8,
            threshold: 128,
        }
    }
}

impl ImageOptions {
    pub fn sanitized(mut self) -> Self {
        self.contrast = self.contrast.clamp(-100, 100);
        self.dither_strength = if self.dither_strength.is_finite() {
            self.dither_strength.clamp(0.0, 1.0)
        } else {
            0.8
        };
        self
    }
}

/// Fator de supersampling usado ao renderizar origens vetoriais antes de reduzir para a tela.
pub const SUPERSAMPLE: u32 = 2;

/// Prepara uma página: recorte, rotação, encaixe em `width`×`height` (fundo branco) e contraste.
/// Não quantiza.
pub fn prepare(page: &GrayImage, width: u32, height: u32, opts: &ImageOptions) -> GrayImage {
    let opts = opts.sanitized();
    let mut img = if opts.crop_margins {
        crop_margins(page)
    } else {
        page.clone()
    };

    let rotate = match opts.orientation {
        Orientation::Portrait => false,
        Orientation::Landscape => true,
        Orientation::Auto => img.width() > img.height(),
    };
    if rotate {
        img = imageops::rotate90(&img);
    }

    let mut fitted = fit_contain(&img, width, height);
    if opts.contrast != 0 {
        apply_contrast(&mut fitted, opts.contrast);
    }
    fitted
}

/// Prepara e quantiza na profundidade pedida.
pub fn process(
    page: &GrayImage,
    width: u32,
    height: u32,
    depth: Depth,
    opts: &ImageOptions,
) -> GrayImage {
    let mut img = prepare(page, width, height, opts);
    quantize(&mut img, depth, opts);
    img
}

/// Redimensiona mantendo a proporção e centraliza em uma tela branca do tamanho exato.
pub fn fit_contain(img: &GrayImage, width: u32, height: u32) -> GrayImage {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let scale = f64::min(
        f64::from(width) / f64::from(w),
        f64::from(height) / f64::from(h),
    );
    let nw = ((f64::from(w) * scale).round() as u32).clamp(1, width);
    let nh = ((f64::from(h) * scale).round() as u32).clamp(1, height);
    let resized = if (nw, nh) == (w, h) {
        img.clone()
    } else {
        let filter = if scale < 1.0 {
            FilterType::Lanczos3
        } else {
            FilterType::CatmullRom
        };
        imageops::resize(img, nw, nh, filter)
    };
    if (nw, nh) == (width, height) {
        return resized;
    }
    let mut canvas = GrayImage::from_pixel(width, height, Luma([255]));
    let x = i64::from((width - nw) / 2);
    let y = i64::from((height - nh) / 2);
    imageops::overlay(&mut canvas, &resized, x, y);
    canvas
}

/// Recorta margens claras, mantendo um pequeno respiro. Páginas em branco ficam como estão.
pub fn crop_margins(img: &GrayImage) -> GrayImage {
    const DARK: u8 = 200;
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return img.clone();
    }
    // Ignora poeira: uma linha/coluna conta se tiver ao menos 0,2% de pixels escuros (mínimo 2).
    let min_row = (w / 500).max(2);
    let min_col = (h / 500).max(2);
    let mut row_counts = vec![0u32; h as usize];
    let mut col_counts = vec![0u32; w as usize];
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[0] < DARK {
            row_counts[y as usize] += 1;
            col_counts[x as usize] += 1;
        }
    }
    let top = row_counts.iter().position(|&c| c >= min_row);
    let bottom = row_counts.iter().rposition(|&c| c >= min_row);
    let left = col_counts.iter().position(|&c| c >= min_col);
    let right = col_counts.iter().rposition(|&c| c >= min_col);
    let (Some(top), Some(bottom), Some(left), Some(right)) = (top, bottom, left, right) else {
        return img.clone();
    };
    let pad_x = w / 50;
    let pad_y = h / 50;
    let x0 = (left as u32).saturating_sub(pad_x);
    let y0 = (top as u32).saturating_sub(pad_y);
    let x1 = (right as u32 + pad_x).min(w - 1);
    let y1 = (bottom as u32 + pad_y).min(h - 1);
    imageops::crop_imm(img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

/// Ajuste de contraste em torno do cinza médio; `amount` de -100 a 100.
pub fn apply_contrast(img: &mut GrayImage, amount: i32) {
    let c = f64::from(amount.clamp(-100, 100)) * 2.55;
    let factor = (259.0 * (c + 255.0)) / (255.0 * (259.0 - c));
    let lut: Vec<u8> = (0..=255u16)
        .map(|v| {
            (factor * (f64::from(v) - 128.0) + 128.0)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    for p in img.pixels_mut() {
        p.0[0] = lut[p.0[0] as usize];
    }
}

fn nearest_level(levels: &[u8], v: f32) -> u8 {
    let mut best = levels[0];
    let mut best_d = f32::MAX;
    for &l in levels {
        let d = (f32::from(l) - v).abs();
        if d < best_d {
            best_d = d;
            best = l;
        }
    }
    best
}

/// Reduz a imagem aos níveis de `depth`, com ou sem Floyd-Steinberg (varredura serpentina).
pub fn quantize(img: &mut GrayImage, depth: Depth, opts: &ImageOptions) {
    let levels = depth.levels();
    if levels.is_empty() {
        return;
    }
    let opts = opts.sanitized();
    if !opts.dither || opts.dither_strength == 0.0 {
        for p in img.pixels_mut() {
            p.0[0] = match depth {
                Depth::Mono => {
                    if p.0[0] >= opts.threshold {
                        255
                    } else {
                        0
                    }
                }
                _ => nearest_level(levels, f32::from(p.0[0])),
            };
        }
        return;
    }

    let (w, h) = (img.width() as usize, img.height() as usize);
    let s = opts.dither_strength;
    // Erros acumulados da linha atual e da próxima, com 1 pixel de folga em cada lado.
    let mut cur = vec![0f32; w + 2];
    let mut next = vec![0f32; w + 2];
    let buf: &mut [u8] = img;
    for y in 0..h {
        let ltr = y % 2 == 0;
        for i in 0..w {
            let x = if ltr { i } else { w - 1 - i };
            let idx = y * w + x;
            let old = (f32::from(buf[idx]) + cur[x + 1]).clamp(0.0, 255.0);
            let new = nearest_level(levels, old);
            buf[idx] = new;
            let err = (old - f32::from(new)) * s;
            // Vizinhos: à frente (7/16), atrás-abaixo (3/16), abaixo (5/16), à frente-abaixo (1/16).
            let (fwd, back) = if ltr { (x + 2, x) } else { (x, x + 2) };
            cur[fwd] += err * 7.0 / 16.0;
            next[back] += err * 3.0 / 16.0;
            next[x + 1] += err * 5.0 / 16.0;
            next[fwd] += err * 1.0 / 16.0;
        }
        std::mem::swap(&mut cur, &mut next);
        next.iter_mut().for_each(|e| *e = 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> GrayImage {
        GrayImage::from_fn(w, h, |x, _| Luma([(x * 255 / (w - 1)) as u8]))
    }

    #[test]
    fn fit_produces_exact_size_and_white_letterbox() {
        let src = GrayImage::from_pixel(1000, 500, Luma([0]));
        let out = fit_contain(&src, 480, 800);
        assert_eq!(out.dimensions(), (480, 800));
        assert_eq!(
            out.get_pixel(240, 5).0[0],
            255,
            "faixa superior deve ser branca"
        );
        assert_eq!(out.get_pixel(240, 400).0[0], 0, "conteúdo centralizado");
    }

    #[test]
    fn auto_orientation_rotates_landscape_pages() {
        let src = GrayImage::from_pixel(800, 480, Luma([0]));
        let opts = ImageOptions {
            orientation: Orientation::Auto,
            ..Default::default()
        };
        let out = prepare(&src, 480, 800, &opts);
        // Girada, a página preenche a tela inteira.
        assert_eq!(out.get_pixel(240, 5).0[0], 0);
    }

    #[test]
    fn crop_removes_white_margins() {
        let mut src = GrayImage::from_pixel(1000, 1000, Luma([255]));
        for y in 400..600 {
            for x in 300..700 {
                src.put_pixel(x, y, Luma([0]));
            }
        }
        let out = crop_margins(&src);
        assert!(
            out.width() < 500 && out.height() < 300,
            "{:?}",
            out.dimensions()
        );
        let blank = GrayImage::from_pixel(100, 100, Luma([255]));
        assert_eq!(crop_margins(&blank).dimensions(), (100, 100));
    }

    #[test]
    fn quantize_uses_only_allowed_levels() {
        for depth in [Depth::Mono, Depth::Gray4] {
            for dither in [true, false] {
                let mut img = gradient(64, 16);
                let opts = ImageOptions {
                    dither,
                    ..Default::default()
                };
                quantize(&mut img, depth, &opts);
                assert!(img.pixels().all(|p| depth.levels().contains(&p.0[0])));
            }
        }
    }

    #[test]
    fn dithering_preserves_average_tone() {
        let mut img = GrayImage::from_pixel(100, 100, Luma([128]));
        let opts = ImageOptions {
            dither_strength: 1.0,
            ..Default::default()
        };
        quantize(&mut img, Depth::Mono, &opts);
        let mean: f64 = img.pixels().map(|p| f64::from(p.0[0])).sum::<f64>() / 10_000.0;
        assert!((mean - 128.0).abs() < 8.0, "média {mean}");
    }

    #[test]
    fn contrast_extremes() {
        let mut img = gradient(256, 1);
        apply_contrast(&mut img, 100);
        assert_eq!(img.get_pixel(10, 0).0[0], 0);
        assert_eq!(img.get_pixel(250, 0).0[0], 255);
        let mut img = gradient(256, 1);
        apply_contrast(&mut img, 0);
        assert_eq!(img, gradient(256, 1));
    }
}
