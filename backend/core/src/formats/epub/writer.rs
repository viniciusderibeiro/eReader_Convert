//! Escrita de EPUB 3 (implementação própria, ver decisão D-A10).

use std::borrow::Cow;
use std::io::{Seek, Write};

use zip::write::SimpleFileOptions;

use crate::error::{CoreError, Result};
use crate::model::{Align, Block, EncodedImage, FlowDocument, TextBlock};
use crate::processing::facsimile;

/// Escapa texto para XHTML.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

/// Trechos com negrito e itálico; quebras de linha viram `<br/>`.
fn styled_html(t: &TextBlock) -> String {
    let mut out = String::new();
    for span in &t.spans {
        let mut html = escape(&span.text).replace('\n', "<br/>");
        if span.italic {
            html = format!("<i>{html}</i>");
        }
        if span.bold {
            html = format!("<b>{html}</b>");
        }
        out.push_str(&html);
    }
    out
}

fn align_attr(align: Option<Align>) -> &'static str {
    match align {
        Some(Align::Center) => " style=\"text-align:center\"",
        Some(Align::Right) => " style=\"text-align:right\"",
        Some(Align::Left) => " style=\"text-align:left\"",
        Some(Align::Justify) | None => "",
    }
}

/// Data UTC no formato `AAAA-MM-DDThh:mm:ssZ`.
fn iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Algoritmo civil_from_days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

struct Chapter {
    title: String,
    body: String,
}

const CSS: &str = "body{margin:0 4%;line-height:1.4;font-family:serif}\
h1,h2,h3,h4,h5,h6{line-height:1.2;margin:1.2em 0 .6em;page-break-after:avoid}\
p{margin:0 0 .6em;text-align:justify;hyphens:auto}\
figure{margin:1em 0;text-align:center}img{max-width:100%;height:auto}\
.cover{text-align:center;margin:0}";

fn xhtml_page(title: &str, lang: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\">\n\
<head><meta charset=\"UTF-8\"/><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"../style.css\"/></head>\n\
<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

/// Grava o documento como EPUB 3 (com NCX para leitores EPUB 2).
pub fn write<W: Write + Seek>(doc: &FlowDocument, out: &mut W) -> Result<()> {
    let meta = &doc.metadata;
    let title = meta
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "Sem título".into());
    let lang = meta
        .language
        .clone()
        .filter(|l| !l.trim().is_empty())
        .unwrap_or_else(|| "und".into());
    let lang = escape(&lang);

    // Divide em capítulos nos títulos de nível 1–2 e nas quebras de página.
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut images: Vec<(String, Cow<EncodedImage>)> = Vec::new();
    let mut current = Chapter {
        title: String::new(),
        body: String::new(),
    };
    let mut blocks_in_chapter = 0usize;
    let finish = |c: &mut Chapter, n: &mut usize, chapters: &mut Vec<Chapter>| {
        if !c.body.trim().is_empty() {
            if c.title.is_empty() {
                c.title = format!("Parte {}", chapters.len() + 1);
            }
            chapters.push(std::mem::replace(
                c,
                Chapter {
                    title: String::new(),
                    body: String::new(),
                },
            ));
        } else {
            c.title.clear();
        }
        *n = 0;
    };
    for block in &doc.blocks {
        match block {
            Block::Heading { level, text } => {
                if *level <= 2 && blocks_in_chapter > 0 {
                    finish(&mut current, &mut blocks_in_chapter, &mut chapters);
                }
                if current.title.is_empty() {
                    current.title = text.clone();
                }
                let l = (*level).clamp(1, 6);
                current
                    .body
                    .push_str(&format!("<h{l}>{}</h{l}>\n", escape(text)));
                blocks_in_chapter += 1;
            }
            Block::Paragraph(text) => {
                let html = escape(text).replace('\n', "<br/>");
                current.body.push_str(&format!("<p>{html}</p>\n"));
                blocks_in_chapter += 1;
            }
            Block::Text(t) => {
                let html = styled_html(t);
                match t.heading {
                    Some(level) => {
                        if t.chapter && blocks_in_chapter > 0 {
                            finish(&mut current, &mut blocks_in_chapter, &mut chapters);
                        }
                        if current.title.is_empty() {
                            current.title = t.title();
                        }
                        let l = level.clamp(1, 6);
                        current
                            .body
                            .push_str(&format!("<h{l}{}>{html}</h{l}>\n", align_attr(t.align)));
                    }
                    None if t.code => current
                        .body
                        .push_str(&format!("<pre>{}</pre>\n", escape(&t.plain()))),
                    None => current
                        .body
                        .push_str(&format!("<p{}>{html}</p>\n", align_attr(t.align))),
                }
                blocks_in_chapter += 1;
            }
            Block::Facsimile(block) => {
                let strips = facsimile::compose(block, 640, 13.0);
                if let Some(image) = facsimile::stack(&strips) {
                    let mut png = std::io::Cursor::new(Vec::new());
                    image
                        .write_to(&mut png, image::ImageFormat::Png)
                        .map_err(|e| CoreError::Io(std::io::Error::other(e)))?;
                    let name = format!("images/img{:04}.png", images.len() + 1);
                    current.body.push_str(&format!(
                        "<figure><img src=\"../{name}\" alt=\"{}\"/></figure>\n",
                        escape(&block.text)
                    ));
                    images.push((
                        name,
                        Cow::Owned(EncodedImage {
                            bytes: png.into_inner(),
                            mime: "image/png".into(),
                        }),
                    ));
                    blocks_in_chapter += 1;
                }
            }
            Block::Image { image, alt } => {
                let name = format!("images/img{:04}.{}", images.len() + 1, image.extension());
                current.body.push_str(&format!(
                    "<figure><img src=\"../{name}\" alt=\"{}\"/></figure>\n",
                    escape(alt)
                ));
                images.push((name, Cow::Borrowed(image)));
                blocks_in_chapter += 1;
            }
            Block::PageBreak => {
                if blocks_in_chapter > 0 {
                    finish(&mut current, &mut blocks_in_chapter, &mut chapters);
                }
            }
        }
        // Evita capítulos enormes em textos sem títulos.
        if blocks_in_chapter >= 400 {
            finish(&mut current, &mut blocks_in_chapter, &mut chapters);
        }
    }
    finish(&mut current, &mut blocks_in_chapter, &mut chapters);
    if chapters.is_empty() {
        chapters.push(Chapter {
            title: title.clone(),
            body: "<p></p>\n".into(),
        });
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Identificador estável derivado do conteúdo.
    let digest = crate::hash::sha256_bytes(
        format!(
            "{title}|{}|{}",
            meta.author_line().unwrap_or_default(),
            doc.plain_text().len()
        )
        .as_bytes(),
    );
    let uuid = format!(
        "{}-{}-4{}-a{}-{}",
        &digest[0..8],
        &digest[8..12],
        &digest[13..16],
        &digest[17..20],
        &digest[20..32]
    );

    let mut zip = zip::ZipWriter::new(out);
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated =
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let ze = |e: zip::result::ZipError| CoreError::Io(std::io::Error::other(e.to_string()));

    zip.start_file("mimetype", stored).map_err(ze)?;
    zip.write_all(b"application/epub+zip")?;
    zip.start_file("META-INF/container.xml", deflated)
        .map_err(ze)?;
    zip.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n<rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles>\n</container>\n",
    )?;
    zip.start_file("OEBPS/style.css", deflated).map_err(ze)?;
    zip.write_all(CSS.as_bytes())?;

    let mut manifest = String::from(
        "<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n\
<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n\
<item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n",
    );
    let mut spine = String::new();

    if let Some(cover) = &doc.cover {
        let name = format!("images/cover.{}", cover.extension());
        zip.start_file(format!("OEBPS/{name}"), stored)
            .map_err(ze)?;
        zip.write_all(&cover.bytes)?;
        manifest.push_str(&format!(
            "<item id=\"cover-image\" href=\"{name}\" media-type=\"{}\" properties=\"cover-image\"/>\n\
<item id=\"cover\" href=\"text/cover.xhtml\" media-type=\"application/xhtml+xml\"/>\n",
            cover.mime
        ));
        spine.push_str("<itemref idref=\"cover\" linear=\"no\"/>\n");
        zip.start_file("OEBPS/text/cover.xhtml", deflated)
            .map_err(ze)?;
        let body = format!(
            "<div class=\"cover\"><img src=\"../{name}\" alt=\"{}\"/></div>\n",
            escape(&title)
        );
        zip.write_all(xhtml_page(&title, &lang, &body).as_bytes())?;
    }

    for (i, (name, image)) in images.iter().enumerate() {
        zip.start_file(format!("OEBPS/{name}"), stored)
            .map_err(ze)?;
        zip.write_all(&image.bytes)?;
        manifest.push_str(&format!(
            "<item id=\"img{}\" href=\"{name}\" media-type=\"{}\"/>\n",
            i + 1,
            image.mime
        ));
    }

    let mut nav_items = String::new();
    let mut ncx_points = String::new();
    for (i, c) in chapters.iter().enumerate() {
        let file = format!("text/ch{:04}.xhtml", i + 1);
        zip.start_file(format!("OEBPS/{file}"), deflated)
            .map_err(ze)?;
        zip.write_all(xhtml_page(&c.title, &lang, &c.body).as_bytes())?;
        manifest.push_str(&format!(
            "<item id=\"ch{:04}\" href=\"{file}\" media-type=\"application/xhtml+xml\"/>\n",
            i + 1
        ));
        spine.push_str(&format!("<itemref idref=\"ch{:04}\"/>\n", i + 1));
        nav_items.push_str(&format!(
            "<li><a href=\"{file}\">{}</a></li>\n",
            escape(&c.title)
        ));
        ncx_points.push_str(&format!(
            "<navPoint id=\"np{n}\" playOrder=\"{n}\"><navLabel><text>{}</text></navLabel><content src=\"{file}\"/></navPoint>\n",
            escape(&c.title),
            n = i + 1
        ));
    }

    // Landmarks: tornam a capa (não linear) alcançável e marcam o início do texto.
    let mut landmarks = String::new();
    if doc.cover.is_some() {
        landmarks.push_str("<li><a epub:type=\"cover\" href=\"text/cover.xhtml\">Capa</a></li>\n");
    }
    landmarks
        .push_str("<li><a epub:type=\"bodymatter\" href=\"text/ch0001.xhtml\">Início</a></li>\n");
    zip.start_file("OEBPS/nav.xhtml", deflated).map_err(ze)?;
    zip.write_all(
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\">\n\
<head><meta charset=\"UTF-8\"/><title>{t}</title></head>\n<body>\n\
<nav epub:type=\"toc\" id=\"toc\"><h1>Sumário</h1><ol>\n{nav_items}</ol></nav>\n\
<nav epub:type=\"landmarks\" id=\"landmarks\" hidden=\"hidden\"><h2>Marcos</h2><ol>\n{landmarks}</ol></nav>\n</body>\n</html>\n",
            t = escape(&title)
        )
        .as_bytes(),
    )?;

    zip.start_file("OEBPS/toc.ncx", deflated).map_err(ze)?;
    zip.write_all(
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\">\n\
<head><meta name=\"dtb:uid\" content=\"urn:uuid:{uuid}\"/></head>\n<docTitle><text>{t}</text></docTitle>\n<navMap>\n{ncx_points}</navMap>\n</ncx>\n",
            t = escape(&title)
        )
        .as_bytes(),
    )?;

    let mut dc = format!(
        "<dc:identifier id=\"uid\">urn:uuid:{uuid}</dc:identifier>\n<dc:title>{}</dc:title>\n<dc:language>{lang}</dc:language>\n\
<meta property=\"dcterms:modified\">{}</meta>\n",
        escape(&title),
        iso_utc(now)
    );
    for a in &meta.authors {
        dc.push_str(&format!("<dc:creator>{}</dc:creator>\n", escape(a)));
    }
    if let Some(p) = &meta.publisher {
        dc.push_str(&format!("<dc:publisher>{}</dc:publisher>\n", escape(p)));
    }
    if let Some(d) = &meta.description {
        dc.push_str(&format!("<dc:description>{}</dc:description>\n", escape(d)));
    }
    if doc.cover.is_some() {
        dc.push_str("<meta name=\"cover\" content=\"cover-image\"/>\n");
    }
    zip.start_file("OEBPS/content.opf", deflated).map_err(ze)?;
    zip.write_all(
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\" xml:lang=\"{lang}\">\n\
<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n{dc}</metadata>\n<manifest>\n{manifest}</manifest>\n<spine toc=\"ncx\">\n{spine}</spine>\n</package>\n"
        )
        .as_bytes(),
    )?;
    zip.finish().map_err(ze)?;
    Ok(())
}

#[cfg(test)]
#[path = "writer_test.rs"]
mod tests;
