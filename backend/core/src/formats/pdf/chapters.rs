//! Pistas de capítulo além do tamanho da letra (D-A15): o sumário impresso e os cabeçalhos
//! corridos ("32 Capítulo 3: Funções"). Funções puras sobre as linhas extraídas, antes de os
//! cabeçalhos e rodapés serem descartados.

use super::flow::{Line, PageContent};
use crate::model::Chapter;

/// Letra sem acento.
fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => c,
    }
}

/// Chave de comparação: só letras e números, sem acentos nem maiúsculas.
pub(crate) fn key(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(fold)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Palavras que abrem um sumário.
const TOC_TITLES: &[&str] = &[
    "sumario",
    "sumary",
    "summary",
    "indice",
    "contents",
    "tableofcontents",
    "conteudo",
];

/// Palavras que antecedem o número do capítulo.
const CHAPTER_WORDS: &[&str] = &["capitulo", "cap", "chapter", "parte", "part"];

fn is_leader(c: char) -> bool {
    c.is_whitespace() || ".·…_-–—".contains(c)
}

fn is_roman(s: &str) -> bool {
    !s.is_empty() && s.len() <= 6 && s.chars().all(|c| "IVXLCivxlc".contains(c))
}

/// Tira a numeração da frente ("1.", "10", "IV.", "Capítulo 3:") e diz se havia uma.
fn strip_numbering(text: &str) -> (&str, bool) {
    let word_end = |s: &str| s.find(char::is_whitespace).unwrap_or(s.len());
    let number = |s: &str, named: bool| -> Option<usize> {
        let token = &s[..word_end(s)];
        let bare = token.trim_end_matches(['.', ')', ':', '-', '–', '—']);
        let digits = bare.starts_with(|c: char| c.is_ascii_digit())
            && bare.chars().all(|c| c.is_ascii_digit() || c == '.');
        // Romano só com pontuação depois ou após "Capítulo", para não confundir com palavras.
        let roman = is_roman(bare) && (named || bare.len() < token.len());
        (!bare.is_empty() && (digits || roman)).then_some(token.len())
    };
    let text = text.trim();
    let first = &text[..word_end(text)];
    if CHAPTER_WORDS.contains(&key(first).as_str()) {
        let rest = text[first.len()..].trim_start();
        if let Some(len) = number(rest, true) {
            return (rest[len..].trim_start_matches(is_leader), true);
        }
    }
    match number(text, false) {
        Some(len) => (text[len..].trim_start_matches(is_leader), true),
        None => (text, false),
    }
}

/// Chave de um título, sem a numeração. Título que é só número ("III", "Capítulo 3") fica com o
/// número.
pub(crate) fn title_key(text: &str) -> String {
    let stripped = key(strip_numbering(text).0);
    if !stripped.is_empty() {
        return stripped;
    }
    let full = key(text);
    CHAPTER_WORDS
        .iter()
        .find_map(|w| full.strip_prefix(w).filter(|r| !r.is_empty()))
        .map_or(full.clone(), str::to_string)
}

/// Só um número, arábico ou romano ("12", "VIII").
fn is_numeral(s: &str) -> bool {
    !s.is_empty() && (s.chars().all(|c| c.is_ascii_digit()) || is_roman(s))
}

/// Entrada do sumário.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TocEntry {
    pub title: String,
    pub key: String,
    /// Número de página impresso.
    pub printed: Option<usize>,
}

/// Sumário impresso no livro.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Toc {
    /// Última página do sumário: os capítulos vêm depois dela.
    pub page: usize,
    pub entries: Vec<TocEntry>,
}

/// Linha do sumário: título com numeração na frente ou número de página no fim (com pontilhado).
fn entry(text: &str) -> Option<TocEntry> {
    let mut t = text.trim();
    let mut printed = None;
    let digits = t.len() - t.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 && digits <= 4 && digits < t.len() {
        let before = &t[..t.len() - digits];
        if before.ends_with(is_leader) {
            printed = t[before.len()..].parse().ok();
            t = before.trim_end_matches(is_leader);
        }
    }
    let (stripped, numbered) = strip_numbering(t);
    // Capítulo só com número ("III ........ 19", "Capítulo 4 .... 30"): o título é o número.
    let title = if stripped.trim().is_empty() {
        t.trim()
    } else {
        stripped.trim()
    };
    let k = title_key(title);
    let letters = title.chars().filter(|c| c.is_alphabetic()).count();
    let numeral = is_numeral(&k.to_uppercase()) && printed.is_some();
    if (printed.is_none() && !numbered) || (letters < 3 && !numeral) || title.chars().count() > 150
    {
        return None;
    }
    Some(TocEntry {
        title: title.to_string(),
        key: k,
        printed,
    })
}

/// Procura o sumário: uma linha só com "Sumário" (ou "Índice", "Contents"…) seguida de entradas.
/// Continua nas páginas seguintes enquanto a maioria das linhas for entrada.
pub(crate) fn find_toc(pages: &[PageContent]) -> Option<Toc> {
    for (i, page) in pages.iter().enumerate() {
        let Some(at) = page
            .lines
            .iter()
            .position(|l| l.chars <= 30 && TOC_TITLES.contains(&key(&l.text()).as_str()))
        else {
            continue;
        };
        let mut entries: Vec<TocEntry> = page.lines[at + 1..]
            .iter()
            .filter_map(|l| entry(&l.text()))
            .collect();
        let mut last = i;
        for (k, next) in pages.iter().enumerate().skip(i + 1).take(10) {
            let found: Vec<TocEntry> = next.lines.iter().filter_map(|l| entry(&l.text())).collect();
            if found.len() < 3 || found.len() * 2 < next.lines.len() {
                break;
            }
            entries.extend(found);
            last = k;
        }
        if entries.len() >= 3 {
            return Some(Toc {
                page: last,
                entries,
            });
        }
    }
    None
}

/// Distância de edição entre duas chaves.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(prev + usize::from(ca != cb));
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// Mesmo título, tolerando erros de OCR e trechos a mais ("Capítulo 1 — Sobre a avaliação").
pub(crate) fn same_title(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if ca.len() <= cb.len() {
        (&ca, &cb)
    } else {
        (&cb, &ca)
    };
    if short.len() < 6 {
        return false;
    }
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if l.contains(s) && short.len() * 10 >= long.len() * 6 {
        return true;
    }
    (long.len() - short.len()) * 6 <= long.len() && distance(short, long) * 6 <= long.len()
}

impl Toc {
    /// Entrada do sumário com este título.
    pub fn find(&self, text: &str) -> Option<usize> {
        let k = title_key(text);
        if k.is_empty() {
            return None;
        }
        self.entries.iter().position(|e| same_title(&e.key, &k))
    }
}

/// Cabeçalho corrido com capítulo: número e título ("32 Capítulo 3: Funções" → "3", "Funções").
fn running_chapter(text: &str) -> Option<(String, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let at = words
        .iter()
        .position(|w| matches!(key(w).as_str(), "capitulo" | "chapter"))?;
    let number = words
        .get(at + 1)?
        .trim_end_matches([':', '.', '-', '–', '—']);
    if !(number.chars().all(|c| c.is_ascii_digit()) || is_roman(number)) || number.is_empty() {
        return None;
    }
    let mut rest: Vec<&str> = words[at + 2..].to_vec();
    if rest
        .last()
        .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()))
    {
        rest.pop();
    }
    let title = rest.join(" ");
    let title = title.trim_start_matches(is_leader).trim();
    let letters = title.chars().filter(|c| c.is_alphabetic()).count();
    (letters >= 3 && title.chars().count() <= 80).then(|| (key(number), title.to_string()))
}

/// Faixa das margens onde ficam cabeçalhos e rodapés (fração da altura).
const BAND: f32 = 0.09;

fn band(line: &Line, height: f32) -> Option<bool> {
    if line.bottom >= height * (1.0 - BAND) {
        Some(true)
    } else if line.top <= height * BAND {
        Some(false)
    } else {
        None
    }
}

/// Capítulos lidos dos cabeçalhos corridos. A abertura do capítulo costuma não ter cabeçalho:
/// se a página anterior à primeira com o cabeçalho não tem nada naquela margem, o capítulo começa
/// nela. Só vale com três capítulos ou mais, cada um repetido em duas páginas ou mais.
pub(crate) fn running_chapters(pages: &[PageContent]) -> Vec<Chapter> {
    let heads: Vec<Option<(String, String, bool)>> = pages
        .iter()
        .map(|p| {
            p.lines.iter().filter(|l| l.chars <= 90).find_map(|l| {
                let top = band(l, p.height)?;
                running_chapter(&l.text()).map(|(n, t)| (n, t, top))
            })
        })
        .collect();
    let repeats = |n: &str| {
        heads
            .iter()
            .flatten()
            .filter(|(m, ..)| m.as_str() == n)
            .count()
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut out: Vec<Chapter> = Vec::new();
    for (i, head) in heads.iter().enumerate() {
        let Some((number, title, top)) = head else {
            continue;
        };
        if seen.contains(&number.as_str()) || repeats(number) < 2 {
            continue;
        }
        seen.push(number);
        let opener = i > 0
            && heads[i - 1].is_none()
            && !pages[i - 1]
                .lines
                .iter()
                .any(|l| band(l, pages[i - 1].height) == Some(*top));
        let start = if opener { i - 1 } else { i };
        if out.last().is_some_and(|c| c.start_page >= start) {
            continue;
        }
        out.push(Chapter {
            title: title.clone(),
            start_page: start,
        });
    }
    if out.len() < 3 {
        out.clear();
    }
    out
}

#[cfg(test)]
#[path = "chapters_test.rs"]
mod tests;
