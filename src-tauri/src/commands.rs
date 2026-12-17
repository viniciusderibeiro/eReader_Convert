//! Comandos chamados pela interface via `invoke`. Arquivos chegam apenas como caminhos; o
//! progresso volta por `Channel`; erros voltam com código e mensagem.

use base64::Engine;
use ereader_core::model::Content;
use ereader_core::pipeline::{self, ConvertReport, ConvertRequest, FileInfo, Warning};
use ereader_core::profile::{DeviceProfile, ProfileFile};
use ereader_core::progress::{CancelToken, Progress};
use ereader_core::{ConvertOptions, CoreError, Format};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;
use tauri::ipc::Channel;

use crate::AppState;
use crate::storage::{
    HISTORY_FILE, HistoryEntry, HistoryError, HistoryFile, HistoryStatus, PRESETS_FILE, Preset,
    PresetFile, Settings,
};

/// Erro serializado para a interface.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl From<CoreError> for CommandError {
    fn from(e: CoreError) -> Self {
        Self {
            code: e.code().into(),
            message: e.to_string(),
        }
    }
}

impl From<std::io::Error> for CommandError {
    fn from(e: std::io::Error) -> Self {
        CoreError::Io(e).into()
    }
}

fn internal(msg: impl Into<String>) -> CommandError {
    CommandError {
        code: "internal".into(),
        message: msg.into(),
    }
}

type CmdResult<T> = Result<T, CommandError>;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn settings_snapshot(state: &AppState) -> CmdResult<Settings> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| internal("estado indisponível"))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| internal(e.to_string()))?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub pdfium: bool,
    pub ocr: bool,
    pub data_dir: PathBuf,
    pub formats: Vec<Format>,
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> CmdResult<AppInfo> {
    let data_dir = state.store.dir().to_path_buf();
    blocking(move || {
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").into(),
            pdfium: ereader_core::pdf::is_available(),
            ocr: ereader_core::ocr::Tesseract::locate().is_ok(),
            data_dir,
            formats: Format::ALL.to_vec(),
        })
    })
    .await
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    settings_snapshot(&state)
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let normalized = settings.normalized();
    state.store.save_settings(&normalized)?;
    *state
        .settings
        .lock()
        .map_err(|_| internal("estado indisponível"))? = normalized.clone();
    Ok(normalized)
}

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> ProfileFile {
    state.store.load_profiles()
}

#[tauri::command]
pub fn list_presets(state: State<'_, AppState>) -> Vec<Preset> {
    state.store.load::<PresetFile>(PRESETS_FILE).presets
}

#[tauri::command]
pub fn save_preset(state: State<'_, AppState>, preset: Preset) -> CmdResult<Vec<Preset>> {
    let name = preset.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CoreError::InvalidConfig("nome do preset vazio ou longo demais".into()).into());
    }
    let mut file: PresetFile = state.store.load(PRESETS_FILE);
    let mut preset = preset;
    preset.name = name;
    if preset.id.trim().is_empty() {
        preset.id = format!("p{}", now_ms());
    }
    match file.presets.iter_mut().find(|p| p.id == preset.id) {
        Some(existing) => *existing = preset,
        None => file.presets.push(preset),
    }
    state.store.save(PRESETS_FILE, &file)?;
    Ok(file.presets)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, AppState>, id: String) -> CmdResult<Vec<Preset>> {
    let mut file: PresetFile = state.store.load(PRESETS_FILE);
    file.presets.retain(|p| p.id != id);
    state.store.save(PRESETS_FILE, &file)?;
    Ok(file.presets)
}

#[tauri::command]
pub fn list_history(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.store.load::<HistoryFile>(HISTORY_FILE).entries
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> CmdResult<()> {
    state.store.save(HISTORY_FILE, &HistoryFile::default())?;
    Ok(())
}

#[tauri::command]
pub async fn inspect_file(
    state: State<'_, AppState>,
    path: PathBuf,
    password: Option<String>,
) -> CmdResult<FileInfo> {
    let limits = settings_snapshot(&state)?.limits;
    blocking(move || Ok(pipeline::inspect(&path, password.as_deref(), &limits)?)).await
}

#[tauri::command]
pub fn plan_warnings(
    source: Format,
    has_text: Option<bool>,
    options: ConvertOptions,
) -> Vec<Warning> {
    pipeline::plan_warnings(source, has_text, &options)
}

#[tauri::command]
pub fn natural_sort(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    ereader_core::bmp::natural_sort(&mut paths);
    paths
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub page: usize,
    pub page_count: usize,
    /// PNG em base64 da página original renderizada.
    pub original: String,
    /// PNG em base64 da simulação e-ink (mesmo código da conversão).
    pub simulated: String,
    pub width: u32,
    pub height: u32,
}

fn png_base64(img: &image::GrayImage) -> CmdResult<String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| internal(e.to_string()))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(buf.into_inner()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    pub inputs: Vec<PathBuf>,
    pub page: usize,
    pub profile: DeviceProfile,
    pub options: ConvertOptions,
    #[serde(default)]
    pub password: Option<String>,
}

#[tauri::command]
pub async fn preview_page(
    state: State<'_, AppState>,
    request: PreviewRequest,
) -> CmdResult<PreviewResult> {
    let limits = settings_snapshot(&state)?.limits;
    blocking(move || {
        request.profile.validate()?;
        let doc = pipeline::open_document(&request.inputs, request.password.as_deref(), &limits)?;
        let cancel = CancelToken::new();
        let mut source = match doc.content {
            Content::Paged(p) => p,
            Content::Flow(f) => {
                ereader_core::layout::paginate(&f, &request.profile, &request.options, &cancel)?
            }
        };
        let page_count = source.page_count();
        let page = request.page.min(page_count.saturating_sub(1));
        let (original, simulated) = pipeline::render_device_page(
            source.as_mut(),
            page,
            &request.profile,
            &request.options,
        )?;
        Ok(PreviewResult {
            page,
            page_count,
            original: png_base64(&original)?,
            simulated: png_base64(&simulated)?,
            width: simulated.width(),
            height: simulated.height(),
        })
    })
    .await
}

/// Evento de progresso enviado pelo `Channel`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "event", content = "data")]
pub enum JobEvent {
    Progress(Progress),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertArgs {
    pub job_id: String,
    pub request: ConvertRequest,
    #[serde(default)]
    pub preset: Option<String>,
}

#[tauri::command]
pub async fn convert(
    state: State<'_, AppState>,
    args: ConvertArgs,
    on_event: Channel<JobEvent>,
) -> CmdResult<ConvertReport> {
    let settings = settings_snapshot(&state)?;
    let token = state.jobs.start(&args.job_id);
    let mut request = args.request;
    request.limits = settings.limits;
    let job_id = args.job_id.clone();
    let profile_id = request.profile.id.clone();
    let target = request.options.target;
    let inputs = request.inputs.clone();

    let result = blocking(move || {
        let sink = move |p: Progress| {
            let _ = on_event.send(JobEvent::Progress(p));
        };
        Ok(pipeline::convert(&request, &sink, &token))
    })
    .await;
    state.jobs.finish(&job_id);
    let result = result?;

    // Histórico: origem, saídas, preset, data, status, erros e hashes (nunca senha ou conteúdo).
    let entry = match &result {
        Ok(r) => HistoryEntry {
            id: job_id,
            date: now_ms(),
            sources: r.sources.clone(),
            outputs: r.outputs.clone(),
            target,
            profile_id,
            preset: args.preset,
            status: if r.skipped {
                HistoryStatus::Skipped
            } else {
                HistoryStatus::Success
            },
            error: None,
            pages: r.pages,
            warnings: r.warnings.clone(),
            elapsed_ms: r.elapsed_ms,
        },
        Err(e) => HistoryEntry {
            id: job_id,
            date: now_ms(),
            sources: inputs
                .iter()
                .map(|p| ereader_core::pipeline::OutputInfo {
                    path: p.clone(),
                    sha256: String::new(),
                    bytes: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                })
                .collect(),
            outputs: vec![],
            target,
            profile_id,
            preset: args.preset,
            status: if matches!(e, CoreError::Cancelled) {
                HistoryStatus::Cancelled
            } else {
                HistoryStatus::Error
            },
            error: Some(HistoryError {
                code: e.code().into(),
                message: e.to_string(),
            }),
            pages: 0,
            warnings: vec![],
            elapsed_ms: 0,
        },
    };
    if let Err(e) = state.store.append_history(entry, settings.history_limit) {
        tracing::warn!("não foi possível gravar o histórico: {e}");
    }
    Ok(result?)
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>, job_id: String) -> bool {
    state.jobs.cancel(&job_id)
}
