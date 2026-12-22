//! Inspeção, pré-visualização e conversão. O progresso vai em NDJSON: uma linha JSON por evento,
//! terminando em `done` ou `error`.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use ereader_core::layout;
use ereader_core::model::{Content, FlowDocument, PagedSource};
use ereader_core::output::ConflictPolicy;
use ereader_core::pipeline::{self, ConvertReport, ConvertRequest, ScreenPlan, Warning};
use ereader_core::profile::DeviceProfile;
use ereader_core::progress::{CancelToken, Progress};
use ereader_core::{ConvertOptions, CoreError, Format, Limits};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

use crate::api::{Shared, blocking};
use crate::error::{ApiError, ApiResult};
use crate::files::Kind;
use crate::storage::{FileRef, HistoryEntry, HistoryStatus};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
pub struct InspectRequest {
    #[serde(default)]
    password: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    format: Format,
    size: u64,
    pages: Option<usize>,
    title: Option<String>,
    needs_password: bool,
    has_text: Option<bool>,
}

pub async fn inspect(
    State(state): State<Shared>,
    Path(id): Path<Uuid>,
    Json(body): Json<InspectRequest>,
) -> ApiResult<Json<FileInfo>> {
    let limits = state.settings().limits;
    blocking(move || {
        let path = state.files.upload(id)?;
        let info = pipeline::inspect(&path, body.password.as_deref(), &limits)?;
        Ok(Json(FileInfo {
            format: info.format,
            size: info.size,
            pages: info.pages,
            title: info.title,
            needs_password: info.needs_password,
            has_text: info.has_text,
        }))
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarningsRequest {
    source: Format,
    has_text: Option<bool>,
    options: ConvertOptions,
}

pub async fn warnings(Json(body): Json<WarningsRequest>) -> Json<Vec<Warning>> {
    Json(pipeline::plan_warnings(
        body.source,
        body.has_text,
        &body.options,
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    page: usize,
    page_count: usize,
    /// PNG em base64 da página original renderizada.
    original: String,
    /// PNG em base64 da simulação e-ink (mesmo código da conversão).
    simulated: String,
    width: u32,
    height: u32,
}

fn png_base64(img: &image::GrayImage) -> ApiResult<String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(buf.into_inner()))
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    inputs: Vec<Uuid>,
    page: usize,
    profile: DeviceProfile,
    options: ConvertOptions,
    #[serde(default)]
    password: Option<String>,
}

/// Texto já diagramado do último EPUB, TXT ou PDF refluído pré-visualizado: diagramar o livro
/// inteiro a cada página seria lento.
#[derive(Default)]
pub struct PreviewCache(Mutex<Cached>);

#[derive(Default)]
struct Cached {
    laid_out: Option<(String, Box<dyn PagedSource>)>,
    /// Livro já extraído: mudar fonte ou tamanho só refaz a diagramação. Ler de novo um PDF
    /// digitalizado levaria dezenas de segundos.
    document: Option<(String, FlowDocument)>,
}

/// Identifica o documento extraído, que não depende das opções de texto.
fn document_key(request: &PreviewRequest) -> Option<String> {
    let o = &request.options;
    serde_json::to_string(&(&request.inputs, o.pdf_layout, o.target.is_paged())).ok()
}

/// Identifica a diagramação: arquivos (um envio nunca muda), aparelho, opções de texto e modo do
/// PDF. O destino entra porque decide se um PDF é refluído.
fn layout_key(request: &PreviewRequest) -> Option<String> {
    let o = &request.options;
    serde_json::to_string(&(
        &request.inputs,
        &request.profile,
        &o.text,
        o.pdf_layout,
        o.target.is_paged(),
    ))
    .ok()
}

fn render_preview(
    request: &PreviewRequest,
    paths: &[PathBuf],
    limits: &Limits,
    cache: &PreviewCache,
) -> ApiResult<PreviewResult> {
    request.profile.validate()?;
    let key = layout_key(request);
    // Um arquivo problemático que derrube uma geração não pode inutilizar as seguintes.
    let mut cache = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
    let cached = cache
        .laid_out
        .take()
        .filter(|(k, _)| Some(k) == key.as_ref())
        .map(|(_, source)| source);
    let (mut source, keep) = match cached {
        Some(source) => (source, true),
        None => {
            let cancel = CancelToken::new().with_timeout(limits.timeout());
            let source_key = document_key(request);
            if cache.document.as_ref().map(|d| &d.0) != source_key.as_ref() {
                cache.document = None;
            }
            let paged = if cache.document.is_some() {
                None
            } else {
                let doc = pipeline::open_document(paths, request.password.as_deref(), limits)?;
                match pipeline::prepare_content(doc.content, &request.options, &cancel)? {
                    Content::Paged(source) => Some(source),
                    Content::Flow(doc) => {
                        cache.document = source_key.map(|k| (k, doc));
                        None
                    }
                }
            };
            let keep = paged.is_none();
            let source = match (paged, &cache.document) {
                (Some(source), _) => source,
                (None, Some((_, doc))) => {
                    layout::paginate(doc, &request.profile, &request.options, &cancel)?
                }
                (None, None) => return Err(ApiError::internal("documento sem conteúdo")),
            };
            (source, keep)
        }
    };
    let plan = ScreenPlan::new(source.as_mut(), &request.profile, &request.options)?;
    let page_count = plan.screen_count();
    let page = request.page.min(page_count.saturating_sub(1));
    let (original, simulated) = plan.preview(source.as_mut(), page)?;
    if let (true, Some(key)) = (keep, key) {
        cache.laid_out = Some((key, source));
    }
    Ok(PreviewResult {
        page,
        page_count,
        original: png_base64(&original)?,
        simulated: png_base64(&simulated)?,
        width: simulated.width(),
        height: simulated.height(),
    })
}

pub async fn preview(
    State(state): State<Shared>,
    Json(request): Json<PreviewRequest>,
) -> ApiResult<Json<PreviewResult>> {
    let limits = state.settings().limits;
    blocking(move || {
        let paths = resolve(&state, &request.inputs)?;
        render_preview(&request, &paths, &limits, &state.preview).map(Json)
    })
    .await
}

fn resolve(state: &Shared, inputs: &[Uuid]) -> ApiResult<Vec<PathBuf>> {
    if inputs.is_empty() {
        return Err(CoreError::InvalidConfig("nenhum arquivo informado".into()).into());
    }
    inputs.iter().map(|id| state.files.upload(*id)).collect()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    source_format: Format,
    target: Format,
    sources: Vec<FileRef>,
    outputs: Vec<FileRef>,
    pages: usize,
    warnings: Vec<Warning>,
    elapsed_ms: u64,
}

impl From<&ConvertReport> for Report {
    fn from(r: &ConvertReport) -> Self {
        Self {
            source_format: r.source_format,
            target: r.target,
            sources: r.sources.iter().map(FileRef::from).collect(),
            outputs: r.outputs.iter().map(FileRef::from).collect(),
            pages: r.pages,
            warnings: r.warnings.clone(),
            elapsed_ms: r.elapsed_ms,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "event", content = "data")]
enum JobEvent {
    Progress(Progress),
    Done(Report),
    Error(ApiError),
}

impl JobEvent {
    fn line(&self) -> String {
        let mut json = serde_json::to_string(self).unwrap_or_else(|_| {
            r#"{"event":"error","data":{"code":"internal","message":"resposta inválida"}}"#.into()
        });
        json.push('\n');
        json
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertBody {
    /// Gerado pela interface, para poder cancelar antes da primeira resposta.
    job_id: Uuid,
    inputs: Vec<Uuid>,
    profile: DeviceProfile,
    options: ConvertOptions,
    #[serde(default)]
    password: Option<String>,
}

/// Cancela a conversão se o navegador fechar a conexão antes do fim.
struct CancelOnDrop(CancelToken);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub async fn convert(
    State(state): State<Shared>,
    Json(body): Json<ConvertBody>,
) -> ApiResult<Response> {
    let job_id = body.job_id;
    let inputs = resolve(&state, &body.inputs)?;
    let output = state.files.create(Kind::Output, job_id)?;
    let request = ConvertRequest {
        inputs,
        output_dir: Some(output.path().to_path_buf()),
        output_stem: None,
        profile: body.profile,
        options: body.options,
        conflict: ConflictPolicy::Rename,
        limits: state.settings().limits,
        password: body.password,
    };
    let token = state.jobs.start(job_id);
    let guard = CancelOnDrop(token.clone());
    let (tx, rx) = mpsc::channel::<JobEvent>(32);

    tokio::spawn(async move {
        // Cada conversão já usa vários núcleos; pedidos de outras abas esperam a vez.
        let permit = state.slot.acquire().await;
        let mut entry = pending_entry(job_id, &request);
        let progress = tx.clone();
        let result = blocking(move || {
            // Um evento de progresso perdido não faz falta: o próximo traz o estado atual.
            let sink = move |p: Progress| {
                let _ = progress.try_send(JobEvent::Progress(p));
            };
            Ok(pipeline::convert(&request, &sink, &token)?)
        })
        .await;
        drop(permit);
        state.jobs.finish(job_id);

        let event = match result {
            Ok(report) => {
                output.keep();
                let report = Report::from(&report);
                entry.status = HistoryStatus::Success;
                entry.sources.clone_from(&report.sources);
                entry.outputs.clone_from(&report.outputs);
                entry.pages = report.pages;
                entry.warnings.clone_from(&report.warnings);
                entry.elapsed_ms = report.elapsed_ms;
                JobEvent::Done(report)
            }
            Err(e) => {
                drop(output);
                if e.code == "cancelled" {
                    entry.status = HistoryStatus::Cancelled;
                }
                entry.error = Some(e.clone());
                JobEvent::Error(e)
            }
        };
        // Histórico: nomes, datas, resultado e hashes (nunca senha ou conteúdo).
        let saved = blocking(move || {
            let limit = state.settings().history_limit;
            Ok(state.store.append_history(entry, limit)?)
        });
        if let Err(e) = saved.await {
            tracing::warn!("não foi possível gravar o histórico: {}", e.message);
        }
        let _ = tx.send(event).await;
    });

    let lines = ReceiverStream::new(rx).map(move |event| {
        let _connected = &guard;
        Ok::<_, std::convert::Infallible>(event.line())
    });
    Ok((
        [(header::CONTENT_TYPE, "application/x-ndjson")],
        Body::from_stream(lines),
    )
        .into_response())
}

/// Registro de uma conversão que ainda não deu certo; completado quando ela termina.
fn pending_entry(id: Uuid, request: &ConvertRequest) -> HistoryEntry {
    let sources = request
        .inputs
        .iter()
        .map(|p| {
            FileRef::from(&pipeline::OutputInfo {
                path: p.clone(),
                sha256: String::new(),
                bytes: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
            })
        })
        .collect();
    HistoryEntry {
        id,
        date: now_ms(),
        sources,
        outputs: vec![],
        target: request.options.target,
        profile_id: request.profile.id.clone(),
        status: HistoryStatus::Error,
        error: None,
        pages: 0,
        warnings: vec![],
        elapsed_ms: 0,
    }
}

#[cfg(test)]
#[path = "convert_test.rs"]
mod tests;
