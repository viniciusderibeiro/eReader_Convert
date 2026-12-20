//! Processamento de páginas para telas e-ink: recorte de margens, divisão em faixas, rotação, encaixe
//! na resolução do aparelho, curva de tons, nitidez e quantização (1 bit, 4 tons ou 8 bits) com
//! difusão de erro (Atkinson ou Floyd-Steinberg).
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

/// Divisão de uma página vertical em faixas horizontais, lidas com o aparelho deitado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Split {
    #[default]
    None,
    Two,
    Three,
}

impl Split {
    pub fn parts(self) -> u32 {
        match self {
            Self::None => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}

/// Algoritmo de difusão de erro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DitherAlgorithm {
    /// Descarta 1/4 do erro: brancos e pretos ficam limpos. Melhor para texto, ilustrações e mangás.
    #[default]
    Atkinson,
    /// Distribui todo o erro: melhor para fotografias com degradês.
    FloydSteinberg,
}

impl DitherAlgorithm {
    /// Vizinhos que recebem o erro: deslocamento na direção da varredura, linhas abaixo e peso.
    fn kernel(self) -> &'static [(isize, usize, f32)] {
        match self {
            Self::Atkinson => &[
                (1, 0, 1.0 / 8.0),
                (2, 0, 1.0 / 8.0),
                (-1, 1, 1.0 / 8.0),
                (0, 1, 1.0 / 8.0),
                (1, 1, 1.0 / 8.0),
                (0, 2, 1.0 / 8.0),
            ],
            Self::FloydSteinberg => &[
                (1, 0, 7.0 / 16.0),
                (-1, 1, 3.0 / 16.0),
                (0, 1, 5.0 / 16.0),
                (1, 1, 1.0 / 16.0),
            ],
        }
    }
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
    /// Divide páginas verticais em faixas com sobreposição.
    pub split: Split,
    /// Escurece cinzas-escuros e clareia fundos amarelados (ver [`tone_curve`]).
    pub enhance: bool,
    /// Nitidez aplicada depois do redimensionamento, de 0,0 a 1,0.
    pub sharpen: f32,
    /// Contraste de -100 a 100 (0 = sem alteração).
    pub contrast: i32,
    /// Ativa o dithering.
    pub dither: bool,
    pub dither_algorithm: DitherAlgorithm,
    /// Intensidade do dithering, de 0,0 a 1,0.
    pub dither_strength: f32,
    /// Limiar do preto e branco sem dithering (0–255).
    pub threshold: u8,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            orientation: Orientation::Portrait,
            crop_margins: true,
            split: Split::None,
            enhance: true,
            sharpen: 0.5,
            contrast: 0,
            dither: true,
            dither_algorithm: DitherAlgorithm::Atkinson,
            dither_strength: 1.0,
            threshold: 128,
        }
    }
}

impl ImageOptions {
    pub fn sanitized(mut self) -> Self {
        self.contrast = self.contrast.clamp(-100, 100);
        let unit = |v: f32, default: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                default
            }
        };
        self.dither_strength = unit(self.dither_strength, 1.0);
        self.sharpen = unit(self.sharpen, 0.5);
        self
    }
}

/// Fator de supersampling usado ao renderizar origens vetoriais antes de reduzir para a tela.
pub const SUPERSAMPLE: u32 = 2;

/// Parte da altura de cada faixa repetida na faixa seguinte, para nenhuma linha de texto se perder.
const SPLIT_OVERLAP: f64 = 0.08;
/// Distância máxima (fração da faixa) para estender um corte até um espaço entre linhas.
const SPLIT_SNAP: f64 = 0.05;
/// Respiro (fração da faixa) entre o corte e a borda da tela.
const SPLIT_PADDING: f64 = 0.015;
/// O recorte nunca deixa menos que esta fração da página: uma página com uma só linha não vira letras
/// gigantes.
const MIN_CROP: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// Área aproveitada da página: o conteúdo sem as margens ou a página inteira.
fn content_area(page: &GrayImage, opts: &ImageOptions) -> Area {
    let (w, h) = page.dimensions();
    let whole = Area { x: 0, y: 0, w, h };
    if !opts.crop_margins {
        return whole;
    }
    let Some(c) = content_box(page) else {
        return whole;
    };
    let min = |total: u32| (f64::from(total) * MIN_CROP).round() as u32;
    let (x, cw) = widen(c.x, c.w, w, min(w));
    let (y, ch) = widen(c.y, c.h, h, min(h));
    Area { x, y, w: cw, h: ch }
}

/// Aumenta o trecho `start..start + len` até `target`, sem passar de `total`. O acréscimo vem de cada
/// lado na proporção do espaço livre: um texto no topo da página continua no topo.
fn widen(start: u32, len: u32, total: u32, target: u32) -> (u32, u32) {
    let target = target.min(total);
    if len >= target {
        return (start, len);
    }
    let free = u64::from(total - len);
    let before = (u64::from(target - len) * u64::from(start) / free) as u32;
    (start - before, target)
}

/// Área da página que vai para as telas e se ela é girada. O recorte é completado com a própria
/// página até a proporção da tela, em vez de centralizar o conteúdo entre faixas brancas.
fn screen_area(
    page: &GrayImage,
    width: u32,
    height: u32,
    opts: &ImageOptions,
    parts: u32,
) -> (Area, bool) {
    let a = content_area(page, opts);
    let rotate = rotates(a.w, a.h, opts, parts);
    if !opts.crop_margins {
        return (a, rotate);
    }
    let (sw, sh) = if rotate {
        (height, width)
    } else {
        (width, height)
    };
    let (sw, sh) = (
        f64::from(sw),
        f64::from(sh) * (f64::from(parts) - f64::from(parts - 1) * SPLIT_OVERLAP),
    );
    let (x, w) = widen(
        a.x,
        a.w,
        page.width(),
        (f64::from(a.h) * sw / sh).round() as u32,
    );
    let (y, h) = widen(
        a.y,
        a.h,
        page.height(),
        (f64::from(a.w) * sh / sw).round() as u32,
    );
    (Area { x, y, w, h }, rotate)
}

/// Altura de cada faixa ao dividir `h` em `parts` com sobreposição.
fn strip_height(h: u32, parts: u32) -> f64 {
    f64::from(h) / (f64::from(parts) - f64::from(parts - 1) * SPLIT_OVERLAP)
}

fn rotates(w: u32, h: u32, opts: &ImageOptions, parts: u32) -> bool {
    // Com divisão ativa o aparelho fica deitado: faixas e páginas largas são giradas.
    if parts > 1 {
        return true;
    }
    match (opts.split, opts.orientation) {
        (Split::None, Orientation::Portrait) => false,
        (Split::None, Orientation::Landscape) => true,
        _ => w > h,
    }
}

/// Pixels de tela por pixel de `page` no resultado final. Acima de `1 / SUPERSAMPLE`, vale a pena
/// renderizar a origem vetorial de novo, maior.
pub fn screen_scale(
    page: &GrayImage,
    width: u32,
    height: u32,
    opts: &ImageOptions,
    parts: u32,
) -> f64 {
    let (area, rotate) = screen_area(page, width, height, opts, parts);
    let (w, h) = (f64::from(area.w), strip_height(area.h, parts));
    let (w, h) = if rotate { (h, w) } else { (w, h) };
    f64::min(f64::from(width) / w, f64::from(height) / h)
}

/// Corta a área em `parts` faixas de mesma altura final. Os cortes são estendidos até o espaço em
/// branco mais próximo, para não partir linhas de texto ao meio.
fn split_strips(img: &GrayImage, parts: u32) -> Vec<GrayImage> {
    let (w, h) = img.dimensions();
    if parts <= 1 || h < parts * 8 {
        return vec![img.clone(); parts.max(1) as usize];
    }
    let blank: Vec<bool> = img
        .rows()
        .map(|mut row| row.all(|p| p.0[0] >= DARK))
        .collect();
    let strip = strip_height(h, parts);
    let step = strip * (1.0 - SPLIT_OVERLAP);
    let snap = (strip * SPLIT_SNAP) as u32;
    let ranges: Vec<(u32, u32)> = (0..parts)
        .map(|i| {
            let top = (f64::from(i) * step).round() as u32;
            let bottom = ((f64::from(i) * step + strip).round() as u32).min(h);
            let top = (top.saturating_sub(snap)..=top)
                .rev()
                .find(|&y| y == 0 || blank[y as usize])
                .unwrap_or(top);
            let bottom = (bottom..=(bottom + snap).min(h))
                .find(|&y| y == h || blank[y as usize])
                .unwrap_or(bottom);
            (top, bottom)
        })
        .collect();
    // Mesma altura para todas: o tamanho da letra não muda de uma faixa para outra.
    let pad = (strip * SPLIT_PADDING).round() as u32;
    let tallest = ranges.iter().map(|(t, b)| b - t).max().unwrap_or(h) + 2 * pad;
    ranges
        .into_iter()
        .map(|(top, bottom)| {
            let mut out = GrayImage::from_pixel(w, tallest, Luma([255]));
            let part = imageops::crop_imm(img, 0, top, w, bottom - top).to_image();
            imageops::replace(&mut out, &part, 0, i64::from(pad));
            out
        })
        .collect()
}

/// Prepara uma página em `parts` telas: recorte, divisão, rotação, encaixe em `width`×`height` (fundo
/// branco), curva de tons, nitidez e contraste. Não quantiza.
pub fn prepare(
    page: &GrayImage,
    width: u32,
    height: u32,
    opts: &ImageOptions,
    parts: u32,
) -> Vec<GrayImage> {
    let opts = opts.sanitized();
    let (a, rotate) = screen_area(page, width, height, &opts, parts);
    let area = imageops::crop_imm(page, a.x, a.y, a.w, a.h).to_image();
    split_strips(&area, parts)
        .into_iter()
        .map(|img| {
            let img = if rotate {
                imageops::rotate90(&img)
            } else {
                img
            };
            let mut fitted = fit_contain(&img, width, height);
            if opts.enhance {
                tone_curve(&mut fitted);
            }
            // Imagens já no tamanho da tela não perderam definição: ficam como estão.
            if opts.sharpen > 0.0 && img.dimensions() != (width, height) {
                unsharp_mask(&mut fitted, opts.sharpen);
            }
            if opts.contrast != 0 {
                apply_contrast(&mut fitted, opts.contrast);
            }
            fitted
        })
        .collect()
}

/// Prepara e quantiza na profundidade pedida; devolve uma imagem por tela.
pub fn process(
    page: &GrayImage,
    width: u32,
    height: u32,
    depth: Depth,
    opts: &ImageOptions,
    parts: u32,
) -> Vec<GrayImage> {
    let mut screens = prepare(page, width, height, opts, parts);
    for img in &mut screens {
        quantize(img, depth, opts);
    }
    screens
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

/// Abaixo deste valor um pixel conta como conteúdo, não como papel.
const DARK: u8 = 200;

/// Retângulo do conteúdo, com um pequeno respiro. `None` em páginas em branco ou minúsculas.
fn content_box(img: &GrayImage) -> Option<Area> {
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return None;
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
    let top = row_counts.iter().position(|&c| c >= min_row)? as u32;
    let bottom = row_counts.iter().rposition(|&c| c >= min_row)? as u32;
    let left = col_counts.iter().position(|&c| c >= min_col)? as u32;
    let right = col_counts.iter().rposition(|&c| c >= min_col)? as u32;
    let (pad_x, pad_y) = (w / 50, h / 50);
    let x = left.saturating_sub(pad_x);
    let y = top.saturating_sub(pad_y);
    Some(Area {
        x,
        y,
        w: (right + pad_x).min(w - 1) - x + 1,
        h: (bottom + pad_y).min(h - 1) - y + 1,
    })
}

/// Fração de pixels claros (papel) numa janela quadrada em torno de cada pixel, por imagem integral.
fn paper_fraction(img: &GrayImage, radius: usize) -> Vec<f32> {
    /// A partir deste valor um pixel conta como papel, mesmo amarelado.
    const PAPER: u8 = 190;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let src: &[u8] = img;
    let stride = w + 1;
    let mut sums = vec![0u32; stride * (h + 1)];
    for y in 0..h {
        let mut row = 0;
        for x in 0..w {
            row += u32::from(src[y * w + x] >= PAPER);
            sums[(y + 1) * stride + x + 1] = sums[y * stride + x + 1] + row;
        }
    }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(radius), (y + radius + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(radius), (x + radius + 1).min(w));
            let count = sums[y1 * stride + x1] + sums[y0 * stride + x0]
                - sums[y0 * stride + x1]
                - sums[y1 * stride + x0];
            out.push(count as f32 / ((y1 - y0) * (x1 - x0)) as f32);
        }
    }
    out
}

/// Curva de tons para leitura: papel amarelado (232 ou mais) vira branco, cinza-escuro (até 48) vira
/// preto e os meios-tons escurecem levemente (gama 1,15).
///
/// O escurecimento só vale onde o papel predomina em volta, como entre letras e linhas. No interior
/// de fotos, as sombras e os degradês mantêm os tons do original.
pub fn tone_curve(img: &mut GrayImage) {
    const BLACK: f32 = 48.0;
    const WHITE: f32 = 232.0;
    /// Em fotos, só os tons acima deste clareiam até o branco.
    const HIGHLIGHT: f32 = 200.0;
    const GAMMA: f32 = 1.15;
    const RADIUS: usize = 16;
    /// Fração de papel em que a vizinhança passa de "foto" a "texto". Começa na metade porque é o
    /// máximo que se vê de dentro da borda reta de uma foto.
    const TEXT: (f32, f32) = (0.5, 0.6);
    let text: [f32; 256] = std::array::from_fn(|v| {
        let t = ((v as f32 - BLACK) / (WHITE - BLACK)).clamp(0.0, 1.0);
        t.powf(GAMMA) * 255.0
    });
    let photo: [f32; 256] = std::array::from_fn(|v| {
        let t = ((v as f32 - HIGHLIGHT) / (WHITE - HIGHLIGHT)).clamp(0.0, 1.0);
        (v as f32).min(WHITE) + t * (255.0 - WHITE)
    });
    let paper = paper_fraction(img, RADIUS);
    for (p, &around) in img.pixels_mut().zip(&paper) {
        let v = usize::from(p.0[0]);
        let weight = ((around - TEXT.0) / (TEXT.1 - TEXT.0)).clamp(0.0, 1.0);
        p.0[0] = (photo[v] + (text[v] - photo[v]) * weight).round() as u8;
    }
}

/// Nitidez por máscara de desfoque 3×3; `amount` de 0,0 a 1,0. Diferenças pequenas são ignoradas para
/// não realçar ruído.
pub fn unsharp_mask(img: &mut GrayImage, amount: f32) {
    const GAIN: f32 = 2.0;
    const THRESHOLD: f32 = 4.0;
    let src = img.clone();
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    for (x, y, p) in img.enumerate_pixels_mut() {
        let xs = [x.saturating_sub(1), x, (x + 1).min(w - 1)];
        let ys = [y.saturating_sub(1), y, (y + 1).min(h - 1)];
        let mut sum = 0u32;
        for (j, &sy) in ys.iter().enumerate() {
            for (i, &sx) in xs.iter().enumerate() {
                let weight = (1 + u32::from(i == 1)) * (1 + u32::from(j == 1));
                sum += weight * u32::from(src.get_pixel(sx, sy).0[0]);
            }
        }
        let v = f32::from(p.0[0]);
        let diff = v - sum as f32 / 16.0;
        if diff.abs() >= THRESHOLD {
            p.0[0] = (v + GAIN * amount * diff).round().clamp(0.0, 255.0) as u8;
        }
    }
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

/// Reduz a imagem aos níveis de `depth`, com ou sem difusão de erro (varredura serpentina).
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

    const PAD: usize = 2;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let strength = opts.dither_strength;
    let kernel = opts.dither_algorithm.kernel();
    // Erros acumulados da linha atual e das duas seguintes, com folga nas laterais.
    let mut rows: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0f32; w + 2 * PAD]);
    let buf: &mut [u8] = img;
    for y in 0..h {
        let ltr = y % 2 == 0;
        for i in 0..w {
            let x = if ltr { i } else { w - 1 - i };
            let idx = y * w + x;
            let old = (f32::from(buf[idx]) + rows[0][x + PAD]).clamp(0.0, 255.0);
            let new = nearest_level(levels, old);
            buf[idx] = new;
            let err = (old - f32::from(new)) * strength;
            if err == 0.0 {
                continue;
            }
            for &(dx, dy, weight) in kernel {
                let dx = if ltr { dx } else { -dx };
                rows[dy][(x + PAD).wrapping_add_signed(dx)] += err * weight;
            }
        }
        rows.rotate_left(1);
        rows[2].fill(0.0);
    }
}

#[cfg(test)]
#[path = "imaging_test.rs"]
mod tests;
