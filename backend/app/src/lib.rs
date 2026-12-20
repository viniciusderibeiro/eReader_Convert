//! Integração Tauri: comandos, estado e permissões. Toda leitura, validação e conversão acontece
//! no crate `ereader-core`; a interface só envia caminhos e opções.

mod commands;
mod jobs;
mod platform;
mod storage;

use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct AppState {
    pub store: storage::Store,
    pub settings: Mutex<storage::Settings>,
    pub jobs: jobs::Jobs,
    pub preview: Arc<commands::PreviewCache>,
}

fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("ERC_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

pub fn run() {
    init_tracing();
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // PDFium empacotado como recurso (a variável PDFIUM_DYNAMIC_LIB_PATH tem prioridade).
            if let Ok(dir) = app.path().resource_dir() {
                ereader_core::pdf::reader::set_library_dir(dir.join("pdfium"));
            }
            // Pasta temporária privada; sobras de execuções anteriores são apagadas.
            // Linux: cache do usuário (~/.cache/<app>/tmp); Windows: %TEMP%reader-convert.
            if !cfg!(windows)
                && let Ok(cache) = app.path().app_cache_dir()
            {
                ereader_core::temp::set_base_dir(cache.join("tmp"));
            }
            match ereader_core::temp::cleanup() {
                Ok(n) if n > 0 => tracing::info!("{n} temporário(s) antigo(s) removido(s)"),
                Ok(_) => {}
                Err(e) => tracing::warn!("limpeza de temporários falhou: {e}"),
            }

            if let Some(window) = app.get_webview_window("main") {
                platform::disable_browser_accelerators(&window);
            }

            let data_dir = app.path().app_data_dir()?;
            let store = storage::Store::new(data_dir)?;
            let settings = store.load_settings();
            app.manage(AppState {
                store,
                settings: Mutex::new(settings),
                jobs: jobs::Jobs::default(),
                preview: Arc::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::list_profiles,
            commands::list_presets,
            commands::save_preset,
            commands::delete_preset,
            commands::list_history,
            commands::clear_history,
            commands::inspect_file,
            commands::plan_warnings,
            commands::preview_page,
            commands::convert,
            commands::cancel_job,
            commands::natural_sort,
            commands::open_output,
            commands::reveal_output,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        tracing::error!("falha ao iniciar o aplicativo: {e}");
        std::process::exit(1);
    }
}
