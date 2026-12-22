//! PDF com texto → documento refluível (D-A15).
//!
//! O PDFium entrega caracteres soltos, com posição, tamanho e fonte. Eles viram linhas (pelas
//! quebras que o PDFium marca e pela posição), as linhas viram parágrafos (espaçamento, recuo e
//! mudança de tamanho), e os parágrafos maiores que o corpo do texto viram títulos, com níveis pela
//! ordem dos tamanhos. Cabeçalhos e rodapés repetidos e números de página são descartados. Imagens
//! entram na posição em que aparecem; desenhos vetoriais grandes são renderizados como imagem.
//!
//! A análise ([`assemble`]) não depende do PDFium e é testada com linhas sintéticas.

use std::collections::HashMap;
use std::io::Cursor;

use image::GrayImage;
use pdfium_render::prelude::*;

use super::chapters;
use super::scan::{self, Raster};
use crate::error::{CoreError, Result};
use crate::model::{Align, Block, Chapter, EncodedImage, FlowDocument, Metadata, Span, TextBlock};
use crate::progress::CancelToken;

/// Estilo de um trecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Style {
    pub bold: bool,
    pub italic: bool,
    /// Largura fixa (código-fonte).
    pub mono: bool,
}

/// Palavra na linha: posição horizontal e número de letras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Word {
    pub left: f32,
    pub right: f32,
    pub chars: usize,
}

/// Linha de texto na página, em pontos (origem embaixo, à esquerda, como no PDF).
#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    pub spans: Vec<(String, Style)>,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    /// Tamanho de fonte predominante.
    pub size: f32,
    pub chars: usize,
    /// Mantém a quebra antes desta linha (só em títulos).
    pub hard_break: bool,
    pub words: Vec<Word>,
}

impl Line {
    pub fn text(&self) -> String {
        self.spans.iter().map(|(t, _)| t.as_str()).collect()
    }

    fn all(&self, test: fn(&Style) -> bool) -> bool {
        self.spans
            .iter()
            .filter(|(t, _)| !t.trim().is_empty())
            .all(|(_, s)| test(s))
    }

    fn center(&self) -> f32 {
        (self.left + self.right) / 2.0
    }
}

/// Figura ou recorte posicionado na página.
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub top: f32,
    pub bottom: f32,
    pub block: Block,
}

fn picture(image: EncodedImage) -> Block {
    Block::Image {
        image,
        alt: String::new(),
    }
}

/// Conteúdo extraído de uma página.
#[derive(Debug, Clone, Default)]
pub(crate) struct PageContent {
    pub height: f32,
    pub lines: Vec<Line>,
    pub images: Vec<Placed>,
    /// Foto de página com OCR: os tamanhos de letra são só estimativas.
    pub scanned: bool,
    /// Ilustração de página inteira.
    pub picture: Option<EncodedImage>,
}

// ------------------------------------------------------------------------------------------------
// Montagem de linhas
// ------------------------------------------------------------------------------------------------

#[derive(Default)]
struct LineBuilder {
    line: Line,
    sizes: Vec<(f32, usize)>,
    new_word: bool,
}

impl LineBuilder {
    fn is_empty(&self) -> bool {
        self.line.chars == 0
    }

    /// O caractere continua a linha atual: sobreposição vertical e sem voltar muito para a esquerda.
    fn continues(&self, left: f32, bottom: f32, top: f32, size: f32) -> bool {
        let l = &self.line;
        let overlap = top.min(l.top) - bottom.max(l.bottom);
        let smaller = (top - bottom).min(l.top - l.bottom).max(0.1);
        overlap >= smaller * 0.4 && left > l.right - size * 2.0
    }

    fn push_char(&mut self, c: char, style: Style, rect: [f32; 4], size: f32) {
        let [left, bottom, right, top] = rect;
        let l = &mut self.line;
        if l.chars == 0 {
            (l.left, l.bottom, l.right, l.top) = (left, bottom, right, top);
        } else {
            l.left = l.left.min(left);
            l.bottom = l.bottom.min(bottom);
            l.right = l.right.max(right);
            l.top = l.top.max(top);
        }
        match l.spans.last_mut() {
            Some((text, s)) if *s == style => text.push(c),
            _ => l.spans.push((c.to_string(), style)),
        }
        l.chars += 1;
        match l.words.last_mut() {
            Some(w) if !self.new_word => {
                (w.left, w.right) = (w.left.min(left), w.right.max(right));
                w.chars += 1;
            }
            _ => l.words.push(Word {
                left,
                right,
                chars: 1,
            }),
        }
        self.new_word = false;
        match self
            .sizes
            .iter_mut()
            .find(|(s, _)| (*s - size).abs() < 0.05)
        {
            Some((_, n)) => *n += 1,
            None => self.sizes.push((size, 1)),
        }
    }

    fn push_space(&mut self) {
        self.new_word = true;
        if let Some((text, _)) = self.line.spans.last_mut()
            && !text.ends_with(' ')
        {
            text.push(' ');
        }
    }

    fn finish(&mut self) -> Option<Line> {
        let mut line = std::mem::take(&mut self.line);
        let sizes = std::mem::take(&mut self.sizes);
        if line.chars == 0 {
            return None;
        }
        if let Some((text, _)) = line.spans.last_mut() {
            let trimmed = text.trim_end().len();
            text.truncate(trimmed);
        }
        line.spans.retain(|(t, _)| !t.is_empty());
        line.size = sizes
            .iter()
            .max_by_key(|(_, n)| *n)
            .map_or(0.0, |(s, _)| *s);
        Some(line)
    }
}

// ------------------------------------------------------------------------------------------------
// Análise
// ------------------------------------------------------------------------------------------------

/// Tamanho do corpo do texto: o mais usado, contado por caractere.
fn body_size(pages: &[PageContent]) -> f32 {
    let mut hist: HashMap<i32, usize> = HashMap::new();
    for line in pages.iter().flat_map(|p| &p.lines) {
        *hist.entry((line.size * 2.0).round() as i32).or_default() += line.chars;
    }
    hist.into_iter()
        .max_by_key(|&(size, n)| (n, -size))
        .map_or(10.0, |(s, _)| s as f32 / 2.0)
        .max(1.0)
}

/// Texto normalizado para comparar cabeçalhos e rodapés: números viram `#`.
fn running_key(text: &str) -> String {
    let mut out = String::new();
    let mut last_digit = false;
    for c in text.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_digit() {
            if !last_digit {
                out.push('#');
            }
            last_digit = true;
        } else {
            last_digit = false;
            if !(c.is_whitespace() && out.ends_with(' ')) {
                out.push(if c.is_whitespace() { ' ' } else { c });
            }
        }
    }
    out
}

/// Número de página isolado (arábico ou romano, com enfeites como "– 3 –" ou "página 3").
fn is_page_number(key: &str) -> bool {
    let core: String = key
        .replace("página", "")
        .replace("pagina", "")
        .replace("page", "")
        .replace("pág.", "")
        .replace("p.", "")
        .replace(" de ", "/")
        .replace(" of ", "/")
        .chars()
        .filter(|c| !c.is_whitespace() && !"-–—|·•.()[]".contains(*c))
        .collect();
    !core.is_empty()
        && (core.chars().all(|c| c == '#' || c == '/')
            || (core.len() <= 7 && core.chars().all(|c| "ivxlcdm".contains(c))))
}

/// Remove cabeçalhos, rodapés repetidos e números de página das margens superior e inferior.
fn drop_running_lines(pages: &mut [PageContent]) {
    let pages_total = pages.len();
    // Número de capítulo grande no alto da página ("IV") não é número de página.
    let big = body_size(pages) * 1.15;
    const BAND: f32 = 0.09;
    let in_band = |line: &Line, height: f32| {
        line.bottom >= height * (1.0 - BAND) || line.top <= height * BAND
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for page in pages.iter() {
        let mut seen = Vec::new();
        for line in page.lines.iter().filter(|l| in_band(l, page.height)) {
            let key = running_key(&line.text());
            if !seen.contains(&key) {
                *counts.entry(key.clone()).or_default() += 1;
                seen.push(key);
            }
        }
    }
    let threshold = (pages.len() as f32 * 0.15).ceil().max(3.0) as usize;
    // Cabeçalhos que mudam com a seção: não se repetem, mas ficam isolados sempre na mesma altura.
    let slot = |l: &Line, height: f32| ((l.top + l.bottom) / 2.0 / height * 100.0).round() as i32;
    let alone = |l: &Line, page: &PageContent| {
        l.chars <= 80
            && page.lines.iter().all(|o| {
                let gap = (l.bottom - o.top).max(o.bottom - l.top);
                slot(o, page.height) == slot(l, page.height) || gap > l.size
            })
    };
    let mut slots: HashMap<i32, usize> = HashMap::new();
    for page in pages.iter() {
        let mut seen: Vec<i32> = page
            .lines
            .iter()
            .filter(|l| in_band(l, page.height) && alone(l, page))
            .map(|l| slot(l, page.height))
            .collect();
        seen.dedup();
        for s in seen {
            *slots.entry(s).or_default() += 1;
        }
    }
    let common = |s: i32| {
        let near: usize = (s - 1..=s + 1).filter_map(|k| slots.get(&k)).sum();
        pages_total >= 8 && near * 10 >= pages_total * 4
    };
    for page in pages.iter_mut() {
        let height = page.height;
        let running: Vec<bool> = page
            .lines
            .iter()
            .map(|line| {
                if !in_band(line, height) || line.chars > 120 {
                    return false;
                }
                let key = running_key(&line.text());
                (is_page_number(&key) && line.size <= big)
                    || counts.get(&key).is_some_and(|&n| n >= threshold)
                    || (alone(line, page) && common(slot(line, height)))
            })
            .collect();
        let mut running = running.into_iter();
        page.lines.retain(|_| !running.next().unwrap_or(false));
    }
}

/// O tamanho de letra do OCR oscila uns 15% na mesma linha de texto. Reduz a poucas faixas, para
/// que só diferenças reais criem títulos e parágrafos.
fn normalize_scanned(pages: &mut [PageContent], body: f32) {
    for page in pages.iter_mut().filter(|p| p.scanned) {
        for line in &mut page.lines {
            let ratio = line.size / body;
            let text = line.text();
            let letters = text.chars().filter(|c| c.is_alphabetic()).count();
            let title = letters >= 3 && letters * 10 >= line.chars * 6;
            line.size = body
                * if ratio >= 1.75 && title {
                    2.0
                } else if ratio >= 1.36 && title {
                    1.5
                } else if ratio >= 1.22 && title && line.all(|s| s.bold) {
                    1.25
                } else if ratio < 0.78 {
                    0.75
                } else {
                    1.0
                };
            // Letra solta enorme: capitular ou número de capítulo mal lido.
            if ratio >= 1.75 && line.chars < 3 {
                line.chars = 0;
            }
        }
        page.lines.retain(|l| l.chars > 0);
    }
}

/// Distância típica entre linhas do corpo, relativa ao tamanho da fonte.
fn line_pitch(pages: &[PageContent], body: f32) -> f32 {
    let mut ratios = Vec::new();
    for page in pages {
        for pair in page.lines.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if (a.size - body).abs() > body * 0.05 || (b.size - body).abs() > body * 0.05 {
                continue;
            }
            let r = (a.bottom - b.bottom) / body;
            if (0.8..3.0).contains(&r) {
                ratios.push(r);
            }
        }
    }
    if ratios.is_empty() {
        return 1.25;
    }
    ratios.sort_by(f32::total_cmp);
    ratios[ratios.len() / 2]
}

/// Coluna de texto da página (esquerda, direita), pelas linhas do corpo.
fn column(lines: &[Line], body: f32) -> Option<(f32, f32)> {
    let body_lines: Vec<&Line> = lines
        .iter()
        .filter(|l| (l.size - body).abs() <= body * 0.1 && l.chars >= 15)
        .collect();
    if body_lines.is_empty() {
        return None;
    }
    let mut lefts: Vec<f32> = body_lines.iter().map(|l| l.left).collect();
    let mut rights: Vec<f32> = body_lines.iter().map(|l| l.right).collect();
    lefts.sort_by(f32::total_cmp);
    rights.sort_by(f32::total_cmp);
    let left = lefts[lefts.len() / 10];
    let right = rights[rights.len() - 1 - rights.len() / 10];
    Some((left, right.max(left + 1.0)))
}

/// Coluna típica do livro, para páginas sem corpo de texto (folha de rosto, abertura de parte).
fn typical_column(pages: &[PageContent], body: f32) -> Option<(f32, f32)> {
    let mut all: Vec<(f32, f32)> = pages
        .iter()
        .filter_map(|p| column(&p.lines, body))
        .collect();
    all.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    all.get(all.len() / 2).copied()
}

/// Limites das próprias linhas, quando não há outra referência.
fn extent(lines: &[Line]) -> (f32, f32) {
    let left = lines.iter().map(|l| l.left).fold(f32::INFINITY, f32::min);
    let right = lines.iter().map(|l| l.right).fold(0.0, f32::max);
    if left.is_finite() {
        (left, right.max(left + 1.0))
    } else {
        (0.0, 1.0)
    }
}

/// A quebra entre duas linhas de um título foi escolhida pelo autor ("Capítulo 1" / "O sino"), e
/// não pela largura: a primeira palavra da linha seguinte ainda cabia.
fn deliberate_break(prev: &Line, next: &Line, col: (f32, f32)) -> bool {
    let word = next
        .text()
        .split_whitespace()
        .next()
        .map_or(0, |w| w.chars().count());
    let per_char = (next.right - next.left) / next.chars.max(1) as f32;
    (prev.right - prev.left) + per_char * (word as f32 + 1.0) < (col.1 - col.0) * 0.97
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end()
        .chars()
        .last()
        .is_some_and(|c| ".!?:;…\"”»)]'’".contains(c))
}

fn starts_lowercase(text: &str) -> bool {
    text.trim_start()
        .chars()
        .next()
        .is_some_and(char::is_lowercase)
}

fn starts_list_item(text: &str) -> bool {
    let t = text.trim_start();
    if t.starts_with(['•', '◦', '▪', '■', '●', '–', '—', '*'])
        || ["+ ", "« ", "» ", "- "].iter().any(|p| t.starts_with(p))
    {
        return true;
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && digits <= 3 && t[digits..].starts_with([')', '.']) && t[digits..].len() > 1
}

/// A linha `next` começa um parágrafo novo depois de `prev`.
fn breaks_paragraph(
    prev: &Line,
    next: &Line,
    body: f32,
    pitch: f32,
    col: (f32, f32),
    scanned: bool,
) -> bool {
    // Na foto o negrito é medido por linha inteira: a mudança separa parágrafos.
    if scanned && prev.all(|s| s.bold) != next.all(|s| s.bold) {
        return true;
    }
    let size = prev.size.max(next.size).max(1.0);
    if (prev.size - next.size).abs() > prev.size.min(next.size) * 0.08 {
        return true;
    }
    // Linha acima da anterior: coluna nova ou ordem fora do fluxo.
    if next.top > prev.top + size * 0.5 {
        return true;
    }
    let gap = (prev.bottom - next.bottom) / size;
    // Código: as linhas ficam juntas, com qualquer recuo; linhas em branco cabem no bloco.
    match (prev.all(|s| s.mono), next.all(|s| s.mono)) {
        (true, true) => return gap > pitch * 3.2,
        (false, false) => {}
        _ => return true,
    }
    let typical = if (prev.size - body).abs() <= body * 0.05 {
        pitch
    } else {
        pitch.max(1.15)
    };
    if gap > typical * 1.35 {
        return true;
    }
    let flush = |l: &Line| l.left <= col.0 + size * 0.5;
    if flush(prev) && next.left > col.0 + size * 0.8 && next.left < col.0 + size * 6.0 {
        return true;
    }
    if starts_list_item(&next.text()) {
        return true;
    }
    // Linha anterior curta terminada em pontuação: fim de parágrafo sem recuo.
    prev.right < col.1 - size * 4.0 && ends_sentence(&prev.text()) && flush(next)
}

fn detect_align(lines: &[Line], col: (f32, f32), body: f32) -> Option<Align> {
    let size = lines.iter().map(|l| l.size).fold(1.0, f32::max);
    let width = col.1 - col.0;
    let center = (col.0 + col.1) / 2.0;
    let tol = size * 0.8;
    // Título largo tem pouca folga dos lados; no corpo, exigir mais evita confundir com recuo.
    let slack = if size > body * 1.15 { 0.5 } else { 2.0 };
    let indented = lines.iter().any(|l| l.left - col.0 > size * slack);
    if indented
        && lines
            .iter()
            .all(|l| (l.center() - center).abs() < tol.max(width * 0.02))
    {
        return Some(Align::Center);
    }
    if lines.iter().all(|l| (col.1 - l.right).abs() < tol) && lines[0].left - col.0 > width * 0.3 {
        return Some(Align::Right);
    }
    let n = lines.len();
    if n >= 2 {
        let full = &lines[..n - 1];
        if full.iter().all(|l| (col.1 - l.right).abs() < tol) {
            return Some(Align::Justify);
        }
        if n >= 3 && full.iter().filter(|l| col.1 - l.right > tol * 2.0).count() * 2 >= full.len() {
            return Some(Align::Left);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Body,
    /// Título pelo tamanho da fonte.
    Sized(f32),
    /// Linha isolada em negrito, no tamanho do corpo.
    Bold,
    /// Código-fonte: linhas mantidas.
    Code,
}

#[derive(Debug, Clone)]
struct Para {
    lines: Vec<Line>,
    page: usize,
    kind: Kind,
    align: Option<Align>,
}

impl Para {
    fn size(&self) -> f32 {
        let mut best = (0.0, 0usize);
        for line in &self.lines {
            let n: usize = self
                .lines
                .iter()
                .filter(|l| (l.size - line.size).abs() < 0.05)
                .map(|l| l.chars)
                .sum();
            if n > best.1 {
                best = (line.size, n);
            }
        }
        best.0
    }

    fn text(&self) -> String {
        spans_text(&join_lines(&self.lines))
    }
}

fn spans_text(spans: &[(String, Style)]) -> String {
    spans.iter().map(|(t, _)| t.as_str()).collect()
}

fn push_span(out: &mut Vec<(String, Style)>, text: &str, style: Style) {
    match out.last_mut() {
        Some((t, s)) if *s == style => t.push_str(text),
        _ => out.push((text.to_string(), style)),
    }
}

/// Junta as linhas de um parágrafo, desfazendo a hifenização do fim das linhas.
fn join_lines(lines: &[Line]) -> Vec<(String, Style)> {
    let mut out: Vec<(String, Style)> = Vec::new();
    for line in lines {
        if let Some((last, style)) = out.last_mut() {
            let next = line.text();
            let soft = last.ends_with('\u{AD}');
            let hard = last.ends_with('-') && !last.ends_with("--");
            let before_hyphen = last.trim_end_matches(['\u{AD}', '-']);
            let word_break = before_hyphen
                .chars()
                .last()
                .is_some_and(char::is_alphabetic)
                && starts_lowercase(&next);
            if line.hard_break {
                let style = *style;
                push_span(&mut out, "\n", style);
            } else if soft || (hard && word_break) {
                last.pop();
            } else if !last.ends_with(' ') && !hard {
                let style = *style;
                push_span(&mut out, " ", style);
            }
        }
        for (text, style) in &line.spans {
            push_span(&mut out, text, *style);
        }
    }
    for (text, _) in &mut out {
        if text.contains('\u{AD}') {
            *text = text.replace('\u{AD}', "");
        }
    }
    out.retain(|(t, _)| !t.is_empty());
    out
}

/// Linhas de código com o recuo em espaços.
fn code_text(lines: &[Line]) -> Vec<(String, Style)> {
    let left = lines.iter().map(|l| l.left).fold(f32::MAX, f32::min);
    let widths = lines
        .iter()
        .map(|l| (l.right - l.left) / l.text().chars().count().max(1) as f32);
    let char_width = widths.fold(0.0, f32::max).max(1.0);
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let style = line.spans.first().map(|s| s.1).unwrap_or_default();
        let indent = ((line.left - left) / char_width).round() as usize;
        let start = format!(
            "{}{}",
            if i > 0 { "\n" } else { "" },
            " ".repeat(indent.min(24))
        );
        push_span(&mut out, &start, style);
        for (text, style) in &line.spans {
            push_span(&mut out, text, *style);
        }
    }
    out
}

fn classify(para: &Para, body: f32, scanned: bool) -> Kind {
    if para.lines.iter().all(|l| l.all(|s| s.mono)) && para.size() < body * 1.3 {
        return Kind::Code;
    }
    let size = para.size();
    let chars: usize = para.lines.iter().map(|l| l.chars).sum();
    let text = para.text();
    if !text.chars().any(char::is_alphanumeric) {
        return Kind::Body;
    }
    if size >= body * 1.15 && chars <= 300 && para.lines.len() <= 5 {
        return Kind::Sized(size);
    }
    let all_bold = para
        .lines
        .iter()
        .flat_map(|l| &l.spans)
        .filter(|(t, _)| !t.trim().is_empty())
        .all(|(_, s)| s.bold);
    if all_bold
        && !scanned
        && para.lines.len() == 1
        && chars <= 100
        && (size - body).abs() <= body * 0.08
        && !text.trim_end().ends_with(['.', ',', ';'])
        && text.chars().any(char::is_alphabetic)
    {
        return Kind::Bold;
    }
    Kind::Body
}

fn paragraphs(
    page_index: usize,
    lines: Vec<Line>,
    body: f32,
    pitch: f32,
    typical: Option<(f32, f32)>,
    scanned: bool,
) -> Vec<Para> {
    let col = column(&lines, body)
        .or(typical)
        .unwrap_or_else(|| extent(&lines));
    let mut groups: Vec<Vec<Line>> = Vec::new();
    for line in lines {
        let joins = groups
            .last()
            .and_then(|g| g.last())
            .is_some_and(|prev| !breaks_paragraph(prev, &line, body, pitch, col, scanned));
        match groups.last_mut() {
            Some(g) if joins => g.push(line),
            _ => groups.push(vec![line]),
        }
    }
    groups
        .into_iter()
        .map(|lines| {
            let align = detect_align(&lines, col, body);
            let mut p = Para {
                lines,
                page: page_index,
                kind: Kind::Body,
                align,
            };
            p.kind = classify(&p, body, scanned);
            if matches!(p.kind, Kind::Sized(_) | Kind::Bold) {
                for i in 1..p.lines.len() {
                    p.lines[i].hard_break = deliberate_break(&p.lines[i - 1], &p.lines[i], col);
                }
            }
            p
        })
        .collect()
}

enum Item {
    Para(Para),
    Other(Block),
}

/// Texto normalizado para comparar títulos com marcadores.
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Monta o documento a partir do conteúdo das páginas.
pub(crate) fn assemble(
    mut pages: Vec<PageContent>,
    metadata: Metadata,
    bookmarks: &[Chapter],
) -> FlowDocument {
    // Pistas de capítulo lidas antes de os cabeçalhos corridos serem descartados. Os marcadores do
    // PDF, quando existem, valem mais que os cabeçalhos.
    let toc = chapters::find_toc(&pages);
    let guides: Vec<Chapter> = if bookmarks.is_empty() {
        chapters::running_chapters(&pages)
    } else {
        bookmarks.to_vec()
    };
    drop_running_lines(&mut pages);
    let body = body_size(&pages);
    normalize_scanned(&mut pages, body);
    let cover = pages.first_mut().and_then(|p| p.picture.take());
    let pitch = line_pitch(&pages, body);
    let typical = typical_column(&pages, body);

    // Itens na ordem de leitura; parágrafos que continuam na página seguinte são unidos.
    let mut items: Vec<Item> = Vec::new();
    let mut page_starts: Vec<usize> = Vec::with_capacity(pages.len());
    for (index, page) in pages.into_iter().enumerate() {
        let paras = paragraphs(index, page.lines, body, pitch, typical, page.scanned);
        let mut page_items: Vec<Item> = paras.into_iter().map(Item::Para).collect();
        let mut images = page.images;
        images.sort_by(|a, b| b.top.total_cmp(&a.top));
        for image in images.into_iter().rev() {
            let center = (image.top + image.bottom) / 2.0;
            let at = page_items
                .iter()
                .position(|it| match it {
                    Item::Para(p) => p.lines[0].top < center,
                    Item::Other(_) => false,
                })
                .unwrap_or(page_items.len());
            page_items.insert(at, Item::Other(image.block));
        }
        page_items.extend(page.picture.map(|p| Item::Other(picture(p))));
        page_starts.push(items.len());
        let marked_page = guides.iter().any(|c| c.start_page == index);
        let mut rest = page_items.into_iter();
        if let Some(first) = rest.next() {
            match (items.last_mut(), first) {
                (Some(Item::Para(prev)), Item::Para(next))
                    if !marked_page
                        && prev.kind == Kind::Body
                        && next.kind == Kind::Body
                        && (prev.size() - next.size()).abs() <= prev.size() * 0.05
                        && !ends_sentence(&prev.text())
                        && (starts_lowercase(&next.text())
                            || prev.text().ends_with(['-', '\u{AD}'])) =>
                {
                    prev.lines.extend(next.lines);
                }
                (_, first) => items.push(first),
            }
        }
        items.extend(rest);
    }

    // Níveis de título pela ordem dos tamanhos (5% de tolerância).
    let mut sizes: Vec<f32> = items
        .iter()
        .filter_map(|it| match it {
            Item::Para(Para {
                kind: Kind::Sized(s),
                ..
            }) => Some(*s),
            _ => None,
        })
        .collect();
    sizes.sort_by(|a, b| b.total_cmp(a));
    let mut levels: Vec<f32> = Vec::new();
    for s in sizes {
        if levels.last().is_none_or(|&l| s < l * 0.95) {
            levels.push(s);
        }
    }
    let level_of = |kind: Kind| -> Option<u8> {
        match kind {
            Kind::Body | Kind::Code => None,
            Kind::Sized(s) => {
                let i = levels
                    .iter()
                    .position(|&l| s >= l * 0.95)
                    .unwrap_or(levels.len());
                Some((i + 1).min(5) as u8)
            }
            Kind::Bold => Some((levels.len() + 1).min(6) as u8),
        }
    };
    let mut level_counts = [0usize; 7];
    for it in &items {
        if let Item::Para(p) = it
            && let Some(l) = level_of(p.kind)
        {
            level_counts[usize::from(l)] += 1;
        }
    }
    // Títulos que aparecem uma ou duas vezes no topo (nome do livro, autor, epígrafe) não são
    // capítulos: os capítulos são o primeiro nível que se repete.
    // Sem tamanho que se repita, linhas isoladas em negrito que se repetem são os capítulos.
    let bold_level = (levels.len() + 1).min(6);
    let chapter_level = match (1..=levels.len().min(5)).find(|&l| level_counts[l] >= 3) {
        Some(l) => l as u8,
        None if levels.len() <= 1 && level_counts[bold_level] >= 3 => bold_level as u8,
        None if level_counts[1] <= 2 && levels.len() >= 2 => 2,
        None => 1,
    };
    let marks: Vec<(usize, String)> = guides
        .iter()
        .map(|c| (c.start_page, norm(&c.title)))
        .collect();
    let mark_of = |p: &Para| -> Option<usize> {
        let text = norm(&p.text());
        if text.is_empty() {
            return None;
        }
        marks.iter().position(|(page, t)| {
            !t.is_empty()
                && page.abs_diff(p.page) <= 1
                && (t.contains(&text)
                    || text.contains(t)
                    || chapters::same_title(&chapters::key(t), &chapters::key(&text)))
        })
    };
    let marked = |p: &Para| mark_of(p).is_some();
    // O sumário do PDF costuma listar também as seções: só o nível mais alto que aparece nele vira
    // capítulo.
    let marked_level = items
        .iter()
        .filter_map(|it| match it {
            Item::Para(p) if marked(p) => level_of(p.kind),
            _ => None,
        })
        .min()
        .unwrap_or(0);

    // Sumário impresso: os títulos (pelo tamanho) com o nome de uma entrada são os capítulos
    // confirmados. Vale com duas entradas encontradas ou mais.
    let toc_hit = |p: &Para| -> Option<usize> {
        let toc = toc.as_ref()?;
        if p.page <= toc.page || level_of(p.kind).is_none() {
            return None;
        }
        toc.find(&p.text())
    };
    let hits: Vec<(usize, usize, u8)> = items
        .iter()
        .filter_map(|it| match it {
            Item::Para(p) => Some((toc_hit(p)?, p.page, level_of(p.kind)?)),
            Item::Other(_) => None,
        })
        .collect();
    let mut hit_entries: Vec<usize> = hits.iter().map(|h| h.0).collect();
    hit_entries.sort_unstable();
    hit_entries.dedup();
    // Nível dos capítulos no sumário: o que mais tem entradas encontradas.
    let toc_level = (hit_entries.len() >= 2)
        .then(|| {
            (1..=6u8).max_by_key(|&l| {
                (
                    hits.iter().filter(|h| h.2 == l).count(),
                    std::cmp::Reverse(l),
                )
            })
        })
        .flatten();
    // Entradas sem título encontrado abrem capítulo na página indicada, corrigida pela diferença
    // entre a numeração impressa e a do arquivo.
    let mut opens: Vec<Chapter> = guides.clone();
    if let (Some(toc), Some(_)) = (&toc, toc_level) {
        let mut shifts: Vec<i64> = hits
            .iter()
            .filter_map(|&(e, page, _)| Some(page as i64 - toc.entries[e].printed? as i64))
            .collect();
        shifts.sort_unstable();
        if let Some(&shift) = shifts.get(shifts.len() / 2) {
            for (i, e) in toc.entries.iter().enumerate() {
                let Some(printed) = e.printed else { continue };
                let page = printed as i64 + shift;
                if !hit_entries.contains(&i)
                    && page > toc.page as i64
                    && page < page_starts.len() as i64
                {
                    opens.push(Chapter {
                        title: e.title.clone(),
                        start_page: page as usize,
                    });
                }
            }
        }
    }
    // O sumário confirma o estilo dos capítulos: todos os títulos desse nível são capítulos, mesmo
    // os que não batem com uma entrada (OCR, grafia diferente); acima dele, só os que batem.
    let is_chapter = |p: &Para, level: u8| match toc_level {
        Some(tl) => {
            level == tl
                || (level < tl && toc_hit(p).is_some())
                || (level <= marked_level && marked(p))
        }
        None => level <= chapter_level || (level <= marked_level && marked(p)),
    };
    // Pistas já cobertas por um título perto da página não abrem outro capítulo.
    let mut covered = vec![false; guides.len()];
    for it in &items {
        if let Item::Para(p) = it
            && level_of(p.kind).is_some()
            && let Some(i) = mark_of(p)
        {
            covered[i] = true;
        }
    }
    let opens: Vec<Chapter> = opens
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !covered.get(*i).copied().unwrap_or(false))
        .map(|(_, c)| c)
        .collect();

    let mut doc = FlowDocument {
        metadata,
        cover,
        ..Default::default()
    };
    let mut page_has_heading = vec![false; page_starts.len()];
    for it in &items {
        if let Item::Para(p) = it
            && level_of(p.kind).is_some()
            && let Some(flag) = page_has_heading.get_mut(p.page)
        {
            *flag = true;
        }
    }
    let mut next_page = 0;
    for (i, it) in items.into_iter().enumerate() {
        // Marcador numa página sem título: o capítulo começa ali mesmo assim.
        while next_page < page_starts.len() && page_starts[next_page] <= i {
            if !page_has_heading[next_page] {
                for c in opens.iter().filter(|c| c.start_page == next_page) {
                    doc.blocks.push(Block::Text(TextBlock {
                        heading: Some(1),
                        chapter: true,
                        code: false,
                        align: None,
                        spans: vec![Span {
                            text: c.title.clone(),
                            bold: true,
                            ..Default::default()
                        }],
                    }));
                }
            }
            next_page += 1;
        }
        match it {
            Item::Other(block) => doc.blocks.push(block),
            Item::Para(p) => {
                let code = p.kind == Kind::Code;
                let joined = if code {
                    code_text(&p.lines)
                } else {
                    join_lines(&p.lines)
                };
                let spans: Vec<Span> = joined
                    .into_iter()
                    .map(|(text, s)| Span {
                        text,
                        bold: s.bold,
                        italic: s.italic,
                        mono: s.mono,
                    })
                    .collect();
                if spans.iter().all(|s| s.text.trim().is_empty()) {
                    continue;
                }
                let heading = level_of(p.kind);
                let chapter = heading.is_some_and(|l| is_chapter(&p, l));
                doc.blocks.push(Block::Text(TextBlock {
                    heading,
                    chapter,
                    code,
                    align: p.align,
                    spans,
                }));
            }
        }
    }
    doc
}

// ------------------------------------------------------------------------------------------------
// Leitura pelo PDFium
// ------------------------------------------------------------------------------------------------

fn pdf_err(e: PdfiumError) -> CoreError {
    CoreError::Pdf(e.to_string())
}

fn weight_value(w: PdfFontWeight) -> u32 {
    match w {
        PdfFontWeight::Weight100 => 100,
        PdfFontWeight::Weight200 => 200,
        PdfFontWeight::Weight300 => 300,
        PdfFontWeight::Weight400Normal => 400,
        PdfFontWeight::Weight500 => 500,
        PdfFontWeight::Weight600 => 600,
        PdfFontWeight::Weight700Bold => 700,
        PdfFontWeight::Weight800 => 800,
        PdfFontWeight::Weight900 => 900,
        PdfFontWeight::Custom(v) => v,
    }
}

/// Estilos já vistos, por nome da fonte no PDF. A fonte em si não é preservada: o texto usa a que
/// o usuário escolher.
#[derive(Default)]
struct FontTable(HashMap<String, Style>);

impl FontTable {
    fn style(&mut self, ch: &PdfPageTextChar) -> Style {
        let name = ch.font_name();
        if let Some(style) = self.0.get(&name) {
            return *style;
        }
        let lower = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|k| lower.contains(k));
        let style = Style {
            bold: ch.font_weight().map(weight_value).is_some_and(|w| w >= 600)
                || has(&["bold", "black", "heavy", "semibold", "demi"]),
            italic: ch.font_is_italic() || has(&["italic", "oblique"]),
            // A fonte do OCR (`GlyphLessFont`) se declara de largura fixa, mas não é código.
            mono: !lower.contains("glyphless")
                && (ch.font_is_fixed_pitch() || has(&["mono", "courier", "consol"])),
        };
        self.0.insert(name, style);
        style
    }
}

pub(crate) fn encode_gray(img: &GrayImage) -> Option<EncodedImage> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(EncodedImage {
        bytes: out.into_inner(),
        mime: "image/png".into(),
    })
}

/// Pontos → pixels ao recortar figuras (216 ppi, próximo da tela do X4).
const FIGURE_SCALE: f32 = 3.0;
/// Maior lado da página renderizada para recortar figuras.
const MAX_PAGE_SIDE: f32 = 3000.0;
/// Imagens e desenhos menores que isso (em pontos) são enfeites.
const MIN_FIGURE: f32 = 16.0;

/// Retângulo na página: esquerda, base, direita, topo.
pub(crate) type Rect = [f32; 4];

pub(crate) fn area(r: Rect) -> f32 {
    (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0)
}

pub(crate) fn union(a: Rect, b: Rect) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// Une pedaços que se tocam ou se sobrepõem: muitos programas gravam uma figura em tiras ou em
/// mosaico, às vezes com outras imagens por cima. O recorte sai da página renderizada, então a
/// união mostra a figura inteira.
fn merge_tiles(rects: Vec<Rect>) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::new();
    for r in rects {
        let mut merged = r;
        loop {
            let before = out.len();
            out.retain(|&o| {
                let joins = near(o, merged, 1.0);
                if joins {
                    merged = union(o, merged);
                }
                !joins
            });
            if out.len() == before {
                break;
            }
        }
        out.push(merged);
    }
    out
}

/// Fração de tinta, fora das linhas de texto, que separa uma ilustração com texto por cima (livro
/// infantil) de um papel ou moldura de fundo.
const ILLUSTRATION_INK: f32 = 0.12;

/// Parte da ilustração sem o texto sobreposto: a maior faixa acima ou abaixo dele, se tiver ao
/// menos 45% da altura. Senão, a ilustração inteira.
fn clear_of_text(r: Rect, lines: &[Line]) -> Rect {
    let over: Vec<&Line> = lines.iter().filter(|l| inside(l, r)).collect();
    let Some(low) = over
        .iter()
        .map(|l| l.bottom - l.size * 0.5)
        .min_by(f32::total_cmp)
    else {
        return r;
    };
    let high = over
        .iter()
        .map(|l| l.top + l.size * 0.5)
        .fold(low, f32::max);
    let (above, below) = (r[3] - high, low - r[1]);
    if above.max(below) < (r[3] - r[1]) * 0.45 {
        r
    } else if above >= below {
        [r[0], high, r[2], r[3]]
    } else {
        [r[0], r[1], r[2], low]
    }
}

/// Leva um retângulo do espaço de um formulário (XObject) para o da página.
fn transform(r: Rect, m: &PdfMatrix) -> Rect {
    let point = |x: f32, y: f32| [m.a() * x + m.c() * y + m.e(), m.b() * x + m.d() * y + m.f()];
    let corners = [
        point(r[0], r[1]),
        point(r[2], r[1]),
        point(r[0], r[3]),
        point(r[2], r[3]),
    ];
    corners
        .iter()
        .map(|&[x, y]| [x, y, x, y])
        .reduce(union)
        .unwrap_or(r)
}

#[derive(Default)]
struct Graphics {
    images: Vec<Rect>,
    paths: Vec<Rect>,
}

/// Distância, em pontos, até a qual traços pertencem ao mesmo desenho.
const DRAWING_GAP: f32 = 12.0;
/// Texto demais dentro da área: é uma caixa ou tabela com texto, que continua como texto.
const DRAWING_MAX_CHARS: usize = 400;

fn near(a: Rect, b: Rect, gap: f32) -> bool {
    a[0] <= b[2] + gap && b[0] <= a[2] + gap && a[1] <= b[3] + gap && b[1] <= a[3] + gap
}

/// Áreas de desenhos vetoriais (gráficos, diagramas): grupos de traços próximos, com as legendas
/// pequenas ao redor. Fios, sublinhados e molduras isoladas ficam de fora.
fn drawings(paths: &[Rect], lines: &[Line], page_area: f32) -> Vec<Rect> {
    // Mapas e plantas têm milhares de traços: acima do limite, todos contam como um desenho só.
    let gap = if paths.len() > 3000 {
        f32::MAX / 4.0
    } else {
        DRAWING_GAP
    };
    // Cada grupo: área, número de traços e quantos têm altura (não são fios).
    let mut groups: Vec<(Rect, usize, usize)> = Vec::new();
    for &r in paths {
        let mut merged = (r, 1, usize::from(r[3] - r[1] > 5.0));
        groups.retain(|g| {
            let joins = near(g.0, merged.0, gap);
            if joins {
                merged = (union(g.0, merged.0), g.1 + merged.1, g.2 + merged.2);
            }
            !joins
        });
        groups.push(merged);
    }
    let mut sizes: Vec<f32> = lines.iter().map(|l| l.size).collect();
    sizes.sort_by(f32::total_cmp);
    let typical = sizes.get(sizes.len() / 2).copied().unwrap_or(10.0);
    groups
        .into_iter()
        .filter(|&(r, count, tall)| {
            let share = area(r) / page_area;
            let chars: usize = lines.iter().filter(|l| inside(l, r)).map(|l| l.chars).sum();
            count >= 8 && tall >= 3 && (0.02..0.75).contains(&share) && chars <= DRAWING_MAX_CHARS
        })
        .map(|(r, ..)| {
            lines
                .iter()
                .filter(|l| l.size < typical * 0.95 && l.chars <= 40)
                .map(|l| [l.left, l.bottom, l.right, l.top])
                .filter(|&l| near(l, r, 8.0))
                .fold(r, union)
        })
        .collect()
}

pub(crate) fn inside(l: &Line, r: Rect) -> bool {
    let (cx, cy) = (l.center(), (l.top + l.bottom) / 2.0);
    cx >= r[0] && cx <= r[2] && cy >= r[1] && cy <= r[3]
}

/// Localiza imagens e traços. Só lê posições: extrair a imagem do objeto pelo PDFium altera a
/// página aberta, que depois seria renderizada em branco.
fn collect_object(
    obj: &PdfPageObject,
    parents: &[PdfMatrix],
    page_w: f32,
    page_h: f32,
    out: &mut Graphics,
) {
    let Ok(bounds) = obj.bounds().map(|q| q.to_rect()) else {
        return;
    };
    let own = [
        bounds.left().value,
        bounds.bottom().value,
        bounds.right().value,
        bounds.top().value,
    ];
    let r = parents.iter().rev().fold(own, transform);
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    match obj.object_type() {
        PdfPageObjectType::Image => out.images.push(r),
        PdfPageObjectType::Path => {
            // Fundo da página inteira não é figura.
            if !(w > page_w * 0.9 && h > page_h * 0.9) {
                out.paths.push(r);
            }
        }
        PdfPageObjectType::XObjectForm if parents.len() < 3 => {
            if let Some(form) = obj.as_x_object_form_object()
                && let Ok(matrix) = obj.matrix()
            {
                let mut chain = parents.to_vec();
                chain.push(matrix);
                for child in form.iter() {
                    collect_object(&child, &chain, page_w, page_h, out);
                }
            }
        }
        _ => {}
    }
}

/// Recorta figuras da página renderizada (uma vez, na primeira figura). Assim transparência,
/// máscaras e rotação saem como no original.
struct FigureCutter<'a, 'b> {
    page: &'a PdfPage<'b>,
    config: PdfRenderConfig,
    scale: f32,
    raster: Option<Raster>,
}

impl<'a, 'b> FigureCutter<'a, 'b> {
    fn new(page: &'a PdfPage<'b>, page_w: f32, page_h: f32, scale: f32) -> Self {
        let scale = (MAX_PAGE_SIDE / page_w.max(page_h)).min(scale);
        let px = |v: f32| (v * scale).round().max(1.0) as Pixels;
        Self {
            page,
            config: PdfRenderConfig::new()
                .set_target_size(px(page_w), px(page_h))
                .render_form_data(false),
            scale,
            raster: None,
        }
    }

    fn raster(&mut self) -> Option<&Raster> {
        if self.raster.is_none() {
            let origin = self
                .page
                .points_to_pixels(PdfPoints::ZERO, PdfPoints::ZERO, &self.config)
                .ok()?;
            let bitmap = self.page.render_with_config(&self.config).ok()?;
            self.raster = Some(Raster {
                image: bitmap.as_image().ok()?.to_luma8(),
                origin: (origin.0 as f32, origin.1 as f32),
                scale: self.scale,
            });
        }
        self.raster.as_ref()
    }

    fn cut(&mut self, r: Rect) -> Option<EncodedImage> {
        self.raster()?.cut(r)
    }
}

fn collect_page(page: &PdfPage, table: &mut FontTable, first: bool) -> Result<PageContent> {
    let page_w = page.width().value.max(1.0);
    let page_h = page.height().value.max(1.0);
    let text = page.text().map_err(pdf_err)?;
    let mut lines = Vec::new();
    let mut builder = LineBuilder::default();
    let (mut letters, mut sampled, mut hidden) = (0usize, 0usize, 0usize);
    for ch in text.chars().iter() {
        let Some(mut c) = ch.unicode_char() else {
            continue;
        };
        if c == '\r' || c == '\n' {
            lines.extend(builder.finish());
            continue;
        }
        if c == '\u{2}' {
            c = '\u{AD}';
        }
        if c.is_whitespace() {
            builder.push_space();
            continue;
        }
        if c.is_control() || c == '\u{FFFE}' || c == '\u{FFFF}' {
            continue;
        }
        // Texto girado (lombadas, notas na margem) fica de fora.
        let angle = ch.angle_degrees().unwrap_or(0.0).rem_euclid(360.0);
        if angle > 3.0 && angle < 357.0 {
            continue;
        }
        let Ok(r) = ch.loose_bounds() else {
            continue;
        };
        let rect = [
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
        ];
        if rect.iter().any(|v| !v.is_finite()) || rect[3] - rect[1] < 0.3 {
            continue;
        }
        let mut size = ch.scaled_font_size().value;
        if !(size.is_finite() && size > 0.5) {
            size = rect[3] - rect[1];
        }
        if !builder.is_empty() && !builder.continues(rect[0], rect[1], rect[3], size) {
            lines.extend(builder.finish());
        }
        let style = table.style(&ch);
        // Estilo por letra é caro de consultar; a visibilidade, amostrada, basta.
        if letters.is_multiple_of(16) {
            sampled += 1;
            hidden += usize::from(matches!(
                ch.render_mode(),
                Ok(PdfPageTextRenderMode::Invisible)
            ));
        }
        letters += 1;
        builder.push_char(c, style, rect, size);
    }
    lines.extend(builder.finish());

    let mut graphics = Graphics::default();
    for obj in page.objects().iter() {
        collect_object(&obj, &[], page_w, page_h, &mut graphics);
    }
    let text_chars: usize = lines.iter().map(|l| l.chars).sum();
    let photos = merge_tiles(graphics.images);
    let whole = |r: Rect| area(r) >= page_w * page_h * 0.85;
    // Texto invisível sobre uma foto da página inteira: digitalização com OCR.
    if photos.iter().any(|&r| whole(r)) && hidden * 10 >= sampled * 8 {
        let mut cutter = FigureCutter::new(page, page_w, page_h, scan::SCALE);
        if let Some(raster) = cutter.raster() {
            let found = scan::analyse(raster, lines, [0.0, 0.0, page_w, page_h]);
            let place = |r: Rect, block| Placed {
                top: r[3],
                bottom: r[1],
                block,
            };
            let figures = found.figures.into_iter().map(|(r, i)| place(r, picture(i)));
            let code = found.code.into_iter();
            return Ok(PageContent {
                height: page_h,
                lines: found.lines,
                images: figures
                    .chain(code.map(|(r, f)| place(r, Block::Facsimile(f))))
                    .collect(),
                scanned: true,
                picture: found.picture,
            });
        }
    }
    let mut cutter = FigureCutter::new(page, page_w, page_h, FIGURE_SCALE);
    let mut images: Vec<Placed> = Vec::new();
    let mut cover = None;
    for r in photos {
        let ornament = r[2] - r[0] < MIN_FIGURE || r[3] - r[1] < MIN_FIGURE;
        if ornament {
            continue;
        }
        let mut cut = r;
        if whole(r) && text_chars >= 20 {
            // Imagem da página inteira sob o texto: papel ou moldura de fundo (descartados) ou
            // ilustração com o texto por cima, como nos livros infantis.
            let holes: Vec<Rect> = lines
                .iter()
                .filter(|l| inside(l, r))
                .map(|l| [l.left, l.bottom, l.right, l.top])
                .collect();
            if cutter
                .raster()
                .is_none_or(|ra| ra.ink(r, &holes) < ILLUSTRATION_INK)
            {
                continue;
            }
            cut = clear_of_text(r, &lines);
        }
        // Primeira página com ilustração de página inteira: é a capa, como no original.
        if first && whole(r) {
            cover = cover.or_else(|| cutter.cut([0.0, 0.0, page_w, page_h]));
            continue;
        }
        if let Some(image) = cutter.cut(cut) {
            images.push(Placed {
                top: r[3],
                bottom: r[1],
                block: picture(image),
            });
        }
    }

    for r in drawings(&graphics.paths, &lines, page_w * page_h) {
        if let Some(image) = cutter.cut(r) {
            lines.retain(|l| !inside(l, r));
            images.push(Placed {
                top: r[3],
                bottom: r[1],
                block: picture(image),
            });
        }
    }

    Ok(PageContent {
        height: page_h,
        lines,
        images,
        picture: cover,
        ..Default::default()
    })
}

/// Extrai o documento refluível. `None` quando o PDF tem pouco texto (digitalizado, quadrinhos):
/// nesse caso as páginas continuam como imagem.
pub(crate) fn extract(
    doc: &PdfDocument,
    metadata: Metadata,
    bookmarks: &[Chapter],
    cancel: &CancelToken,
) -> Result<Option<FlowDocument>> {
    // Contagem rápida: PDFs digitalizados saem daqui sem analisar página por página.
    let (mut total, mut with_text) = (0usize, 0usize);
    for page in doc.pages().iter() {
        cancel.check()?;
        total += 1;
        with_text += usize::from(page.text().map_err(pdf_err)?.len() >= 20);
    }
    if with_text * 2 < total {
        return Ok(None);
    }

    let mut table = FontTable::default();
    let mut pages = Vec::new();
    let mut text_pages = 0usize;
    for page in doc.pages().iter() {
        cancel.check()?;
        let content = collect_page(&page, &mut table, pages.is_empty())?;
        if content.lines.iter().map(|l| l.chars).sum::<usize>() >= 20 || content.scanned {
            text_pages += 1;
        }
        pages.push(content);
    }
    if pages.is_empty() || text_pages * 2 < pages.len() {
        return Ok(None);
    }
    let flow = assemble(pages, metadata, bookmarks);
    Ok(flow.has_text().then_some(flow))
}

#[cfg(test)]
#[path = "flow_test.rs"]
mod tests;
