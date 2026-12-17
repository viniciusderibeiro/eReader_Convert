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
use crate::model::{Block, Chapter, FlowDocument, Metadata, PageImage, PagedSource, RenderHint};
use crate::options::{ConvertOptions, FontFamily, TextOptions};
use crate::profile::DeviceProfile;
use crate::progress::CancelToken;

const ATKINSON: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-Regular.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-Bold.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-Italic.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegible-BoldItalic.ttf"),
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

    let mut src = String::new();
    src.push_str(&format!(
        "#set page(width: {pw:.3}pt, height: {ph:.3}pt, margin: {margin:.3}pt, numbering: none)\n\
#set text(font: ({fonts}), size: {size:.2}pt, lang: {lang}, hyphenate: {hyph})\n\
#set par(justify: {justify}, leading: {leading:.3}em, spacing: {spacing:.3}em)\n\
#show heading: it => block(above: 1.2em, below: 0.8em, breakable: false, text(weight: \"bold\", size: {hsize:.2}pt, it.body))\n",
        fonts = font_family(t.font),
        size = t.font_size,
        lang = lit(&lang),
        hyph = t.hyphenate,
        justify = t.justify,
        spacing = leading + 0.3,
        hsize = f64::from(t.font_size) * 1.25,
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
                if level <= 2 {
                    if started {
                        src.push_str("#pagebreak(weak: true)\n");
                    }
                    chapters.push(text.clone());
                    src.push_str(&format!(
                        "#heading(level: {level}, {}) <{CHAPTER_LABEL}>\n\n",
                        lit(text)
                    ));
                } else {
                    src.push_str(&format!("#heading(level: {level}, {})\n\n", lit(text)));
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
mod tests {
    use super::*;
    use crate::profile::x4_classic;

    fn doc(paragraphs: usize) -> FlowDocument {
        let mut blocks = vec![Block::Heading {
            level: 1,
            text: "Capítulo \"um\" #1 [x]".into(),
        }];
        for i in 0..paragraphs {
            blocks.push(Block::Paragraph(format!(
                "Parágrafo {i}: texto de exemplo com acentuação — ação, coração; símbolos * _ $ # \\ @ <x>."
            )));
        }
        blocks.push(Block::Heading {
            level: 2,
            text: "Capítulo dois".into(),
        });
        blocks.push(Block::Paragraph("Verso A\nVerso B".into()));
        FlowDocument {
            metadata: Metadata {
                title: Some("Teste".into()),
                language: Some("pt-BR".into()),
                ..Default::default()
            },
            cover: None,
            blocks,
        }
    }

    #[test]
    fn escapes_literals() {
        assert_eq!(lit("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }

    #[test]
    fn paginates_to_device_size_with_chapters() {
        let mut src = paginate(
            &doc(40),
            &x4_classic(),
            &ConvertOptions::default(),
            &CancelToken::new(),
        )
        .unwrap();
        assert!(src.page_count() >= 2);
        let ch = src.chapters();
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0].start_page, 0);
        assert!(ch[1].start_page > 0);
        let img = src
            .render_page(
                0,
                RenderHint {
                    max_width: 480,
                    max_height: 800,
                },
            )
            .unwrap();
        assert!(
            (479..=481).contains(&img.width()) && (799..=801).contains(&img.height()),
            "{:?}",
            img.dimensions()
        );
        assert!(
            img.pixels().any(|p| p.0[0] < 100),
            "deve haver texto escuro"
        );
    }

    #[test]
    fn larger_font_means_more_pages() {
        let small = paginate(
            &doc(30),
            &x4_classic(),
            &ConvertOptions::default(),
            &CancelToken::new(),
        )
        .unwrap()
        .page_count();
        let mut big = ConvertOptions::default();
        big.text.font_size = 16.0;
        let large = paginate(&doc(30), &x4_classic(), &big, &CancelToken::new())
            .unwrap()
            .page_count();
        assert!(large > small, "{large} > {small}");
    }

    #[test]
    fn pdf_has_text_and_pages() {
        let mut out = Vec::new();
        let n = write_pdf(
            &doc(5),
            &x4_classic(),
            &ConvertOptions::default(),
            &mut out,
            &CancelToken::new(),
        )
        .unwrap();
        assert!(n >= 1);
        assert!(out.starts_with(b"%PDF-"));
    }

    #[test]
    fn all_fonts_work() {
        for font in [
            FontFamily::Serif,
            FontFamily::SansSerif,
            FontFamily::Monospace,
        ] {
            let mut o = ConvertOptions::default();
            o.text.font = font;
            assert!(paginate(&doc(2), &x4_classic(), &o, &CancelToken::new()).is_ok());
        }
        assert!(fonts().book.contains_family("atkinson hyperlegible"));
    }
}
