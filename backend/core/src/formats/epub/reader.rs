//! Leitura segura de EPUB.
//!
//! - Limites de entradas, tamanho total descompactado e razão de compressão (zip bomb); o tamanho
//!   real lido é limitado mesmo que o cabeçalho minta.
//! - Caminhos absolutos ou com `..` são recusados; nada é extraído para o disco.
//! - DRM (`rights.xml` ou `encryption.xml` com algoritmo que não seja ofuscação de fonte) é recusado.
//! - Scripts, estilos e recursos externos são ignorados; nada é executado ou baixado.

use image::ImageReader;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use zip::ZipArchive;

use super::html;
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

#[cfg(test)]
#[path = "reader_test.rs"]
mod tests;
