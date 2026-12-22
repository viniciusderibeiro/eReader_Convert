//! Página digitalizada com OCR (D-A15): foto da página com texto invisível por cima.
//!
//! O OCR acerta a prosa e as posições, mas não traz imagens, estilo nem confiança nos símbolos de
//! código-fonte (`{` vira `(`, `*` vira `t`). Aqui a foto completa o que falta: figuras e capa são
//! recortadas, o negrito sai da espessura do traço e o código é recortado linha a linha.
//!
//! Só recebe a imagem e as linhas; não depende do PDFium.

use image::{GrayImage, Luma};

use super::flow::{Line, Rect, Word, area, encode_gray, inside, union};
use crate::model::{EncodedImage, Facsimile, FacsimileRow};

/// Pixels por ponto da foto analisada. Os limites em pixels deste módulo supõem este valor.
pub(crate) const SCALE: f32 = 2.0;

/// Foto da página e a relação dela com as coordenadas do PDF.
pub(crate) struct Raster {
    pub image: GrayImage,
    /// Pixel do ponto (0, 0) do PDF.
    pub origin: (f32, f32),
    pub scale: f32,
}

/// Retângulo em pixels: esquerda, topo, direita, base (exclusivos).
type Pixels = [u32; 4];

impl Raster {
    fn pixels(&self, r: Rect) -> Pixels {
        let (w, h) = self.image.dimensions();
        let x = |v: f32| (self.origin.0 + v * self.scale).clamp(0.0, w as f32) as u32;
        let y = |v: f32| (self.origin.1 - v * self.scale).clamp(0.0, h as f32) as u32;
        [x(r[0]), y(r[3]), x(r[2]), y(r[1])]
    }

    fn points(&self, p: Pixels) -> Rect {
        let x = |v: u32| (v as f32 - self.origin.0) / self.scale;
        let y = |v: u32| (self.origin.1 - v as f32) / self.scale;
        [x(p[0]), y(p[3]), x(p[2]), y(p[1])]
    }

    /// Fração de pixels escuros (abaixo de 200) em `r`, fora dos `holes`, por amostragem.
    pub fn ink(&self, r: Rect, holes: &[Rect]) -> f32 {
        let [l, t, rt, b] = self.pixels(r);
        let holes: Vec<Pixels> = holes.iter().map(|&h| self.pixels(h)).collect();
        let (mut seen, mut dark) = (0usize, 0usize);
        for y in (t..b).step_by(3) {
            for x in (l..rt).step_by(3) {
                if holes
                    .iter()
                    .any(|h| x >= h[0] && x < h[2] && y >= h[1] && y < h[3])
                {
                    continue;
                }
                seen += 1;
                dark += usize::from(self.image.get_pixel(x, y)[0] < 200);
            }
        }
        if seen == 0 {
            0.0
        } else {
            dark as f32 / seen as f32
        }
    }

    pub fn cut(&self, r: Rect) -> Option<EncodedImage> {
        let [l, t, rt, b] = self.pixels(r);
        if rt <= l || b <= t {
            return None;
        }
        encode_gray(&image::imageops::crop_imm(&self.image, l, t, rt - l, b - t).to_image())
    }
}

/// O que a foto acrescenta ao texto do OCR.
#[derive(Default)]
pub(crate) struct Scanned {
    /// Linhas de prosa, com negrito.
    pub lines: Vec<Line>,
    pub figures: Vec<(Rect, EncodedImage)>,
    pub code: Vec<(Rect, Facsimile)>,
    /// A página inteira é uma ilustração (capa).
    pub picture: Option<EncodedImage>,
}

pub(crate) fn analyse(raster: &Raster, lines: Vec<Line>, page: Rect) -> Scanned {
    if is_picture(&raster.image) {
        return Scanned {
            picture: raster.cut(page),
            ..Default::default()
        };
    }
    let mut lines = merge_rows(lines);
    let mut out = Scanned::default();
    let mut blank = Vec::new();
    for r in figures(raster, &lines, area(page)) {
        if let Some(image) = raster.cut(r) {
            lines.retain(|l| !inside(l, r));
            blank.push(r);
            out.figures.push((r, image));
        }
    }
    mark_bold(raster, &mut lines);

    let height = page[3] - page[1];
    let code = code_lines(&lines, page[1], height);
    let mut i = 0;
    while i < lines.len() {
        if !code[i] {
            i += 1;
            continue;
        }
        let end = (i..lines.len()).find(|&j| !code[j]).unwrap_or(lines.len());
        let block = &lines[i..end];
        // Vai até a próxima linha de prosa: o OCR costuma perder a chave que fecha o bloco.
        let below = lines
            .iter()
            .enumerate()
            .filter(|(j, l)| !(i..end).contains(j) && l.top < block[block.len() - 1].bottom + 2.0)
            .map(|(_, l)| l.top)
            .fold(f32::MIN, f32::max);
        let last = block.iter().map(|l| l.bottom).fold(f32::MAX, f32::min);
        let bottom = below.max(last - 24.0).min(last);
        if let Some((r, f)) = facsimile(raster, block, bottom, &blank) {
            out.code.push((r, f));
            for l in &mut lines[i..end] {
                l.chars = 0;
            }
        }
        i = end;
    }
    lines.retain(|l| l.chars > 0 && l.text().chars().any(char::is_alphanumeric));
    out.lines = lines;
    out
}

/// Capa ou ilustração de página inteira: a maior parte não é papel.
fn is_picture(img: &GrayImage) -> bool {
    let mid = img.pixels().step_by(7).filter(|p| p.0[0] < 200).count();
    mid * 7 * 100 > img.pixels().len() * 35
}

/// Une pedaços que o OCR separou na mesma linha.
fn merge_rows(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        if let Some(prev) = out.last_mut() {
            let overlap = prev.top.min(line.top) - prev.bottom.max(line.bottom);
            let smaller = (prev.top - prev.bottom).min(line.top - line.bottom);
            if overlap >= smaller * 0.6 && line.left >= prev.right - prev.size {
                if let (Some((text, _)), false) = (prev.spans.last_mut(), line.spans.is_empty()) {
                    text.push(' ');
                }
                prev.spans.extend(line.spans);
                prev.words.extend(line.words);
                prev.right = prev.right.max(line.right);
                prev.top = prev.top.max(line.top);
                prev.bottom = prev.bottom.min(line.bottom);
                prev.chars += line.chars;
                continue;
            }
        }
        out.push(line);
    }
    out
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

// ------------------------------------------------------------------------------------------------
// Figuras
// ------------------------------------------------------------------------------------------------

/// Lado das células em que a tinta é somada, em pixels.
const CELL: u32 = 16;
/// Tinta por área: figuras ficam acima de 0,05; molduras e restos de texto, abaixo de 0,04.
const MIN_INK: f32 = 0.045;
/// Mais texto que isto dentro da área: é uma caixa ou tabela, não uma figura.
const FIGURE_MAX_CHARS: usize = 150;

/// Áreas com desenho, sem contar o que o OCR leu.
fn figures(raster: &Raster, lines: &[Line], page_area: f32) -> Vec<Rect> {
    let (w, h) = raster.image.dimensions();
    let (cw, ch) = ((w / CELL) as usize, (h / CELL) as usize);
    let mut ink = vec![0u32; cw * ch];
    let mut covered = vec![false; (w * h) as usize];
    for l in lines {
        let [x0, y0, x1, y1] =
            raster.pixels([l.left - 3.0, l.bottom - 3.0, l.right + 4.0, l.top + 2.0]);
        for y in y0..y1 {
            covered[(y * w + x0) as usize..(y * w + x1) as usize].fill(true);
        }
    }
    for (x, y, p) in raster.image.enumerate_pixels() {
        let (cx, cy) = ((x / CELL) as usize, (y / CELL) as usize);
        if p.0[0] < 150 && cx < cw && cy < ch && !covered[(y * w + x) as usize] {
            ink[cy * cw + cx] += 1;
        }
    }
    let mut parts: Vec<(Rect, f32)> = Vec::new();
    let mut seen = vec![false; ink.len()];
    for start in 0..ink.len() {
        if seen[start] || ink[start] < 12 {
            continue;
        }
        seen[start] = true;
        let mut queue = vec![start];
        let (mut l, mut t, mut r, mut b, mut total) = (cw, ch, 0, 0, 0u32);
        while let Some(i) = queue.pop() {
            let (x, y) = (i % cw, i / cw);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            total += ink[i];
            for ny in y.saturating_sub(3)..(y + 4).min(ch) {
                for nx in x.saturating_sub(3)..(x + 4).min(cw) {
                    let n = ny * cw + nx;
                    if !seen[n] && ink[n] >= 12 {
                        seen[n] = true;
                        queue.push(n);
                    }
                }
            }
        }
        let px = [l, t, r, b].map(|v| v as u32 * CELL);
        let size = ((px[2] - px[0]) * (px[3] - px[1])) as f32;
        if total as f32 / size >= MIN_INK && (r - l).max(b - t) >= 4 {
            parts.push((raster.points(px), total as f32));
        }
    }
    let chars = |r: Rect| -> usize { lines.iter().filter(|l| inside(l, r)).map(|l| l.chars).sum() };
    // Partes próximas são a mesma ilustração, desde que não haja texto entre elas.
    let mut merged: Vec<Rect> = Vec::new();
    for (r, _) in parts {
        let mut r = r;
        while let Some(i) = merged.iter().position(|&m| {
            let near = |a0: f32, a1: f32, b0: f32, b1: f32| a0 <= b1 + 40.0 && b0 <= a1 + 40.0;
            near(m[0], m[2], r[0], r[2]) && near(m[1], m[3], r[1], r[3]) && chars(union(m, r)) <= 60
        }) {
            r = union(r, merged.swap_remove(i));
        }
        merged.push(r);
    }
    let body = median(lines.iter().map(|l| l.size).collect()).unwrap_or(10.0);
    merged
        .into_iter()
        .filter(|&r| {
            r[2] - r[0] >= 48.0
                && r[3] - r[1] >= 48.0
                && area(r) >= page_area * 0.012
                && chars(r) <= FIGURE_MAX_CHARS
        })
        .map(|r| {
            // Letreiro logo abaixo, maior que o corpo do texto, faz parte do desenho.
            lines
                .iter()
                .filter(|l| {
                    l.size > body * 1.2
                        && l.top <= r[1] + 4.0
                        && l.top >= r[1] - 16.0
                        && l.left >= r[0] - 20.0
                        && l.right <= r[2] + 20.0
                })
                .map(|l| [l.left, l.bottom - 2.0, l.right, l.top])
                .fold(r, union)
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------
// Negrito
// ------------------------------------------------------------------------------------------------

/// Tinta de uma linha em relação ao tamanho dela; em negrito passa de 1,5× a da prosa da página.
fn mark_bold(raster: &Raster, lines: &mut [Line]) {
    let weight = |l: &Line| {
        let [x0, y0, x1, y1] = raster.pixels([l.left, l.bottom, l.right, l.top]);
        let mut sum = 0u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let dark = 255 - u32::from(raster.image.get_pixel(x, y).0[0]);
                sum += if dark >= 40 { dark } else { 0 };
            }
        }
        sum as f32 / ((l.right - l.left) * l.size).max(1.0)
    };
    let weights: Vec<f32> = lines.iter().map(weight).collect();
    let prose = weights
        .iter()
        .zip(lines.iter())
        .filter(|(_, l)| l.chars > 30);
    let Some(typical) = median(prose.map(|(w, _)| *w).collect()).filter(|t| *t > 0.0) else {
        return;
    };
    for (line, w) in lines.iter_mut().zip(weights) {
        if line.chars >= 6 && w >= typical * 1.5 {
            line.spans.iter_mut().for_each(|(_, s)| s.bold = true);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Código-fonte
// ------------------------------------------------------------------------------------------------

/// Passo entre caracteres medido pelo início das palavras: (passo, desvio relativo, palavras,
/// letras). Em fonte de largura fixa o desvio fica perto de 0,02; na prosa, de 0,09.
fn pitch(words: &[Word]) -> Option<(f32, f32, usize, usize)> {
    let steps: Vec<(f32, f32)> = words
        .windows(2)
        .map(|w| {
            let n = (w[0].chars + 1) as f32;
            ((w[1].left - w[0].left) / n, n)
        })
        .collect();
    let total: f32 = steps.iter().map(|s| s.1).sum();
    if steps.is_empty() {
        return None;
    }
    let mean = (steps.iter().map(|(v, n)| v * n).sum::<f32>() / total).max(0.1);
    let var = steps
        .iter()
        .map(|(v, n)| n * (v - mean).powi(2))
        .sum::<f32>()
        / total;
    Some((mean, var.sqrt() / mean, steps.len(), total as usize))
}

/// Sinais que só aparecem em código.
fn looks_like_code(text: &str) -> bool {
    const WORDS: [&str; 24] = [
        "public",
        "private",
        "protected",
        "import",
        "package",
        "return",
        "assert",
        "class",
        "static",
        "final",
        "throw",
        "if",
        "else",
        "for",
        "while",
        "try",
        "catch",
        "int",
        "void",
        "String",
        "const",
        "def",
        "function",
        "var",
    ];
    let t = text.trim();
    if ["//", "/*", "*/", "!!", "@", "#include"]
        .iter()
        .any(|p| t.starts_with(p))
    {
        return !t.contains(' ') || !t.starts_with('@');
    }
    let first = t.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    if WORDS.contains(&first) && t.contains([';', '(', '{', ')']) {
        return true;
    }
    let c: Vec<char> = t.chars().collect();
    let word = |i: usize| c.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_');
    (1..c.len()).any(|i| {
        let call = c[i] == '(' && c.get(i + 1) == Some(&')') && word(i - 1);
        // `objeto.metodo(`
        let member = c[i] == '.' && word(i - 1) && word(i + 1) && {
            let end = (i + 1..c.len()).find(|&j| !word(j)).unwrap_or(c.len());
            c.get(end) == Some(&'(')
        };
        // `x = 1`, `x += y`
        let assign = c[i] == '=' && (c[i - 1] == ' ' || "+-*/".contains(c[i - 1])) && {
            c.get(i + 1) == Some(&' ')
                && c.get(i + 2)
                    .is_some_and(|c| c.is_alphanumeric() || "\"“('".contains(*c))
        };
        call || member || assign
    })
}

/// Marca as linhas de código. Decide por bloco: uma linha solta nunca basta.
fn code_lines(lines: &[Line], base: f32, height: f32) -> Vec<bool> {
    let mut out = vec![false; lines.len()];
    let Some(size) = median(lines.iter().map(|l| l.size).collect()) else {
        return out;
    };
    let mut body: Vec<&Line> = lines
        .iter()
        .filter(|l| l.chars >= 25 && (0.9..1.15).contains(&(l.size / size)))
        .collect();
    if body.is_empty() {
        body = lines.iter().collect();
    }
    let edge = |f: fn(&Line) -> f32, tenth: usize| {
        let mut v: Vec<f32> = body.iter().map(|l| f(l)).collect();
        v.sort_by(f32::total_cmp);
        v[(v.len() - 1) * tenth / 10]
    };
    let (left, right) = (edge(|l| l.left, 1), edge(|l| l.right, 9));
    let indented = |l: &Line| l.left > left + 8.0;
    let wide = |l: &Line| l.right - l.left > (right - left) * 0.75;

    // 2: certamente código; 1: pode ser; 0: não se sabe; -1: prosa.
    let score: Vec<i8> = lines
        .iter()
        .map(|l| {
            // Cabeçalho e rodapé.
            let middle = ((l.top + l.bottom) / 2.0 - base) / height;
            if !(0.07..0.925).contains(&middle) {
                return -1;
            }
            let text = l.text();
            let p = pitch(&l.words);
            let mono = p.is_some_and(|(_, dev, n, len)| dev < 0.045 && n >= 2 && len >= 8);
            let prose = p.is_some_and(|(_, dev, n, _)| dev >= 0.055 && n >= 2);
            let strong = looks_like_code(&text);
            let end = text.trim_end().ends_with([';', '{', '}']);
            if (mono && (strong || end)) || (strong && end && !(prose && wide(l))) {
                2
            } else if prose && !strong {
                -1
            } else if indented(l) && (mono || ((strong || end) && !prose) || l.chars <= 4) {
                1
            } else if !indented(l) || wide(l) {
                -1
            } else {
                0
            }
        })
        .collect();
    let mut i = 0;
    while i < lines.len() {
        if score[i] < 0 {
            i += 1;
            continue;
        }
        let end = (i..lines.len())
            .find(|&j| score[j] < 0)
            .unwrap_or(lines.len());
        let (mut a, mut b) = (i, end);
        while a < b && score[a] == 0 {
            a += 1;
        }
        while b > a && score[b - 1] == 0 {
            b -= 1;
        }
        let sure = score[a..b].iter().filter(|s| **s == 2).count();
        if sure >= 1 && sure * 4 >= b - a {
            out[a..b].fill(true);
        }
        i = end;
    }
    // Até três linhas em dúvida entre dois trechos de código também são código.
    let marked: Vec<usize> = (0..out.len()).filter(|&i| out[i]).collect();
    for w in marked.windows(2) {
        let gap = w[0] + 1..w[1];
        if gap.len() <= 3 && lines[gap.clone()].iter().all(|l| indented(l) && !wide(l)) {
            out[gap].fill(true);
        }
    }
    out
}

/// Tinta de letra: mais clara que a de figura, porque a digitalização desbota o código.
const INK: u8 = 205;

/// Recorta um bloco de código em linhas de imagem, sem as molduras.
fn facsimile(
    raster: &Raster,
    lines: &[Line],
    bottom: f32,
    blank: &[Rect],
) -> Option<(Rect, Facsimile)> {
    let first = lines.first()?;
    let left = lines.iter().map(|l| l.left).fold(f32::MAX, f32::min);
    let right = lines.iter().map(|l| l.right).fold(0.0, f32::max);
    let r = [left - 6.0, bottom, right + 30.0, first.top + 2.0];
    let steps = lines
        .iter()
        .filter_map(|l| pitch(&l.words))
        .filter(|(_, dev, n, _)| *dev < 0.05 && *n >= 2)
        .map(|p| p.0);
    let pitch = median(steps.collect()).unwrap_or(first.size * 0.45) * raster.scale;

    let [x0, y0, x1, y1] = raster.pixels(r);
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let mut img = image::imageops::crop_imm(&raster.image, x0, y0, x1 - x0, y1 - y0).to_image();
    for b in blank {
        let [l, t, rt, bt] = raster.pixels(*b);
        for y in t.max(y0)..bt.min(y1) {
            for x in l.max(x0)..rt.min(x1) {
                img.put_pixel(x - x0, y - y0, Luma([255]));
            }
        }
    }
    erase_rules(&mut img);
    stretch(&mut img);

    let rows = text_rows(&img);
    let typical = median(rows.iter().map(|r| (r.1 - r.0) as f32).collect())?;
    let mut out = Vec::new();
    let mut previous: Option<u32> = None;
    for (top, end) in rows {
        let words = row_words(&img, top, end, (pitch * 0.75) as u32);
        let (Some(start), Some(stop)) = (words.first().map(|w| w.0), words.last().map(|w| w.1))
        else {
            continue;
        };
        let (l, t) = (start.saturating_sub(2), top.saturating_sub(2));
        let (rt, b) = ((stop + 3).min(img.width()), (end + 2).min(img.height()));
        let image = encode_gray(&image::imageops::crop_imm(&img, l, t, rt - l, b - t).to_image())?;
        out.push(FacsimileRow {
            image,
            indent: l,
            words: words.iter().map(|w| (w.0 - l, w.1 - l)).collect(),
            gap: previous.is_some_and(|p| top.saturating_sub(p) as f32 > typical * 1.6),
        });
        previous = Some(end);
    }
    let margin = out.iter().map(|r| r.indent).min()?;
    out.iter_mut().for_each(|r| r.indent -= margin);
    let text: Vec<String> = lines.iter().map(Line::text).collect();
    Some((
        r,
        Facsimile {
            rows: out,
            pitch,
            text: text.join("\n"),
        },
    ))
}

/// Apaga fios de moldura: corridas longas de tinta na horizontal ou na vertical.
fn erase_rules(img: &mut GrayImage) {
    let (w, h) = img.dimensions();
    let mut hits: Vec<(u32, u32, u32, u32)> = Vec::new();
    let mut scan = |outer: u32, inner: u32, min: u32, horizontal: bool| {
        for a in 0..outer {
            let mut start = None;
            for b in 0..=inner {
                let ink = b < inner && {
                    let (x, y) = if horizontal { (b, a) } else { (a, b) };
                    img.get_pixel(x, y).0[0] < INK
                };
                match (ink, start) {
                    (true, None) => start = Some(b),
                    (false, Some(s)) => {
                        if b - s >= min {
                            hits.push(if horizontal {
                                (s, a, b, a + 1)
                            } else {
                                (a, s, a + 1, b)
                            });
                        }
                        start = None;
                    }
                    _ => {}
                }
            }
        }
    };
    scan(h, w, 130, true);
    scan(w, h, 44, false);
    for (l, t, r, b) in hits {
        for y in t.saturating_sub(2)..(b + 2).min(h) {
            for x in l.saturating_sub(2)..(r + 2).min(w) {
                img.put_pixel(x, y, Luma([255]));
            }
        }
    }
}

/// Escurece o traço e clareia o papel, pela tinta mais escura do próprio trecho.
fn stretch(img: &mut GrayImage) {
    let mut hist = [0u32; 256];
    for p in img.pixels().filter(|p| p.0[0] < INK) {
        hist[p.0[0] as usize] += 1;
    }
    let total: u32 = hist.iter().sum();
    let mut seen = 0;
    let dark = hist
        .iter()
        .position(|n| {
            seen += n;
            seen * 4 >= total.max(1)
        })
        .unwrap_or(70) as f32;
    let white = 225.0;
    let dark = dark.min(white - 40.0);
    for p in img.pixels_mut() {
        let v = (f32::from(p.0[0]) - dark) * 255.0 / (white - dark);
        p.0[0] = v.clamp(0.0, 255.0) as u8;
    }
}

/// Faixas verticais com texto: (topo, base).
fn text_rows(img: &GrayImage) -> Vec<(u32, u32)> {
    let (w, h) = img.dimensions();
    let ink = |y: u32| (0..w).filter(|&x| img.get_pixel(x, y).0[0] < 190).count();
    let mut rows: Vec<(u32, u32, usize)> = Vec::new();
    let mut open = false;
    for y in 0..h {
        let n = ink(y);
        if n < 2 {
            open = false;
            continue;
        }
        match rows.last_mut() {
            Some(r) if open => (r.1, r.2) = (y + 1, r.2 + n),
            // Acentos e pingos ficam a poucos pixels da letra.
            Some(r) if y - r.1 <= 3 && r.1 - r.0 < 6 => (r.1, r.2) = (y + 1, r.2 + n),
            _ => rows.push((y, y + 1, n)),
        }
        open = true;
    }
    // O que encosta no topo é o resto da linha anterior.
    rows.into_iter()
        .filter(|r| r.2 >= 8 && r.1 - r.0 >= 4 && !(r.0 == 0 && r.1 < 12))
        .map(|r| (r.0, r.1))
        .collect()
}

/// Palavras de uma faixa: colunas com tinta separadas por mais que `gap` pixels.
fn row_words(img: &GrayImage, top: u32, bottom: u32, gap: u32) -> Vec<(u32, u32)> {
    let mut words: Vec<(u32, u32)> = Vec::new();
    for x in 0..img.width() {
        if !(top..bottom).any(|y| img.get_pixel(x, y).0[0] < 190) {
            continue;
        }
        match words.last_mut() {
            Some(w) if x - w.1 <= gap => w.1 = x + 1,
            _ => words.push((x, x + 1)),
        }
    }
    words
}

#[cfg(test)]
#[path = "scan_test.rs"]
mod tests;
