//! TXT: leitura com validação de codificação e escrita em UTF-8.
//!
//! Codificações aceitas: UTF-8 (com ou sem BOM) e UTF-16 LE/BE com BOM. Outros arquivos são lidos
//! como Windows-1252 apenas se não contiverem bytes de controle inválidos, com aviso.

use std::io::Write;
use std::path::Path;

use crate::error::{CoreError, Result};
use crate::format::looks_like_text;
use crate::limits::Limits;
use crate::model::{Block, FlowDocument, Metadata};
use crate::pipeline::Warning;

/// Decodifica bytes de texto, devolvendo o texto e um aviso quando a codificação foi presumida.
pub fn decode(bytes: &[u8]) -> Result<(String, Option<Warning>)> {
    if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, had_errors) = enc.decode_without_bom_handling(&bytes[bom_len..]);
        if had_errors {
            return Err(CoreError::InvalidEncoding(format!(
                "sequências inválidas em {}",
                enc.name()
            )));
        }
        return Ok((text.into_owned(), None));
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok((s.to_string(), None)),
        Err(_) => {
            if !looks_like_text(&bytes[..bytes.len().min(64 * 1024)]) {
                return Err(CoreError::InvalidEncoding(
                    "o arquivo não parece ser texto".into(),
                ));
            }
            let (text, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            Ok((
                text.into_owned(),
                Some(Warning {
                    code: "encoding_assumed".into(),
                    message: "O arquivo não está em UTF-8; foi lido como Windows-1252 (Latin-1)."
                        .into(),
                }),
            ))
        }
    }
}

/// Divide o texto em parágrafos: blocos separados por linha em branco. Dentro de um bloco, linhas
/// quebradas são unidas; hifenização de fim de linha ("pala-\nvra") é desfeita.
pub fn paragraphs(text: &str) -> Vec<String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let has_blank_lines = normalized.contains("\n\n") || normalized.contains("\n \n");
    let mut out = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut Vec<String>| {
        let p = current.split_whitespace().collect::<Vec<_>>().join(" ");
        if !p.is_empty() {
            out.push(p);
        }
        current.clear();
    };
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut current, &mut out);
            continue;
        }
        if !has_blank_lines {
            // Sem linhas em branco, cada linha é um parágrafo.
            current.push_str(trimmed);
            flush(&mut current, &mut out);
            continue;
        }
        if current.ends_with('-')
            && current
                .chars()
                .rev()
                .nth(1)
                .is_some_and(char::is_alphabetic)
            && trimmed.chars().next().is_some_and(char::is_lowercase)
        {
            current.pop();
            current.push_str(trimmed);
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(trimmed);
        }
    }
    flush(&mut current, &mut out);
    out
}

/// Lê um TXT validado como documento refluível.
pub fn read(path: &Path, limits: &Limits) -> Result<(FlowDocument, Vec<Warning>)> {
    let size = std::fs::metadata(path)?.len();
    limits.check_file_size(size)?;
    let bytes = std::fs::read(path)?;
    let (text, warning) = decode(&bytes)?;
    let title = path.file_stem().map(|s| s.to_string_lossy().into_owned());
    let doc = FlowDocument {
        metadata: Metadata {
            title,
            ..Default::default()
        },
        cover: None,
        blocks: paragraphs(&text)
            .into_iter()
            .map(Block::Paragraph)
            .collect(),
    };
    Ok((doc, warning.into_iter().collect()))
}

/// Grava o texto em UTF-8 (sem BOM, quebras de linha `\n`), na ordem de leitura.
pub fn write<W: Write>(doc: &FlowDocument, out: &mut W) -> Result<()> {
    let mut first = true;
    let mut put = |out: &mut W, s: &str| -> Result<()> {
        if !first {
            out.write_all(b"\n\n")?;
        }
        first = false;
        out.write_all(s.as_bytes())?;
        Ok(())
    };
    if let Some(title) = &doc.metadata.title {
        let starts_with_title = matches!(doc.blocks.first(),
            Some(Block::Heading { text, .. }) if text == title);
        if !starts_with_title
            && doc
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Heading { .. }))
        {
            put(out, title)?;
        }
    }
    for block in &doc.blocks {
        match block {
            Block::Heading { text, .. } | Block::Paragraph(text) => put(out, text)?,
            Block::Image { .. } | Block::PageBreak => {}
        }
    }
    out.write_all(b"\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_supported_encodings() {
        assert_eq!(decode("ação".as_bytes()).unwrap().0, "ação");
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice("é".as_bytes());
        assert_eq!(decode(&bom).unwrap().0, "é");
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("Olá".encode_utf16().flat_map(|u| u.to_le_bytes()))
            .collect();
        assert_eq!(decode(&utf16).unwrap().0, "Olá");
        let (latin, warn) = decode(&[b'a', 0xE7, 0xE3, b'o']).unwrap();
        assert_eq!(latin, "ação");
        assert!(warn.is_some());
        assert!(decode(&[0, 1, 2, 3, 0xFF, 0x00]).is_err());
    }

    #[test]
    fn paragraph_splitting() {
        let t = "Primeira linha\ncontinua aqui.\n\nSegundo pará-\ngrafo.\n";
        assert_eq!(
            paragraphs(t),
            ["Primeira linha continua aqui.", "Segundo parágrafo."]
        );
        assert_eq!(paragraphs("a\nb\nc"), ["a", "b", "c"]);
        assert_eq!(paragraphs("Mato-\nGrosso\n\nx"), ["Mato- Grosso", "x"]);
    }

    #[test]
    fn write_is_utf8_in_order() {
        let doc = FlowDocument {
            blocks: vec![
                Block::Heading {
                    level: 1,
                    text: "Capítulo".into(),
                },
                Block::Paragraph("Texto.".into()),
            ],
            ..Default::default()
        };
        let mut out = Vec::new();
        write(&doc, &mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "Capítulo\n\nTexto.\n");
    }
}
