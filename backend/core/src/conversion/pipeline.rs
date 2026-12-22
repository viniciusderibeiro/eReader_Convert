//! Orquestração: entrada → modelo intermediário → saída.
//!
//! - Paginado → paginado: renderiza, processa (em paralelo, em blocos pequenos) e grava página a
//!   página.
//! - Texto → paginado: diagramação (typst) gera uma fonte paginada e segue o caminho acima; para
//!   PDF, o typst gera o PDF diretamente, com texto pesquisável.
//! - Paginado → texto: texto embutido do PDF ou OCR.
//! - Texto → texto: direto.

use image::GrayImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use crate::bmp::{self, BmpSource};
use crate::error::{CoreError, Result};
use crate::format::{self, Format};
use crate::hash;
use crate::imaging::{self, Depth, ImageOptions, Orientation, SUPERSAMPLE, Split};
use crate::limits::Limits;
use crate::model::{Content, FlowDocument, Metadata, PagedSource, RenderHint};
use crate::options::{ConvertOptions, PdfLayout};
use crate::output::{self, ConflictPolicy, OutputSet};
use crate::pdf::{PdfPageWriter, PdfSource};
use crate::profile::DeviceProfile;
use crate::progress::{CancelToken, Progress, ProgressSink, Stage};
use crate::xtc::{ContainerKind, XtcInfo, XtcReader, XtcWriter};
use crate::{epub, layout, ocr, txt};

/// Aviso exibido antes ou depois da conversão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub code: String,
    pub message: String,
}

impl Warning {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Documento aberto.
pub struct OpenedDocument {
    pub format: Format,
    pub content: Content,
    pub warnings: Vec<Warning>,
}

/// Abre as entradas. Vários arquivos só são aceitos quando todos são BMP (um documento, na ordem
/// recebida).
pub fn open_document(
    inputs: &[PathBuf],
    password: Option<&str>,
    limits: &Limits,
) -> Result<OpenedDocument> {
    let first = inputs
        .first()
        .ok_or_else(|| CoreError::corrupt("nenhum arquivo informado"))?;
    let detected = format::detect_file(first, limits)?;
    if inputs.len() > 1 {
        for p in &inputs[1..] {
            if format::detect_file(p, limits)?.format != Format::Bmp {
                return Err(CoreError::UnsupportedConversion(
                    "apenas arquivos BMP podem ser combinados em um documento".into(),
                ));
            }
        }
        if detected.format != Format::Bmp {
            return Err(CoreError::UnsupportedConversion(
                "apenas arquivos BMP podem ser combinados em um documento".into(),
            ));
        }
    }
    let mut warnings = Vec::new();
    let content = match detected.format {
        Format::Pdf => Content::Paged(Box::new(PdfSource::open(first, password, limits)?)),
        Format::Xtc | Format::Xtch => Content::Paged(Box::new(XtcReader::open(first, limits)?)),
        Format::Bmp => Content::Paged(Box::new(BmpSource::open(inputs.to_vec(), limits)?)),
        Format::Txt => {
            let (doc, w) = txt::read(first, limits)?;
            warnings.extend(w);
            Content::Flow(doc)
        }
        Format::Epub => {
            let (doc, w) = epub::read(first, limits)?;
            warnings.extend(w);
            Content::Flow(doc)
        }
    };
    Ok(OpenedDocument {
        format: detected.format,
        content,
        warnings,
    })
}

/// Informações exibidas na fila.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: PathBuf,
    pub format: Format,
    pub size: u64,
    pub pages: Option<usize>,
    pub title: Option<String>,
    pub needs_password: bool,
    pub has_text: Option<bool>,
}

/// Valida o arquivo e coleta dados básicos sem convertê-lo.
pub fn inspect(path: &Path, password: Option<&str>, limits: &Limits) -> Result<FileInfo> {
    let detected = format::detect_file(path, limits)?;
    let mut info = FileInfo {
        path: path.to_path_buf(),
        format: detected.format,
        size: detected.size,
        pages: None,
        title: None,
        needs_password: false,
        has_text: None,
    };
    match open_document(&[path.to_path_buf()], password, limits) {
        Ok(doc) => match doc.content {
            Content::Paged(mut p) => {
                info.pages = Some(p.page_count());
                info.title = p.metadata().title;
                if p.may_have_text() {
                    info.has_text = Some(source_has_text(p.as_mut())?);
                } else {
                    info.has_text = Some(false);
                }
            }
            Content::Flow(f) => {
                info.title = f.metadata.title.clone();
                info.has_text = Some(f.has_text());
            }
        },
        Err(CoreError::PasswordRequired) => info.needs_password = true,
        Err(e) => return Err(e),
    }
    Ok(info)
}

/// Amostra até 5 páginas para decidir se há texto embutido.
fn source_has_text(source: &mut dyn PagedSource) -> Result<bool> {
    let n = source.page_count();
    let samples = [0, n / 4, n / 2, 3 * n / 4, n.saturating_sub(1)];
    for i in samples {
        if i < n && source.page_text(i)?.is_some_and(|t| t.trim().len() > 20) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Avisos sobre perdas inerentes e dependência de OCR, a mostrar antes de converter.
pub fn plan_warnings(
    source: Format,
    source_has_text: Option<bool>,
    options: &ConvertOptions,
) -> Vec<Warning> {
    let target = options.target;
    let mut w = Vec::new();
    let flow_target = !target.is_paged();
    if flow_target && source.is_paged() {
        let needs_ocr = match source {
            Format::Pdf => source_has_text != Some(true),
            _ => true,
        };
        if needs_ocr {
            w.push(Warning::new(
                "ocr",
                "O texto será reconhecido por OCR (português e inglês) e pode conter erros.",
            ));
        }
        w.push(Warning::new(
            "layout_lost",
            "A diagramação original (colunas, tabelas e posição das imagens) não é preservada.",
        ));
    }
    if source == Format::Pdf && target.is_paged() && options.pdf_layout == PdfLayout::Reflow {
        w.push(if source_has_text == Some(false) {
            Warning::new(
                "pdf_no_text",
                "O PDF não tem texto para refluir: as páginas serão mantidas como imagem.",
            )
        } else {
            Warning::new(
                "pdf_reflow",
                "O texto será diagramado de novo para a tela; tabelas e colunas podem mudar de disposição. Para manter as páginas como no original, escolha \"Página inteira\".",
            )
        });
    }
    if source == Format::Epub && target.is_paged() {
        w.push(Warning::new(
            "layout_simplified",
            "A diagramação do EPUB será simplificada (estilos CSS, tabelas e notas não são mantidos).",
        ));
    }
    if source == Format::Epub && target == Format::Txt {
        w.push(Warning::new(
            "images_lost",
            "Imagens e formatação não existem em TXT.",
        ));
    }
    if matches!(source, Format::Pdf | Format::Bmp | Format::Epub) && target.is_paged() {
        let depth = options.effective_depth();
        let msg = match depth {
            Depth::Mono => "As cores serão convertidas para preto e branco (1 bit).",
            Depth::Gray4 => "As cores serão convertidas para 4 tons de cinza.",
            Depth::Gray8 => "As cores serão convertidas para tons de cinza.",
        };
        w.push(Warning::new("colors_lost", msg));
    }
    if source == Format::Xtc && target != Format::Xtc && target.is_paged() {
        w.push(Warning::new(
            "tones_not_recovered",
            "A origem tem apenas preto e branco; tons perdidos não são recuperados.",
        ));
    }
    if source == Format::Xtch && target == Format::Xtc {
        w.push(Warning::new(
            "tones_reduced",
            "Os 4 tons de cinza serão reduzidos a preto e branco.",
        ));
    }
    if target == Format::Pdf && source.is_paged() && source != Format::Pdf {
        w.push(Warning::new(
            "pdf_image_only",
            "O PDF gerado conterá as páginas como imagens; o texto não será pesquisável (a origem não tem camada de texto).",
        ));
    }
    w
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    /// Um arquivo, ou vários BMPs que formam um documento (na ordem desejada).
    pub inputs: Vec<PathBuf>,
    /// Pasta de destino; padrão: pasta do primeiro arquivo.
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    /// Nome-base da saída; padrão: nome da origem.
    #[serde(default)]
    pub output_stem: Option<String>,
    pub profile: DeviceProfile,
    #[serde(default)]
    pub options: ConvertOptions,
    #[serde(default)]
    pub conflict: ConflictPolicy,
    #[serde(default)]
    pub limits: Limits,
    /// Senha do PDF, mantida só em memória.
    #[serde(default, skip_serializing)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputInfo {
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertReport {
    pub source_format: Format,
    pub target: Format,
    pub sources: Vec<OutputInfo>,
    pub outputs: Vec<OutputInfo>,
    pub pages: usize,
    pub skipped: bool,
    pub warnings: Vec<Warning>,
    pub elapsed_ms: u64,
}

/// Pool limitado ao hardware; `None` se não puder ser criado (processa na thread atual).
fn thread_pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2);
        // Deixa um núcleo livre para a interface e limita o uso de memória.
        let threads = cpus.saturating_sub(1).clamp(1, 8);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("conv-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

/// PDF com texto vira documento refluível (títulos, estilos, imagens e fontes), salvo quando o
/// usuário pediu a página inteira. Para destinos de texto (EPUB, TXT) a extração é sempre tentada.
/// Origens sem texto suficiente continuam paginadas.
pub fn prepare_content(
    content: Content,
    options: &ConvertOptions,
    cancel: &CancelToken,
) -> Result<Content> {
    match content {
        Content::Paged(mut p)
            if p.may_have_text()
                && (options.pdf_layout == PdfLayout::Reflow || !options.target.is_paged()) =>
        {
            Ok(match p.reflow(cancel)? {
                Some(doc) => Content::Flow(doc),
                None => Content::Paged(p),
            })
        }
        other => Ok(other),
    }
}

/// Conteúdo como páginas; texto refluível é diagramado para o aparelho.
pub fn into_pages(
    content: Content,
    profile: &DeviceProfile,
    options: &ConvertOptions,
    cancel: &CancelToken,
) -> Result<Box<dyn PagedSource>> {
    match content {
        Content::Paged(p) => Ok(p),
        Content::Flow(f) => layout::paginate(&f, profile, options, cancel),
    }
}

/// Maior ampliação da renderização base ao recortar ou dividir páginas (limita o uso de memória).
const MAX_RERENDER: f64 = 3.0;

/// Opções de imagem que fazem sentido para a origem. Páginas prontas para o aparelho não são
/// recortadas, divididas nem realçadas de novo, o que só as degradaria.
fn image_options(src: &dyn PagedSource, options: &ConvertOptions) -> ImageOptions {
    let mut o = options.image.sanitized();
    if src.is_laid_out() {
        o.orientation = Orientation::Portrait;
        o.crop_margins = false;
        o.split = Split::None;
    }
    if src.is_reduced_palette().is_some() {
        o.crop_margins = false;
        o.enhance = false;
        o.sharpen = 0.0;
    }
    o
}

/// Telas geradas a partir de uma fonte paginada: uma por página ou várias faixas por página vertical.
/// É o mesmo caminho na conversão e na pré-visualização.
pub struct ScreenPlan {
    image: ImageOptions,
    width: u32,
    height: u32,
    depth: Depth,
    /// Primeira tela de cada página de origem; o último item é o total de telas.
    starts: Vec<usize>,
}

impl ScreenPlan {
    pub fn new(
        src: &mut dyn PagedSource,
        profile: &DeviceProfile,
        options: &ConvertOptions,
    ) -> Result<Self> {
        let image = image_options(src, options);
        let mut starts = Vec::with_capacity(src.page_count() + 1);
        let mut total = 0;
        for i in 0..src.page_count() {
            starts.push(total);
            let mut parts = 1;
            if image.split != Split::None {
                let (w, h) = src.page_size(i)?;
                // Páginas largas já aproveitam a tela deitada.
                if h > w {
                    parts = image.split.parts();
                }
            }
            total += parts as usize;
        }
        starts.push(total);
        Ok(Self {
            image,
            width: profile.width,
            height: profile.height,
            depth: options.effective_depth(),
            starts,
        })
    }

    /// Total de telas de saída.
    pub fn screen_count(&self) -> usize {
        self.starts.last().copied().unwrap_or(0)
    }

    fn parts(&self, page: usize) -> u32 {
        (self.starts[page + 1] - self.starts[page]) as u32
    }

    /// Página de origem e faixa correspondentes a uma tela.
    fn locate(&self, screen: usize) -> (usize, usize) {
        let page = self
            .starts
            .partition_point(|&s| s <= screen)
            .saturating_sub(1);
        (page, screen - self.starts[page])
    }

    /// Renderiza com pelo menos o dobro da resolução final (supersampling). Se o recorte ou a divisão
    /// ampliarem a página, a origem vetorial é renderizada de novo, maior: o segundo valor.
    fn render_source(
        &self,
        src: &mut dyn PagedSource,
        page: usize,
    ) -> Result<(GrayImage, Option<GrayImage>)> {
        let side = self.width.max(self.height) * SUPERSAMPLE;
        let hint = |factor: f64| {
            let side = (f64::from(side) * factor).ceil() as u32;
            RenderHint {
                max_width: side,
                max_height: side,
            }
        };
        let base = src.render_page(page, hint(1.0))?;
        if !src.is_scalable() {
            return Ok((base, None));
        }
        let scale = imaging::screen_scale(
            &base,
            self.width,
            self.height,
            &self.image,
            self.parts(page),
        );
        let factor = (scale * f64::from(SUPERSAMPLE)).min(MAX_RERENDER);
        if factor <= 1.0 {
            return Ok((base, None));
        }
        match src.render_page(page, hint(factor)) {
            Ok(larger) => Ok((base, Some(larger))),
            // Limite de tamanho configurado pelo usuário: vale a renderização base.
            Err(CoreError::LimitExceeded(_)) => Ok((base, None)),
            Err(e) => Err(e),
        }
    }

    fn process(&self, img: &GrayImage, page: usize) -> Vec<GrayImage> {
        imaging::process(
            img,
            self.width,
            self.height,
            self.depth,
            &self.image,
            self.parts(page),
        )
    }

    /// Página original e tela processada exatamente como na conversão (pré-visualização).
    pub fn preview(
        &self,
        src: &mut dyn PagedSource,
        screen: usize,
    ) -> Result<(GrayImage, GrayImage)> {
        if screen >= self.screen_count() {
            return Err(CoreError::corrupt(format!(
                "página {} inexistente",
                screen + 1
            )));
        }
        let (page, part) = self.locate(screen);
        let (base, larger) = self.render_source(src, page)?;
        let mut screens = self.process(larger.as_ref().unwrap_or(&base), page);
        Ok((base, screens.swap_remove(part)))
    }
}

/// Destino de páginas processadas.
trait PageSink {
    fn write(&mut self, set: &mut OutputSet, img: &GrayImage, text: Option<&str>) -> Result<()>;
    fn finish(self: Box<Self>) -> Result<()>;
}

fn close_file(w: BufWriter<File>) -> Result<()> {
    let f = w.into_inner().map_err(|e| CoreError::Io(e.into_error()))?;
    f.sync_all()?;
    Ok(())
}

struct XtcSink(XtcWriter<BufWriter<File>>);
impl PageSink for XtcSink {
    fn write(&mut self, _: &mut OutputSet, img: &GrayImage, _: Option<&str>) -> Result<()> {
        self.0.write_page(img)
    }
    fn finish(self: Box<Self>) -> Result<()> {
        close_file(self.0.finish()?)
    }
}

struct PdfSink(PdfPageWriter<BufWriter<File>>);
impl PageSink for PdfSink {
    fn write(&mut self, _: &mut OutputSet, img: &GrayImage, text: Option<&str>) -> Result<()> {
        self.0.write_page(img, text)
    }
    fn finish(self: Box<Self>) -> Result<()> {
        close_file(self.0.finish()?)
    }
}

struct BmpSink {
    targets: Vec<PathBuf>,
    next: usize,
}
impl PageSink for BmpSink {
    fn write(&mut self, set: &mut OutputSet, img: &GrayImage, _: Option<&str>) -> Result<()> {
        let target = self
            .targets
            .get(self.next)
            .ok_or_else(|| CoreError::corrupt("mais páginas que o previsto"))?;
        let mut w = set.create(target)?;
        bmp::write_gray_bmp(&mut w, img)?;
        w.flush()?;
        close_file(w)?;
        self.next += 1;
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<()> {
        Ok(())
    }
}

fn output_names(target: Format, stem: &str, pages: usize) -> Vec<String> {
    match target {
        Format::Bmp => bmp::output_names(stem, pages),
        other => vec![format!("{stem}.{}", other.extension())],
    }
}

fn default_stem(inputs: &[PathBuf], meta: &Metadata) -> String {
    let from_file = |p: &PathBuf| p.file_stem().map(|s| s.to_string_lossy().into_owned());
    if inputs.len() > 1 {
        return meta
            .title
            .clone()
            .or_else(|| from_file(&inputs[0]))
            .unwrap_or_default();
    }
    inputs.first().and_then(from_file).unwrap_or_default()
}

/// Converte conforme o pedido. O original nunca é alterado; em falha ou cancelamento, apenas os
/// temporários desta conversão são apagados.
pub fn convert(
    req: &ConvertRequest,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<ConvertReport> {
    let started = Instant::now();
    req.limits.validate()?;
    req.profile.validate()?;
    let target = req.options.target;
    req.profile.ensure_allows(target)?;
    let cancel = cancel.with_timeout(req.limits.timeout());

    progress.report(Progress {
        stage: Stage::Validating,
        done: 0,
        total: 1,
    });
    let mut sources = Vec::with_capacity(req.inputs.len());
    for p in &req.inputs {
        cancel.check()?;
        let meta = std::fs::metadata(p)?;
        sources.push(OutputInfo {
            path: p.clone(),
            sha256: hash::sha256_file(p)?,
            bytes: meta.len(),
        });
    }

    progress.report(Progress {
        stage: Stage::Reading,
        done: 0,
        total: 1,
    });
    let opened = open_document(&req.inputs, req.password.as_deref(), &req.limits)?;
    cancel.check()?;
    let source_format = opened.format;
    let mut warnings = opened.warnings;
    let content = prepare_content(opened.content, &req.options, &cancel)?;

    let has_text = match &content {
        Content::Flow(f) => Some(f.has_text()),
        Content::Paged(_) => None,
    };
    warnings.extend(plan_warnings(source_format, has_text, &req.options));

    let out_dir = match &req.output_dir {
        Some(d) => d.clone(),
        None => req.inputs[0]
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| CoreError::NotFound(req.inputs[0].clone()))?,
    };
    if !out_dir.is_dir() {
        return Err(CoreError::NotFound(out_dir));
    }

    let mut set = OutputSet::new();
    let pages;
    let skipped;
    match (content, target.is_paged()) {
        (Content::Paged(mut src), true) => {
            let stem = req
                .output_stem
                .clone()
                .unwrap_or_else(|| default_stem(&req.inputs, &src.metadata()));
            let plan = ScreenPlan::new(src.as_mut(), &req.profile, &req.options)?;
            match resolve(&out_dir, &stem, target, plan.screen_count(), req)? {
                None => (pages, skipped) = (0, true),
                Some(targets) => {
                    pages = write_paged(
                        src.as_mut(),
                        &plan,
                        &targets,
                        &mut set,
                        req,
                        progress,
                        &cancel,
                    )?;
                    skipped = false;
                }
            }
        }
        (Content::Flow(doc), true) => {
            let stem = req
                .output_stem
                .clone()
                .unwrap_or_else(|| default_stem(&req.inputs, &doc.metadata));
            progress.report(Progress {
                stage: Stage::Layout,
                done: 0,
                total: 1,
            });
            if target == Format::Pdf {
                let targets = resolve(&out_dir, &stem, target, 1, req)?;
                match targets {
                    None => (pages, skipped) = (0, true),
                    Some(t) => {
                        let mut w = set.create(&t[0])?;
                        pages =
                            layout::write_pdf(&doc, &req.profile, &req.options, &mut w, &cancel)?;
                        w.flush()?;
                        close_file(w)?;
                        skipped = false;
                    }
                }
            } else {
                let mut src = layout::paginate(&doc, &req.profile, &req.options, &cancel)?;
                let plan = ScreenPlan::new(src.as_mut(), &req.profile, &req.options)?;
                match resolve(&out_dir, &stem, target, plan.screen_count(), req)? {
                    None => (pages, skipped) = (0, true),
                    Some(targets) => {
                        pages = write_paged(
                            src.as_mut(),
                            &plan,
                            &targets,
                            &mut set,
                            req,
                            progress,
                            &cancel,
                        )?;
                        skipped = false;
                    }
                }
            }
        }
        (content, false) => {
            let stem = req.output_stem.clone().unwrap_or_else(|| {
                let meta = match &content {
                    Content::Flow(d) => d.metadata.clone(),
                    Content::Paged(p) => p.metadata(),
                };
                default_stem(&req.inputs, &meta)
            });
            match resolve(&out_dir, &stem, target, 1, req)? {
                None => (pages, skipped) = (0, true),
                Some(t) => {
                    let (doc, page_total, w) = match content {
                        Content::Flow(d) => (d, 0, Vec::new()),
                        Content::Paged(mut p) => {
                            let n = p.page_count();
                            let (d, w) =
                                paged_to_flow(p.as_mut(), &req.options, progress, &cancel)?;
                            (d, n, w)
                        }
                    };
                    warnings.extend(w);
                    cancel.check()?;
                    progress.report(Progress {
                        stage: Stage::Writing,
                        done: 0,
                        total: 1,
                    });
                    let mut out = set.create(&t[0])?;
                    match target {
                        Format::Txt => txt::write(&doc, &mut out)?,
                        Format::Epub => epub::write(&doc, &mut out)?,
                        _ => return Err(CoreError::UnsupportedConversion(target.label().into())),
                    }
                    out.flush()?;
                    close_file(out)?;
                    pages = page_total;
                    skipped = false;
                }
            }
        }
    }

    cancel.check()?;
    progress.report(Progress {
        stage: Stage::Finalizing,
        done: 0,
        total: 1,
    });
    let committed = set.commit()?;
    let mut outputs = Vec::with_capacity(committed.len());
    for p in committed {
        let bytes = std::fs::metadata(&p)?.len();
        outputs.push(OutputInfo {
            sha256: hash::sha256_file(&p)?,
            path: p,
            bytes,
        });
    }
    progress.report(Progress {
        stage: Stage::Finalizing,
        done: 1,
        total: 1,
    });

    Ok(ConvertReport {
        source_format,
        target,
        sources,
        outputs,
        pages,
        skipped,
        warnings,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn resolve(
    dir: &Path,
    stem: &str,
    target: Format,
    pages: usize,
    req: &ConvertRequest,
) -> Result<Option<Vec<PathBuf>>> {
    output::resolve_group(dir, stem, req.conflict, &req.inputs, |s| {
        output_names(target, s, pages)
    })
}

fn write_paged(
    src: &mut dyn PagedSource,
    plan: &ScreenPlan,
    targets: &[PathBuf],
    set: &mut OutputSet,
    req: &ConvertRequest,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<usize> {
    let page_total = src.page_count();
    let total = plan.screen_count();
    req.limits.check_pages(total)?;
    let target = req.options.target;
    let profile = &req.profile;
    let depth = req.options.effective_depth();
    let metadata = src.metadata();
    let mut chapters = if req.options.include_chapters {
        src.chapters()
    } else {
        Vec::new()
    };
    // Os capítulos apontam para páginas de origem; na saída, para a primeira tela delas.
    for c in &mut chapters {
        c.start_page = plan.starts[c.start_page.min(page_total)];
    }

    let mut sink: Box<dyn PageSink> = match target {
        Format::Xtc | Format::Xtch => {
            let kind = if target == Format::Xtc {
                ContainerKind::Xtc
            } else {
                ContainerKind::Xtch
            };
            let info = XtcInfo {
                metadata,
                chapters,
                ..Default::default()
            };
            Box::new(XtcSink(XtcWriter::begin(
                set.create(&targets[0])?,
                kind,
                total,
                &info,
            )?))
        }
        Format::Pdf => Box::new(PdfSink(PdfPageWriter::begin(
            set.create(&targets[0])?,
            total,
            depth,
            profile.ppi,
            metadata,
            chapters,
        )?)),
        Format::Bmp => Box::new(BmpSink {
            targets: targets.to_vec(),
            next: 0,
        }),
        other => return Err(CoreError::UnsupportedConversion(other.label().into())),
    };

    let want_text = target == Format::Pdf && src.may_have_text();
    let pool = thread_pool();
    let chunk = pool.map_or(1, |p| p.current_num_threads().max(1));
    let mut done = 0;
    progress.report(Progress {
        stage: Stage::Rendering,
        done,
        total,
    });
    let mut first = 0;
    while first < page_total {
        let end = (first + chunk).min(page_total);
        let mut raw = Vec::with_capacity(end - first);
        for i in first..end {
            cancel.check()?;
            let (base, larger) = plan.render_source(src, i)?;
            let text = if want_text { src.page_text(i)? } else { None };
            raw.push((i, larger.unwrap_or(base), text));
        }
        let process = |(i, img, _): &(usize, GrayImage, Option<String>)| plan.process(img, *i);
        let processed: Vec<Vec<GrayImage>> = match pool {
            Some(pool) => pool.install(|| raw.par_iter().map(process).collect()),
            None => raw.iter().map(process).collect(),
        };
        for (screens, (_, _, text)) in processed.iter().zip(&raw) {
            for (part, img) in screens.iter().enumerate() {
                cancel.check()?;
                // Com a página dividida, o texto pesquisável fica na primeira faixa.
                sink.write(set, img, text.as_deref().filter(|_| part == 0))?;
                done += 1;
                progress.report(Progress {
                    stage: Stage::Rendering,
                    done,
                    total,
                });
            }
        }
        first = end;
    }
    progress.report(Progress {
        stage: Stage::Writing,
        done: total,
        total,
    });
    sink.finish()?;
    Ok(total)
}

/// Extrai o texto de uma fonte paginada: texto embutido quando houver, OCR nas demais páginas.
fn paged_to_flow(
    src: &mut dyn PagedSource,
    options: &ConvertOptions,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<(FlowDocument, Vec<Warning>)> {
    let total = src.page_count();
    let mut pages: Vec<Option<String>> = Vec::with_capacity(total);
    let mut need_ocr = Vec::new();
    for i in 0..total {
        cancel.check()?;
        let text = src.page_text(i)?.filter(|t| !t.trim().is_empty());
        if text.is_none() {
            need_ocr.push(i);
        }
        pages.push(text);
        progress.report(Progress {
            stage: Stage::Reading,
            done: i + 1,
            total,
        });
    }
    let mut warnings = Vec::new();
    if !need_ocr.is_empty() {
        if !options.ocr.enabled {
            return Err(CoreError::OcrUnavailable(
                "a origem não tem texto e o OCR está desativado".into(),
            ));
        }
        let engine = ocr::Tesseract::locate()?;
        let hint = RenderHint {
            max_width: 3000,
            max_height: 3000,
        };
        for (n, &i) in need_ocr.iter().enumerate() {
            cancel.check()?;
            let img = src.render_page(i, hint)?;
            pages[i] = Some(engine.recognize(&img, &options.ocr.languages, cancel)?);
            progress.report(Progress {
                stage: Stage::Ocr,
                done: n + 1,
                total: need_ocr.len(),
            });
        }
        warnings.push(Warning::new(
            "ocr_used",
            format!(
                "{} página(s) passaram por OCR; revise o texto.",
                need_ocr.len()
            ),
        ));
    }
    let mut doc = FlowDocument {
        metadata: src.metadata(),
        ..Default::default()
    };
    let chapters = src.chapters();
    for (i, text) in pages.into_iter().enumerate() {
        if let Some(c) = chapters.iter().find(|c| c.start_page == i) {
            doc.blocks.push(crate::model::Block::Heading {
                level: 1,
                text: c.title.clone(),
            });
        }
        if let Some(t) = text {
            doc.blocks.extend(
                txt::paragraphs(&t)
                    .into_iter()
                    .map(crate::model::Block::Paragraph),
            );
        }
    }
    Ok((doc, warnings))
}

#[cfg(test)]
#[path = "pipeline_test.rs"]
mod tests;
