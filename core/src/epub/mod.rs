//! EPUB: leitura segura e escrita EPUB 3 (implementação própria, ver decisão D-A10).
//!
//! Segurança na leitura:
//! - Limites de entradas, tamanho total descompactado e razão de compressão (zip bomb); o tamanho
//!   real lido é limitado mesmo que o cabeçalho minta.
//! - Caminhos absolutos ou com `..` são recusados; nada é extraído para o disco.
//! - DRM (`rights.xml` ou `encryption.xml` com algoritmo que não seja ofuscação de fonte) é recusado.
//! - Scripts, estilos e recursos externos são ignorados; nada é executado ou baixado.

pub mod html;

use image::ImageReader;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, Write};
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::error::{CoreError, Result};
use crate::limits::Limits;
use crate::model::{Block, EncodedImage, FlowDocument, Metadata};
use crate::pipeline::Warning;

const FONT_OBFUSCATION: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];
const MAX_IMAGES: usize = 2_000;
const MAX_IMAGE_BYTES: u64 = 30 * 1024 * 1024;

fn zip_err(e: zip::result::ZipError) -> CoreError {
    match e {
        zip::result::ZipError::Io(io) => CoreError::Io(io),
        other => CoreError::corrupt(format!("EPUB inválido: {other}")),
    }
}

/// Normaliza um caminho relativo dentro do pacote; `None` se sair da raiz ou for absoluto.
pub fn resolve_href(base_file: &str, href: &str) -> Option<String> {
    let href = href.split(['#', '?']).next()?.trim();
    if href.is_empty() || href.starts_with('/') || href.contains('\\') || href.contains(':') {
        return None;
    }
    let href = percent_decode(href);
    let mut parts: Vec<&str> = base_file.split('/').collect();
    parts.pop();
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

struct Package<R: Read + Seek> {
    zip: ZipArchive<R>,
    limits: Limits,
    read_total: u64,
}

impl<R: Read + Seek> Package<R> {
    fn open(reader: R, limits: &Limits) -> Result<Self> {
        let mut zip = ZipArchive::new(reader).map_err(zip_err)?;
        if zip.len() as u64 > u64::from(limits.max_archive_entries) {
            return Err(CoreError::limit(format!("EPUB com {} entradas", zip.len())));
        }
        let mut declared = 0u64;
        for i in 0..zip.len() {
            let f = zip.by_index_raw(i).map_err(zip_err)?;
            let name = f.name().map_err(zip_err)?.into_owned();
            if f.enclosed_name().is_none() || name.contains('\\') {
                return Err(CoreError::corrupt(format!(
                    "caminho inválido no EPUB: {name}"
                )));
            }
            let size = f.size();
            let ratio = size / f.compressed_size().max(1);
            if size > 1024 * 1024 && ratio > u64::from(limits.max_compression_ratio) {
                return Err(CoreError::limit(format!(
                    "compressão suspeita em {name} (possível zip bomb)"
                )));
            }
            declared = declared.saturating_add(size);
        }
        if declared > limits.max_unpacked_bytes {
            return Err(CoreError::limit("conteúdo descompactado grande demais"));
        }
        Ok(Self {
            zip,
            limits: *limits,
            read_total: 0,
        })
    }

    fn has(&mut self, name: &str) -> bool {
        self.zip.index_for_name(name).is_some()
    }

    /// Lê uma entrada limitando o tamanho real (o cabeçalho pode mentir).
    fn read(&mut self, name: &str, cap: u64) -> Result<Vec<u8>> {
        let f = self
            .zip
            .by_name(name)
            .map_err(|_| CoreError::corrupt(format!("arquivo ausente no EPUB: {name}")))?;
        let remaining = self
            .limits
            .max_unpacked_bytes
            .saturating_sub(self.read_total);
        let cap = cap.min(remaining);
        let mut buf = Vec::new();
        f.take(cap + 1)
            .read_to_end(&mut buf)
            .map_err(|e| CoreError::corrupt(e.to_string()))?;
        if buf.len() as u64 > cap {
            return Err(CoreError::limit(format!(
                "entrada grande demais no EPUB: {name}"
            )));
        }
        self.read_total += buf.len() as u64;
        Ok(buf)
    }

    fn read_text(&mut self, name: &str) -> Result<String> {
        let bytes = self.read(name, 64 * 1024 * 1024)?;
        let (text, _) = crate::txt::decode(&bytes)?;
        Ok(text)
    }
}

#[derive(Debug, Default)]
struct ManifestItem {
    href: String,
    media_type: String,
    properties: String,
}

#[derive(Debug, Default)]
struct Opf {
    metadata: Metadata,
    manifest: HashMap<String, ManifestItem>,
    spine: Vec<(String, bool)>,
    cover_id: Option<String>,
}

fn attr_value(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes().with_checks(false).flatten().find_map(|a| {
        (a.key.local_name().as_ref() == name)
            .then(|| {
                a.normalized_value_with(XmlVersion::Implicit1_0, 8, html::html_entity)
                    .ok()
                    .map(|v| v.into_owned())
            })
            .flatten()
    })
}

fn parse_container(xml: &str) -> Option<String> {
    let mut r = Reader::from_str(xml);
    loop {
        match r.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "rootfile" => {
                return attr_value(&e, "full-path");
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

fn parse_opf(xml: &str) -> Opf {
    let mut opf = Opf::default();
    let mut r = Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut current: Option<String> = None;
    let mut text = String::new();
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                current = Some(e.local_name().as_ref().to_string());
                text.clear();
            }
            Event::Empty(e) => match e.local_name().as_ref() {
                "item" => {
                    if let (Some(id), Some(href)) = (attr_value(&e, "id"), attr_value(&e, "href")) {
                        opf.manifest.insert(
                            id,
                            ManifestItem {
                                href,
                                media_type: attr_value(&e, "media-type").unwrap_or_default(),
                                properties: attr_value(&e, "properties").unwrap_or_default(),
                            },
                        );
                    }
                }
                "itemref" => {
                    if let Some(id) = attr_value(&e, "idref") {
                        let linear = attr_value(&e, "linear").is_none_or(|l| l != "no");
                        opf.spine.push((id, linear));
                    }
                }
                "meta" if attr_value(&e, "name").as_deref() == Some("cover") => {
                    opf.cover_id = attr_value(&e, "content");
                }
                _ => {}
            },
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::GeneralRef(g) => {
                if let Ok(Some(c)) = g.resolve_char_ref() {
                    text.push(c);
                } else {
                    text.push_str(html::html_entity(&g.xml10_content()).unwrap_or(" "));
                }
            }
            Event::End(_) => {
                let value = text.trim().to_string();
                if !value.is_empty() {
                    let m = &mut opf.metadata;
                    match current.as_deref() {
                        Some("title") if m.title.is_none() => m.title = Some(value),
                        Some("creator") => m.authors.push(value),
                        Some("language") if m.language.is_none() => m.language = Some(value),
                        Some("publisher") if m.publisher.is_none() => m.publisher = Some(value),
                        Some("description") if m.description.is_none() => {
                            m.description = Some(value)
                        }
                        _ => {}
                    }
                }
                current = None;
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    opf
}

fn check_drm<R: Read + Seek>(pkg: &mut Package<R>) -> Result<()> {
    if pkg.has("META-INF/rights.xml") {
        return Err(CoreError::Drm);
    }
    if pkg.has("META-INF/encryption.xml") {
        let xml = pkg.read_text("META-INF/encryption.xml")?;
        let mut r = Reader::from_str(&xml);
        loop {
            match r.read_event() {
                Ok(Event::Start(e) | Event::Empty(e))
                    if e.local_name().as_ref() == "EncryptionMethod" =>
                {
                    let alg = attr_value(&e, "Algorithm").unwrap_or_default();
                    if !FONT_OBFUSCATION.contains(&alg.as_str()) {
                        return Err(CoreError::Drm);
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => return Err(CoreError::corrupt("encryption.xml inválido")),
                _ => {}
            }
        }
    }
    Ok(())
}

fn mime_for(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Some("image/png")
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("image/jpeg")
    } else if lower.ends_with(".gif") {
        Some("image/gif")
    } else if lower.ends_with(".webp") {
        Some("image/webp")
    } else {
        None
    }
}

fn load_image<R: Read + Seek>(
    pkg: &mut Package<R>,
    path: &str,
    limits: &Limits,
) -> Option<EncodedImage> {
    let mime = mime_for(path)?;
    let bytes = pkg.read(path, MAX_IMAGE_BYTES).ok()?;
    let (w, h) = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    limits.check_dimensions(w, h).ok()?;
    Some(EncodedImage {
        bytes,
        mime: mime.into(),
    })
}

/// Lê um EPUB validado como documento refluível.
pub fn read(path: &Path, limits: &Limits) -> Result<(FlowDocument, Vec<Warning>)> {
    limits.check_file_size(std::fs::metadata(path)?.len())?;
    read_from(BufReader::new(File::open(path)?), limits)
}

pub fn read_from<R: Read + Seek>(
    reader: R,
    limits: &Limits,
) -> Result<(FlowDocument, Vec<Warning>)> {
    let mut pkg = Package::open(reader, limits)?;
    let mimetype = pkg.read("mimetype", 64).unwrap_or_default();
    if mimetype.trim_ascii() != b"application/epub+zip" {
        return Err(CoreError::corrupt("EPUB sem 'mimetype' válido"));
    }
    check_drm(&mut pkg)?;
    let container = pkg.read_text("META-INF/container.xml")?;
    let opf_path = parse_container(&container)
        .and_then(|p| resolve_href("", &p))
        .ok_or_else(|| CoreError::corrupt("container.xml sem rootfile"))?;
    let opf = parse_opf(&pkg.read_text(&opf_path)?);
    if opf.spine.is_empty() {
        return Err(CoreError::corrupt("EPUB sem conteúdo (spine vazio)"));
    }

    let mut doc = FlowDocument {
        metadata: opf.metadata.clone(),
        ..Default::default()
    };
    let mut warnings = Vec::new();
    let (mut scripts, mut external, mut skipped_images) = (false, false, 0usize);
    let mut image_count = 0usize;

    // Capa: EPUB 3 (properties="cover-image") ou EPUB 2 (<meta name="cover">).
    let cover_href = opf
        .manifest
        .values()
        .find(|i| i.properties.split_whitespace().any(|p| p == "cover-image"))
        .map(|i| i.href.clone())
        .or_else(|| {
            opf.cover_id
                .as_ref()
                .and_then(|id| opf.manifest.get(id))
                .map(|i| i.href.clone())
        });
    if let Some(h) = cover_href.and_then(|h| resolve_href(&opf_path, &h)) {
        doc.cover = load_image(&mut pkg, &h, limits);
    }

    let mut first = true;
    for (idref, linear) in &opf.spine {
        if !linear {
            continue;
        }
        let Some(item) = opf.manifest.get(idref) else {
            continue;
        };
        if !item.media_type.contains("html") && !item.href.ends_with("html") {
            continue;
        }
        if item.properties.split_whitespace().any(|p| p == "nav") {
            continue;
        }
        let Some(file) = resolve_href(&opf_path, &item.href) else {
            continue;
        };
        let Ok(xhtml) = pkg.read_text(&file) else {
            continue;
        };
        let parsed = html::parse(&xhtml);
        scripts |= parsed.had_scripts;
        external |= parsed.had_external;
        if parsed.blocks.is_empty() && parsed.images.is_empty() {
            continue;
        }
        if !first {
            doc.blocks.push(Block::PageBreak);
        }
        first = false;

        // Intercala as imagens nas posições em que aparecem.
        let mut images = parsed.images.into_iter().peekable();
        for (i, block) in parsed.blocks.into_iter().enumerate() {
            while let Some((_, href, alt)) = images.next_if(|(pos, _, _)| *pos <= i) {
                push_image(
                    &mut pkg,
                    &mut doc,
                    &file,
                    &href,
                    alt,
                    limits,
                    &mut image_count,
                    &mut skipped_images,
                );
            }
            doc.blocks.push(block);
        }
        for (_, href, alt) in images {
            push_image(
                &mut pkg,
                &mut doc,
                &file,
                &href,
                alt,
                limits,
                &mut image_count,
                &mut skipped_images,
            );
        }
    }

    if !doc.has_text() && doc.image_count() == 0 {
        return Err(CoreError::corrupt("EPUB sem texto legível"));
    }
    if scripts {
        warnings.push(Warning {
            code: "scripts_ignored".into(),
            message: "O EPUB contém scripts; eles foram ignorados e não foram executados.".into(),
        });
    }
    if external {
        warnings.push(Warning {
            code: "external_ignored".into(),
            message: "Links e recursos externos do EPUB foram ignorados.".into(),
        });
    }
    if skipped_images > 0 {
        warnings.push(Warning {
            code: "images_skipped".into(),
            message: format!(
                "{skipped_images} imagem(ns) não suportada(s) ou grande(s) demais foram omitidas."
            ),
        });
    }
    Ok((doc, warnings))
}

#[allow(clippy::too_many_arguments)]
fn push_image<R: Read + Seek>(
    pkg: &mut Package<R>,
    doc: &mut FlowDocument,
    base: &str,
    href: &str,
    alt: String,
    limits: &Limits,
    count: &mut usize,
    skipped: &mut usize,
) {
    if *count >= MAX_IMAGES {
        *skipped += 1;
        return;
    }
    match resolve_href(base, href).and_then(|p| load_image(pkg, &p, limits)) {
        Some(image) => {
            *count += 1;
            doc.blocks.push(Block::Image { image, alt });
        }
        None => *skipped += 1,
    }
}

// ---------------------------------------------------------------------------------------------
// Escrita
// ---------------------------------------------------------------------------------------------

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
    let mut images: Vec<(String, &EncodedImage)> = Vec::new();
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
            Block::Image { image, alt } => {
                let name = format!("images/img{:04}.{}", images.len() + 1, image.extension());
                current.body.push_str(&format!(
                    "<figure><img src=\"../{name}\" alt=\"{}\"/></figure>\n",
                    escape(alt)
                ));
                images.push((name, image));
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
mod tests {
    use super::*;

    fn sample() -> FlowDocument {
        let png = {
            let mut c = Cursor::new(Vec::new());
            image::GrayImage::from_pixel(20, 30, image::Luma([90]))
                .write_to(&mut c, image::ImageFormat::Png)
                .unwrap();
            c.into_inner()
        };
        FlowDocument {
            metadata: Metadata {
                title: Some("Livro <teste> & cia".into()),
                authors: vec!["Ana".into(), "Bia".into()],
                language: Some("pt-BR".into()),
                ..Default::default()
            },
            cover: Some(EncodedImage {
                bytes: png.clone(),
                mime: "image/png".into(),
            }),
            blocks: vec![
                Block::Heading {
                    level: 1,
                    text: "Capítulo 1".into(),
                },
                Block::Paragraph("Primeiro parágrafo com <tags> & símbolos.".into()),
                Block::Image {
                    image: EncodedImage {
                        bytes: png,
                        mime: "image/png".into(),
                    },
                    alt: "Fig".into(),
                },
                Block::Heading {
                    level: 1,
                    text: "Capítulo 2".into(),
                },
                Block::Paragraph("Verso 1\nVerso 2".into()),
            ],
        }
    }

    #[test]
    fn write_then_read_round_trip() {
        let mut buf = Cursor::new(Vec::new());
        write(&sample(), &mut buf).unwrap();
        let bytes = buf.into_inner();
        assert_eq!(crate::format::sniff(&bytes), Some(crate::Format::Epub));
        assert_eq!(&bytes[30..38], b"mimetype");
        let (doc, warnings) = read_from(Cursor::new(bytes), &Limits::default()).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(doc.metadata.title.as_deref(), Some("Livro <teste> & cia"));
        assert_eq!(doc.metadata.authors, ["Ana", "Bia"]);
        assert!(doc.cover.is_some());
        let text: Vec<_> = doc
            .blocks
            .iter()
            .filter(|b| !matches!(b, Block::Image { .. }))
            .cloned()
            .collect();
        assert_eq!(
            text,
            vec![
                Block::Heading {
                    level: 1,
                    text: "Capítulo 1".into()
                },
                Block::Paragraph("Primeiro parágrafo com <tags> & símbolos.".into()),
                Block::PageBreak,
                Block::Heading {
                    level: 1,
                    text: "Capítulo 2".into()
                },
                Block::Paragraph("Verso 1\nVerso 2".into()),
            ]
        );
        assert_eq!(doc.image_count(), 1);
    }

    fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            z.start_file(*name, SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    const CONTAINER: &[u8] =
        b"<container><rootfiles><rootfile full-path=\"c.opf\"/></rootfiles></container>";
    const OPF: &[u8] = b"<package><metadata><title>X</title></metadata><manifest><item id=\"a\" href=\"a.xhtml\" media-type=\"application/xhtml+xml\"/></manifest><spine><itemref idref=\"a\"/></spine></package>";

    #[test]
    fn rejects_drm() {
        let enc = b"<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#aes128-cbc\"/></EncryptedData></encryption>";
        let z = build_zip(&[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("META-INF/encryption.xml", enc),
            ("c.opf", OPF),
            ("a.xhtml", b"<html><body><p>oi</p></body></html>"),
        ]);
        assert_eq!(
            read_from(Cursor::new(z), &Limits::default())
                .unwrap_err()
                .code(),
            "drm"
        );
        // Ofuscação de fonte não é DRM.
        let font = b"<encryption><EncryptedData><EncryptionMethod Algorithm=\"http://www.idpf.org/2008/embedding\"/></EncryptedData></encryption>";
        let z = build_zip(&[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("META-INF/encryption.xml", font),
            ("c.opf", OPF),
            ("a.xhtml", b"<html><body><p>oi</p></body></html>"),
        ]);
        assert!(read_from(Cursor::new(z), &Limits::default()).is_ok());
    }

    #[test]
    fn rejects_malicious_paths_and_bombs() {
        let z = build_zip(&[
            ("mimetype", b"application/epub+zip"),
            ("../../evil.txt", b"x"),
        ]);
        assert_eq!(
            read_from(Cursor::new(z), &Limits::default())
                .unwrap_err()
                .code(),
            "corrupt"
        );

        let big = vec![b'a'; 4 * 1024 * 1024];
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file("mimetype", SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"application/epub+zip").unwrap();
        z.start_file(
            "bomba.xhtml",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(&big).unwrap();
        let z = z.finish().unwrap().into_inner();
        assert_eq!(
            read_from(Cursor::new(z), &Limits::default())
                .unwrap_err()
                .code(),
            "limit_exceeded"
        );
    }

    #[test]
    fn rejects_missing_mimetype_and_empty_spine() {
        let z = build_zip(&[("META-INF/container.xml", CONTAINER)]);
        assert_eq!(
            read_from(Cursor::new(z), &Limits::default())
                .unwrap_err()
                .code(),
            "corrupt"
        );
    }

    #[test]
    fn warns_about_scripts_and_external() {
        let z = build_zip(&[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("c.opf", OPF),
            ("a.xhtml", b"<html><body><script>x()</script><p>oi <a href=\"http://x.com\">l</a></p><img src=\"http://x.com/a.png\"/></body></html>"),
        ]);
        let (doc, w) = read_from(Cursor::new(z), &Limits::default()).unwrap();
        assert_eq!(doc.plain_text(), "oi l");
        let codes: Vec<_> = w.iter().map(|w| w.code.as_str()).collect();
        assert_eq!(codes, ["scripts_ignored", "external_ignored"]);
    }

    #[test]
    fn resolves_hrefs_safely() {
        assert_eq!(
            resolve_href("OEBPS/text/a.xhtml", "../img/x%20y.png#f").as_deref(),
            Some("OEBPS/img/x y.png")
        );
        assert_eq!(resolve_href("a.xhtml", "../../x.png"), None);
        assert_eq!(resolve_href("a/b.xhtml", "/etc/passwd"), None);
        assert_eq!(resolve_href("a/b.xhtml", "C:\\x"), None);
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_798_675_200), "2026-12-31T00:00:00Z");
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]
        #[test]
        fn reader_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..800)) {
            let _ = read_from(Cursor::new(data), &Limits::default());
        }
    }
}
