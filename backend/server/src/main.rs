//! Servidor local do eReader Convert. Configuração por variáveis de ambiente:
//!
//! - `ERC_ADDR`: endereço de escuta (padrão `127.0.0.1:8000`).
//! - `ERC_DATA_DIR`: pasta de dados (padrão `data`).
//! - `ERC_ALLOWED_HOSTS`: nomes aceitos no cabeçalho `Host`, separados por vírgula.
//! - `ERC_RETENTION_HOURS`: horas até apagar envios e resultados (padrão 24).
//! - `ERC_LOG`: nível de log (padrão `info`).

mod api;
mod archive;
mod convert;
mod error;
mod files;
mod guard;
mod jobs;
mod storage;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const SWEEP_EVERY: Duration = Duration::from_secs(10 * 60);

fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Usado pelo `HEALTHCHECK` do contêiner, que não tem `curl`.
fn healthcheck(addr: &str) -> Result<(), BoxError> {
    let port = addr.rsplit(':').next().unwrap_or("8000");
    let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{port}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream
        .write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    if response.starts_with("HTTP/1.1 204") {
        Ok(())
    } else {
        Err("resposta inesperada".into())
    }
}

async fn shutdown_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                term.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

async fn serve(addr: String) -> Result<(), BoxError> {
    let data_dir = PathBuf::from(var("ERC_DATA_DIR", "data"));
    let retention = var("ERC_RETENTION_HOURS", "24")
        .parse::<u32>()
        .ok()
        .filter(|h| *h > 0)
        .ok_or("ERC_RETENTION_HOURS deve ser um número inteiro maior que zero")?;
    let hosts: Arc<[String]> = var("ERC_ALLOWED_HOSTS", "localhost,127.0.0.1,[::1]")
        .split(',')
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .collect();

    let state = Arc::new(api::AppState::new(
        &data_dir,
        Duration::from_secs(u64::from(retention) * 3600),
    )?);
    ereader_core::temp::set_base_dir(data_dir.join("tmp"));
    ereader_core::temp::cleanup()?;

    let sweeper = Arc::clone(&state);
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(SWEEP_EVERY);
        loop {
            timer.tick().await;
            let state = Arc::clone(&sweeper);
            let removed = api::blocking(move || Ok(state.files.sweep(SystemTime::now()))).await;
            if let Ok(n @ 1..) = removed {
                tracing::info!("{n} pasta(s) apagada(s) por fim do prazo");
            }
        }
    });

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("servidor em http://{}", listener.local_addr()?);
    let stopping = Arc::clone(&state);
    axum::serve(listener, api::router(state, hosts))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("desligando");
            stopping.jobs.cancel_all();
        })
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let addr = var("ERC_ADDR", "127.0.0.1:8000");
    let result = if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        healthcheck(&addr)
    } else {
        use tracing_subscriber::EnvFilter;
        let filter = EnvFilter::try_from_env("ERC_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .with_ansi(false)
            .init();
        serve(addr).await
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
