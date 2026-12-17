//! Progresso por página, cancelamento e prazo máximo.

use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::error::{CoreError, Result};

/// Sinal de cancelamento compartilhável entre threads, com prazo opcional.
#[derive(Debug, Clone)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
    deadline: Option<Instant>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
            deadline: None,
        }
    }

    /// Cópia que compartilha o mesmo sinal, com prazo de `timeout` a partir de agora.
    pub fn with_timeout(&self, timeout: Option<Duration>) -> Self {
        Self {
            flag: Arc::clone(&self.flag),
            deadline: timeout.map(|t| Instant::now() + t),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Erro se a conversão foi cancelada ou passou do prazo.
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            return Err(CoreError::Cancelled);
        }
        if self.deadline.is_some_and(|d| Instant::now() > d) {
            return Err(CoreError::Timeout);
        }
        Ok(())
    }
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

/// Etapa atual da conversão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Validating,
    Reading,
    Layout,
    Ocr,
    Rendering,
    Writing,
    Finalizing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: Stage,
    /// Páginas (ou unidades) concluídas.
    pub done: usize,
    pub total: usize,
}

/// Receptor de progresso. Implementações devem ser baratas: é chamado a cada página.
pub trait ProgressSink: Send + Sync {
    fn report(&self, progress: Progress);
}

/// Ignora o progresso.
pub struct NoProgress;

impl ProgressSink for NoProgress {
    fn report(&self, _progress: Progress) {}
}

impl<F: Fn(Progress) + Send + Sync> ProgressSink for F {
    fn report(&self, progress: Progress) {
        self(progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn cancel_is_shared() {
        let t = CancelToken::new();
        let clone = t.with_timeout(None);
        assert!(clone.check().is_ok());
        t.cancel();
        assert_eq!(clone.check().unwrap_err().code(), "cancelled");
    }

    #[test]
    fn timeout_expires() {
        let t = CancelToken::new().with_timeout(Some(Duration::from_millis(0)));
        std::thread::sleep(Duration::from_millis(2));
        assert_eq!(t.check().unwrap_err().code(), "timeout");
    }

    #[test]
    fn closures_are_sinks() {
        let seen = Mutex::new(Vec::new());
        let sink = |p: Progress| seen.lock().unwrap().push(p.done);
        sink.report(Progress {
            stage: Stage::Writing,
            done: 3,
            total: 5,
        });
        assert_eq!(*seen.lock().unwrap(), vec![3]);
    }
}
