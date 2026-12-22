//! Paginação de texto refluível com typst, conforme o perfil do dispositivo.
//!
//! O documento é traduzido para código typst usando apenas literais de string (o texto do usuário
//! nunca é interpretado como marcação). O `World` é isolado: só enxerga o arquivo principal, as
//! imagens do próprio documento e as fontes embutidas; não lê o disco nem acessa a rede.

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::sync::OnceLock;

use image::{GrayImage, ImageReader};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Label, Selector};
use typst::introspection::Introspector;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::error::{CoreError, Result};
use crate::model::{
    Align, Block, Chapter, FlowDocument, Metadata, PageImage, PagedSource, RenderHint, Span,
    TextBlock,
};
use crate::options::{ConvertOptions, FontFamily, TextAlign, TextOptions};
use crate::processing::facsimile;
use crate::profile::DeviceProfile;
use crate::progress::CancelToken;

const ATKINSON: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/AtkinsonHyperlegible-Bold.ttf"),
    include_bytes!("../../../../assets/fonts/AtkinsonHyperlegible-Italic.ttf"),
    include_bytes!("../../../../assets/fonts/AtkinsonHyperlegible-BoldItalic.ttf"),
];
const CHAPTER_LABEL: &str = "erc-chapter";

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = Vec::new();
        for data in typst_assets::fonts().chain(ATKINSON) {
            fonts.extend(Font::iter(Bytes::new(data)));
        }
        let book = FontBook::from_fonts(&fonts);
        Fonts {
            book: LazyHash::new(book),
            fonts,
        }
    })
}

fn library() -> &'static LazyHash<Library> {
    static LIB: OnceLock<LazyHash<Library>> = OnceLock::new();
    LIB.get_or_init(|| LazyHash::new(Library::default()))
}

fn file_id(path: &str) -> Result<FileId> {
    let vpath = VirtualPath::new(path).map_err(|e| CoreError::Layout(format!("{e:?}")))?;
    Ok(RootedPath::new(VirtualRoot::Project, vpath).intern())
}

/// Mundo typst isolado em memória.
struct DocWorld {
    main: Source,
    files: HashMap<FileId, Bytes>,
}

impl World for DocWorld {
    fn library(&self) -> &LazyHash<Library> {
        library()
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &fonts().book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        fonts().fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

/// Literal de string typst, com escape de barras, aspas e caracteres de controle.
fn lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn font_family(f: FontFamily) -> &'static str {
    match f {
        FontFamily::Serif => "\"Libertinus Serif\", \"New Computer Modern\", \"DejaVu Sans Mono\"",
        FontFamily::SansSerif => {
            "\"Atkinson Hyperlegible\", \"Libertinus Serif\", \"DejaVu Sans Mono\""
        }
        FontFamily::Monospace => "\"DejaVu Sans Mono\", \"Libertinus Serif\"",
    }
}

/// Largura de um caractere de código recortado da foto, relativa ao tamanho da letra: cabem uns 40
/// por linha no tamanho padrão.
const FACSIMILE_PITCH: f64 = 0.39;

/// Tamanho dos títulos por nível, relativo ao corpo: a diferença marca a hierarquia.
const HEADING_SCALE: [f64; 6] = [1.7, 1.45, 1.25, 1.12, 1.05, 1.0];

/// Expressão typst de um trecho com estilo. Largura fixa é mantida: distingue código da prosa.
fn span_expr(span: &Span) -> String {
    let mut args = Vec::new();
    if span.mono {
        args.push(format!("font: ({})", font_family(FontFamily::Monospace)));
        args.push("size: 0.85em".into());
    }
    if span.bold {
        args.push("weight: \"bold\"".into());
    }
    if span.italic {
        args.push("style: \"italic\"".into());
    }
    let lines: Vec<String> = span.text.split('\n').map(lit).collect();
    let text = lines.join(" + linebreak() + ");
    if args.is_empty() {
        text
    } else {
        format!("text({}, {text})", args.join(", "))
    }
}

fn spans_expr(spans: &[Span]) -> String {
    let parts: Vec<String> = spans.iter().map(span_expr).collect();
    if parts.is_empty() {
        "\"\"".into()
    } else {
        parts.join(" + ")
    }
}

/// Código-fonte: cada linha vira um parágrafo com o recuo da origem; o que não couber continua na
/// linha seguinte, mais para dentro.
fn code_source(t: &TextBlock) -> String {
    let mut lines: Vec<Vec<Span>> = vec![Vec::new()];
    for span in &t.spans {
        for (i, part) in span.text.split('\n').enumerate() {
            if i > 0 {
                lines.push(Vec::new());
            }
            if let Some(line) = lines.last_mut().filter(|_| !part.is_empty()) {
                line.push(Span {
                    text: part.to_string(),
                    mono: true,
                    ..span.clone()
                });
            }
        }
    }
    let mut out = String::from("#block(above: 1em, below: 1em)[\n#set text(hyphenate: false)\n");
    out.push_str(
        "#set par(justify: false, hanging-indent: 1em, spacing: 0.5em, leading: 0.45em)\n",
    );
    for line in &mut lines {
        let indent = line.first_mut().map_or(0, |s| {
            let trimmed = s.text.trim_start();
            let n = s.text.len() - trimmed.len();
            s.text = trimmed.to_string();
            n
        });
        // Metade da largura de um caractere por espaço: a tela é estreita.
        out.push_str(&format!(
            "#pad(left: {:.2}em, par({}))\n",
            indent as f32 * 0.25,
            spans_expr(line)
        ));
    }
    out.push_str("]\n\n");
    out
}

/// Corpo do texto justificado: conforme a opção e, em "original", conforme a origem.
fn justify_body(option: TextAlign, source: Option<Align>) -> bool {
    match option {
        TextAlign::Justify => true,
        TextAlign::Left => false,
        TextAlign::Original => !matches!(source, Some(Align::Left)),
    }
}

/// Idioma para hifenização (typst usa códigos ISO 639-1).
fn lang_code(meta: &Metadata) -> String {
    meta.language
        .as_deref()
        .and_then(|l| l.split(['-', '_']).next())
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| l.len() == 2 && l.chars().all(|c| c.is_ascii_lowercase()))
        .unwrap_or_else(|| "pt".into())
}

/// Página em pontos tipográficos para o perfil.
fn page_points(profile: &DeviceProfile) -> (f64, f64) {
    let ppi = f64::from(profile.ppi.max(1));
    (
        f64::from(profile.width) * 72.0 / ppi,
        f64::from(profile.height) * 72.0 / ppi,
    )
}

/// Converte a imagem para PNG em tons de cinza, reduzida para caber na área útil (em pixels do
/// aparelho). Devolve os bytes e o tamanho em pontos.
fn prepare_image(
    bytes: &[u8],
    max_w_pt: f64,
    max_h_pt: f64,
    ppi: f64,
) -> Option<(Vec<u8>, f64, f64)> {
    let img = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let gray: GrayImage = img.to_luma8();
    let (w, h) = (
        f64::from(gray.width().max(1)),
        f64::from(gray.height().max(1)),
    );
    // Tamanho natural considerando a densidade do aparelho; nunca maior que a área útil.
    let natural_w = w * 72.0 / ppi;
    let natural_h = h * 72.0 / ppi;
    let scale = f64::min(1.0, f64::min(max_w_pt / natural_w, max_h_pt / natural_h));
    // Imagens pequenas (ícones) mantêm o tamanho; grandes são reduzidas para caber.
    let (wpt, hpt) = if natural_w < max_w_pt * 0.5 && scale >= 1.0 {
        (natural_w, natural_h)
    } else {
        let fit = f64::min(max_w_pt / natural_w, max_h_pt / natural_h);
        (
            natural_w * fit.min(scale.max(fit)),
            natural_h * fit.min(scale.max(fit)),
        )
    };
    let px_w = ((wpt * ppi / 72.0) * 2.0).round().clamp(1.0, w) as u32;
    let px_h = ((hpt * ppi / 72.0) * 2.0).round().clamp(1.0, h) as u32;
    let resized = if (px_w, px_h) == gray.dimensions() {
        gray
    } else {
        image::imageops::resize(&gray, px_w, px_h, image::imageops::FilterType::Lanczos3)
    };
    let mut out = Cursor::new(Vec::new());
    resized.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some((out.into_inner(), wpt, hpt))
}

struct Built {
    world: DocWorld,
    chapters: Vec<String>,
}

fn build(doc: &FlowDocument, profile: &DeviceProfile, text: &TextOptions) -> Result<Built> {
    let t = text.sanitized();
    let (pw, ph) = page_points(profile);
    let margin = f64::from(t.margin_mm) * 72.0 / 25.4;
    let content_w = (pw - 2.0 * margin).max(20.0);
    let content_h = (ph - 2.0 * margin).max(20.0);
    let ppi = f64::from(profile.ppi.max(1));
    let lang = lang_code(&doc.metadata);
    let leading = (f64::from(t.line_height) - 1.0).max(0.1) + 0.35;
    let heading_sizes: Vec<String> = HEADING_SCALE
        .iter()
        .map(|k| format!("{:.2}pt", f64::from(t.font_size) * k))
        .collect();

    let mut src = String::new();
    src.push_str(&format!(
        "#set page(width: {pw:.3}pt, height: {ph:.3}pt, margin: {margin:.3}pt, numbering: none)\n\
#set text(font: ({fonts}), size: {size:.2}pt, lang: {lang}, hyphenate: {hyph})\n\
#set par(justify: {justify}, leading: {leading:.3}em, spacing: {spacing:.3}em)\n\
#show heading: it => block(above: 1.2em, below: 0.8em, breakable: false, sticky: true, {{\n\
  set par(justify: false)\n\
  set text(weight: \"regular\", size: ({hsizes},).at(calc.min(it.level, 6) - 1), hyphenate: false)\n\
  it.body\n\
}})\n",
        fonts = font_family(t.font),
        size = t.font_size,
        lang = lit(&lang),
        hyph = t.hyphenate,
        justify = t.align != TextAlign::Left,
        spacing = leading + 0.3,
        hsizes = heading_sizes.join(", "),
    ));
    if let Some(title) = &doc.metadata.title {
        src.push_str(&format!("#set document(title: {})\n", lit(title)));
    }
    if !doc.metadata.authors.is_empty() {
        let authors: Vec<String> = doc.metadata.authors.iter().map(|a| lit(a)).collect();
        src.push_str(&format!(
            "#set document(author: ({},))\n",
            authors.join(", ")
        ));
    }

    let mut files = HashMap::new();
    let mut chapters = Vec::new();
    let mut image_n = 0usize;
    let mut started = false;

    if let Some(cover) = &doc.cover
        && let Some((png, _, _)) = prepare_image(&cover.bytes, pw, ph, ppi)
    {
        files.insert(file_id("/capa.png")?, Bytes::new(png));
        src.push_str(
            "#page(margin: 0pt, align(center + horizon, image(\"/capa.png\", width: 100%, height: 100%, fit: \"contain\")))\n",
        );
    }

    for block in &doc.blocks {
        match block {
            Block::Heading { level, text } => {
                let level = (*level).clamp(1, 6);
                let body = format!("text(weight: \"bold\", {})", lit(text));
                if level <= 2 {
                    if started {
                        src.push_str("#pagebreak(weak: true)\n");
                    }
                    chapters.push(text.clone());
                    src.push_str(&format!(
                        "#heading(level: {level}, {body}) <{CHAPTER_LABEL}>\n\n"
                    ));
                } else {
                    src.push_str(&format!("#heading(level: {level}, {body})\n\n"));
                }
                started = true;
            }
            Block::Text(tb) => {
                let content = spans_expr(&tb.spans);
                match tb.heading {
                    Some(level) => {
                        let level = level.clamp(1, 6);
                        let mut h = format!("#heading(level: {level}, {content})");
                        if tb.chapter {
                            if started {
                                src.push_str("#pagebreak(weak: true)\n");
                            }
                            chapters.push(tb.title());
                            h.push_str(&format!(" <{CHAPTER_LABEL}>"));
                        }
                        match tb.align {
                            Some(Align::Center) => {
                                src.push_str(&format!("#align(center)[{h}]\n\n"))
                            }
                            Some(Align::Right) => src.push_str(&format!("#align(right)[{h}]\n\n")),
                            _ => src.push_str(&format!("{h}\n\n")),
                        }
                    }
                    None if tb.code => src.push_str(&code_source(tb)),
                    None => match tb.align {
                        Some(Align::Center) => src.push_str(&format!(
                            "#align(center)[#set text(hyphenate: false)\n#par(justify: false, {content})]\n\n"
                        )),
                        Some(Align::Right) => src.push_str(&format!(
                            "#align(right)[#set text(hyphenate: false)\n#par(justify: false, {content})]\n\n"
                        )),
                        other => src.push_str(&format!(
                            "#par(justify: {}, {content})\n\n",
                            justify_body(t.align, other)
                        )),
                    },
                }
                started = true;
            }
            Block::Paragraph(text) => {
                let lines: Vec<String> = text.split('\n').map(lit).collect();
                src.push_str(&format!("#par({})\n\n", lines.join(" + linebreak() + ")));
                started = true;
            }
            Block::Image { image, .. } => {
                if let Some((png, wpt, hpt)) =
                    prepare_image(&image.bytes, content_w, content_h * 0.95, ppi)
                {
                    image_n += 1;
                    let name = format!("/img{image_n}.png");
                    files.insert(file_id(&name)?, Bytes::new(png));
                    src.push_str(&format!(
                        "#align(center, image({}, width: {wpt:.2}pt, height: {hpt:.2}pt))\n\n",
                        lit(&name)
                    ));
                    started = true;
                }
            }
            Block::Facsimile(block) => {
                let width = (content_w * ppi / 72.0).round().max(16.0) as u32;
                let pitch = f64::from(t.font_size) * ppi / 72.0 * FACSIMILE_PITCH;
                src.push_str("#v(0.8em, weak: true)\n");
                for strip in facsimile::compose(block, width, pitch as f32) {
                    let mut png = Cursor::new(Vec::new());
                    if strip
                        .image
                        .write_to(&mut png, image::ImageFormat::Png)
                        .is_err()
                    {
                        continue;
                    }
                    image_n += 1;
                    let name = format!("/img{image_n}.png");
                    files.insert(file_id(&name)?, Bytes::new(png.into_inner()));
                    src.push_str(&format!(
                        "#block(above: {}, below: 0pt, image({}, width: {content_w:.3}pt))\n",
                        if strip.gap { "0.7em" } else { "0pt" },
                        lit(&name)
                    ));
                }
                src.push_str("#v(0.8em, weak: true)\n\n");
                started = true;
            }
            Block::PageBreak => {
                if started {
                    src.push_str("#pagebreak(weak: true)\n");
                }
            }
        }
    }
    if !started && doc.cover.is_none() {
        src.push_str("#par(\" \")\n");
    }

    let main = Source::new(file_id("/main.typ")?, src);
    Ok(Built {
        world: DocWorld { main, files },
        chapters,
    })
}

fn compile(world: &DocWorld) -> Result<PagedDocument> {
    let warned = typst::compile::<PagedDocument>(world);
    warned.output.map_err(|errors| {
        let msgs: Vec<String> = errors
            .iter()
            .take(3)
            .map(|e| e.message.to_string())
            .collect();
        CoreError::Layout(msgs.join("; "))
    })
}

/// Documento paginado pelo typst, renderizado página a página.
pub struct TypstPages {
    doc: PagedDocument,
    metadata: Metadata,
    chapters: Vec<Chapter>,
}

impl PagedSource for TypstPages {
    fn page_count(&self) -> usize {
        self.doc.pages().len()
    }

    fn metadata(&self) -> Metadata {
        self.metadata.clone()
    }

    fn chapters(&self) -> Vec<Chapter> {
        self.chapters.clone()
    }

    fn is_laid_out(&self) -> bool {
        true
    }

    fn render_page(&mut self, index: usize, hint: RenderHint) -> Result<PageImage> {
        let page = self
            .doc
            .pages()
            .get(index)
            .ok_or_else(|| CoreError::corrupt(format!("página {} inexistente", index + 1)))?;
        let size = page.frame.size();
        let (wpt, hpt) = (size.x.to_pt().max(1.0), size.y.to_pt().max(1.0));
        let ppp = f64::min(
            f64::from(hint.max_width) / wpt,
            f64::from(hint.max_height) / hpt,
        );
        let pixmap = typst_render::render(
            page,
            &typst_render::RenderOptions {
                pixel_per_pt: typst::utils::Scalar::new(ppp),
                render_bleed: false,
            },
        );
        let (w, h) = (pixmap.width(), pixmap.height());
        let data = pixmap.data();
        // RGBA pré-multiplicado sobre fundo branco → luminância.
        let img = GrayImage::from_fn(w, h, |x, y| {
            let i = ((y * w + x) * 4) as usize;
            let (r, g, b, a) = (
                data[i] as u32,
                data[i + 1] as u32,
                data[i + 2] as u32,
                data[i + 3] as u32,
            );
            let bg = 255 - a;
            let luma = (299 * (r + bg) + 587 * (g + bg) + 114 * (b + bg)) / 1000;
            image::Luma([luma.min(255) as u8])
        });
        Ok(img)
    }
}

fn chapter_pages(doc: &PagedDocument, titles: &[String]) -> Vec<Chapter> {
    let Some(label) = Label::new(typst::utils::PicoStr::intern(CHAPTER_LABEL)) else {
        return Vec::new();
    };
    let introspector = doc.introspector();
    let found = introspector.query(&Selector::Label(label));
    found
        .iter()
        .zip(titles)
        .filter_map(|(content, title)| {
            let loc = content.location()?;
            let page = introspector.page(loc)?;
            Some(Chapter {
                title: title.clone(),
                start_page: page.get() - 1,
            })
        })
        .collect()
}

/// Pagina o documento para o perfil, devolvendo uma fonte paginada.
pub fn paginate(
    doc: &FlowDocument,
    profile: &DeviceProfile,
    options: &ConvertOptions,
    cancel: &CancelToken,
) -> Result<Box<dyn PagedSource>> {
    cancel.check()?;
    let built = build(doc, profile, &options.text)?;
    let paged = compile(&built.world)?;
    cancel.check()?;
    let chapters = chapter_pages(&paged, &built.chapters);
    Ok(Box::new(TypstPages {
        doc: paged,
        metadata: doc.metadata.clone(),
        chapters,
    }))
}

/// Gera um PDF com texto pesquisável (typst-pdf) e devolve o número de páginas.
pub fn write_pdf<W: Write>(
    doc: &FlowDocument,
    profile: &DeviceProfile,
    options: &ConvertOptions,
    out: &mut W,
    cancel: &CancelToken,
) -> Result<usize> {
    cancel.check()?;
    let built = build(doc, profile, &options.text)?;
    let paged = compile(&built.world)?;
    cancel.check()?;
    let pages = paged.pages().len();
    let bytes = typst_pdf::pdf(&paged, &typst_pdf::PdfOptions::default()).map_err(|errors| {
        CoreError::Layout(
            errors
                .iter()
                .take(3)
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    out.write_all(&bytes)?;
    Ok(pages)
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
