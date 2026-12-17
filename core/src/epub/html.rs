//! Conversão de XHTML (capítulos de EPUB) em blocos do modelo intermediário.
//!
//! Apenas a estrutura de texto é mantida: títulos, parágrafos, quebras de linha e imagens internas.
//! `script`, `style`, formulários, mídia e qualquer recurso externo são ignorados.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::model::Block;

/// Entidades HTML comuns (o XML só define 5). Desconhecidas viram espaço.
pub fn html_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{a0}",
        "shy" => "\u{ad}",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "laquo" => "«",
        "raquo" => "»",
        "bull" => "•",
        "middot" => "·",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "deg" => "°",
        "ordf" => "ª",
        "ordm" => "º",
        "sect" => "§",
        "para" => "¶",
        "times" => "×",
        "divide" => "÷",
        "euro" => "€",
        "thinsp" => "\u{2009}",
        "ensp" => "\u{2002}",
        "emsp" => "\u{2003}",
        "zwnj" => "\u{200c}",
        "zwj" => "\u{200d}",
        "aacute" => "á",
        "eacute" => "é",
        "iacute" => "í",
        "oacute" => "ó",
        "uacute" => "ú",
        "Aacute" => "Á",
        "Eacute" => "É",
        "Iacute" => "Í",
        "Oacute" => "Ó",
        "Uacute" => "Ú",
        "atilde" => "ã",
        "otilde" => "õ",
        "Atilde" => "Ã",
        "Otilde" => "Õ",
        "acirc" => "â",
        "ecirc" => "ê",
        "ocirc" => "ô",
        "Acirc" => "Â",
        "Ecirc" => "Ê",
        "Ocirc" => "Ô",
        "agrave" => "à",
        "Agrave" => "À",
        "ccedil" => "ç",
        "Ccedil" => "Ç",
        "uuml" => "ü",
        "Uuml" => "Ü",
        "ntilde" => "ñ",
        "Ntilde" => "Ñ",
        "iquest" => "¿",
        "iexcl" => "¡",
        _ => return None,
    })
}

/// Resultado da conversão de um documento XHTML.
#[derive(Debug, Default)]
pub struct Parsed {
    pub blocks: Vec<Block>,
    /// Referências a imagens internas na ordem em que aparecem (índice em `blocks`, href).
    pub images: Vec<(usize, String, String)>,
    pub had_scripts: bool,
    pub had_external: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Skip,
    Heading(u8),
    Block,
    Pre,
    Inline,
}

fn classify(name: &str) -> Kind {
    match name {
        "script" | "style" | "head" | "title" | "noscript" | "template" | "object" | "embed"
        | "iframe" | "audio" | "video" | "canvas" | "form" | "button" | "select" | "textarea"
        | "math" => Kind::Skip,
        "h1" => Kind::Heading(1),
        "h2" => Kind::Heading(2),
        "h3" => Kind::Heading(3),
        "h4" => Kind::Heading(4),
        "h5" => Kind::Heading(5),
        "h6" => Kind::Heading(6),
        "pre" => Kind::Pre,
        "p" | "div" | "li" | "blockquote" | "section" | "article" | "aside" | "header"
        | "footer" | "figure" | "figcaption" | "dt" | "dd" | "tr" | "td" | "th" | "table"
        | "ul" | "ol" | "dl" | "body" | "hr" | "address" | "center" | "main" | "nav"
        | "caption" => Kind::Block,
        _ => Kind::Inline,
    }
}

fn local(e: &BytesStart<'_>) -> String {
    e.local_name().as_ref().to_ascii_lowercase()
}

fn attr(e: &BytesStart<'_>, names: &[&str]) -> Option<String> {
    for a in e.html_attributes().with_checks(false).flatten() {
        let key = a.key.local_name();
        if names.iter().any(|n| key.as_ref().eq_ignore_ascii_case(n)) {
            return a
                .normalized_value_with(XmlVersion::Implicit1_0, 8, html_entity)
                .ok()
                .map(|v| v.into_owned());
        }
    }
    None
}

fn is_external(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    lower.contains("://")
        || lower.starts_with("data:")
        || lower.starts_with("//")
        || lower.starts_with("javascript:")
        || lower.starts_with("mailto:")
}

struct State {
    blocks: Vec<Block>,
    images: Vec<(usize, String, String)>,
    text: String,
    heading: Option<u8>,
    pre_depth: usize,
    skip_depth: usize,
    had_scripts: bool,
    had_external: bool,
}

impl State {
    fn push_text(&mut self, s: &str) {
        if self.skip_depth > 0 {
            return;
        }
        if self.pre_depth > 0 {
            self.text.push_str(s);
            return;
        }
        for c in s.chars() {
            if c.is_whitespace() && c != '\u{a0}' {
                if !self.text.ends_with([' ', '\n']) && !self.text.is_empty() {
                    self.text.push(' ');
                }
            } else {
                self.text.push(c);
            }
        }
    }

    fn line_break(&mut self) {
        if self.skip_depth == 0 {
            while self.text.ends_with(' ') {
                self.text.pop();
            }
            self.text.push('\n');
        }
    }

    fn flush(&mut self) {
        let raw = std::mem::take(&mut self.text);
        let cleaned: String = raw
            .lines()
            .map(|l| l.trim_matches(|c: char| c.is_whitespace() && c != '\u{a0}'))
            .collect::<Vec<_>>()
            .join("\n");
        let cleaned = cleaned.trim_matches('\n').replace('\u{ad}', "");
        if cleaned.trim().is_empty() {
            return;
        }
        match self.heading {
            Some(level) => self.blocks.push(Block::Heading {
                level,
                text: cleaned.split_whitespace().collect::<Vec<_>>().join(" "),
            }),
            None => self.blocks.push(Block::Paragraph(cleaned)),
        }
    }
}

/// Converte um XHTML em blocos. Erros de sintaxe encerram a leitura do documento, mantendo o que
/// já foi lido (EPUBs reais frequentemente têm XHTML imperfeito).
pub fn parse(xhtml: &str) -> Parsed {
    let mut reader = Reader::from_str(xhtml);
    {
        let cfg = reader.config_mut();
        cfg.check_end_names = false;
        cfg.allow_unmatched_ends = true;
        cfg.expand_empty_elements = false;
        cfg.trim_text(false);
    }
    let mut st = State {
        blocks: Vec::new(),
        images: Vec::new(),
        text: String::new(),
        heading: None,
        pre_depth: 0,
        skip_depth: 0,
        had_scripts: false,
        had_external: false,
    };
    let mut stack: Vec<Kind> = Vec::new();

    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(e) => {
                let name = local(&e);
                let kind = classify(&name);
                if name == "script" {
                    st.had_scripts = true;
                }
                if st.skip_depth > 0 || kind == Kind::Skip {
                    st.skip_depth += 1;
                    stack.push(Kind::Skip);
                    continue;
                }
                match kind {
                    Kind::Heading(level) => {
                        st.flush();
                        st.heading = Some(level);
                    }
                    Kind::Block => st.flush(),
                    Kind::Pre => {
                        st.flush();
                        st.pre_depth += 1;
                    }
                    Kind::Inline => {
                        if name == "a" && attr(&e, &["href"]).is_some_and(|h| is_external(&h)) {
                            st.had_external = true;
                        }
                    }
                    Kind::Skip => {}
                }
                stack.push(kind);
            }
            Event::End(_) => {
                let Some(kind) = stack.pop() else { continue };
                match kind {
                    Kind::Skip => st.skip_depth = st.skip_depth.saturating_sub(1),
                    Kind::Heading(_) => {
                        st.flush();
                        st.heading = None;
                    }
                    Kind::Block => st.flush(),
                    Kind::Pre => {
                        st.flush();
                        st.pre_depth = st.pre_depth.saturating_sub(1);
                    }
                    Kind::Inline => {}
                }
            }
            Event::Empty(e) => {
                if st.skip_depth > 0 {
                    continue;
                }
                let name = local(&e);
                match name.as_str() {
                    "br" => st.line_break(),
                    "hr" => st.flush(),
                    "img" | "image" => {
                        let href = attr(&e, &["src", "href"]);
                        match href {
                            Some(h) if is_external(&h) => st.had_external = true,
                            Some(h) => {
                                st.flush();
                                let alt = attr(&e, &["alt"]).unwrap_or_default();
                                st.images.push((st.blocks.len(), h, alt));
                            }
                            None => {}
                        }
                    }
                    "link" | "source" | "track"
                        if attr(&e, &["href", "src"]).is_some_and(|h| is_external(&h)) =>
                    {
                        st.had_external = true;
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                let s = t.xml10_content();
                st.push_text(&s);
            }
            Event::CData(t) => {
                let s = t.into_inner();
                st.push_text(&s);
            }
            Event::GeneralRef(r) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    st.push_text(c.encode_utf8(&mut [0; 4]));
                } else {
                    let name = r.xml10_content();
                    st.push_text(html_entity(&name).unwrap_or(" "));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    st.flush();
    Parsed {
        blocks: st.blocks,
        images: st.images,
        had_scripts: st.had_scripts,
        had_external: st.had_external,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_structure_and_ignores_scripts() {
        let x = r#"<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head>
            <title>T</title><style>p{color:red}</style><script>alert(1)</script></head><body>
            <h1>Capítulo&nbsp;1</h1>
            <p>Era uma   vez <em>um</em> livro&#8230;</p>
            <p>Linha 1<br/>Linha 2</p>
            <div><p>Interno &amp; &mdash; fim</p></div>
            <img src="../images/fig.png" alt="Figura"/>
            <a href="https://exemplo.com">link</a>
            <script>evil()</script>
            </body></html>"#;
        let p = parse(x);
        assert!(p.had_scripts);
        assert!(p.had_external);
        assert_eq!(
            p.blocks,
            vec![
                Block::Heading {
                    level: 1,
                    // Em títulos, o espaço não separável é normalizado para espaço comum.
                    text: "Capítulo 1".into()
                },
                Block::Paragraph("Era uma vez um livro…".into()),
                Block::Paragraph("Linha 1\nLinha 2".into()),
                Block::Paragraph("Interno & — fim".into()),
                Block::Paragraph("link".into()),
            ]
        );
        assert_eq!(
            p.images,
            vec![(4, "../images/fig.png".into(), "Figura".into())]
        );
    }

    #[test]
    fn tolerates_broken_markup() {
        let p = parse("<html><body><p>aberto<p>outro</b></body>");
        assert!(!p.blocks.is_empty());
        let p = parse("<<<>>> &&& \u{0}");
        let _ = p.blocks;
    }

    proptest::proptest! {
        #[test]
        fn never_panics(s in "\\PC{0,300}") {
            let _ = parse(&s);
        }
    }
}
