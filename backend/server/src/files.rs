//! Arquivos enviados e convertidos, no volume de dados.
//!
//! Cada envio, conversão ou pacote ZIP tem uma pasta própria com nome aleatório (UUID). Os pedidos
//! informam só esse identificador e, nas saídas, um nome conferido contra a listagem da pasta:
//! nenhum caminho vem do navegador. Tudo é apagado depois do prazo de retenção.

use ereader_core::output::sanitize_stem;
use ereader_core::{CoreError, Format};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};

/// Pacotes ZIP só servem para um download; não precisam esperar o prazo normal.
const ARCHIVE_AGE: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Upload,
    Output,
    Archive,
}

#[derive(Debug)]
pub struct Files {
    root: PathBuf,
    retention: Duration,
}

/// Pasta apagada ao ser descartada, a menos que [`Pending::keep`] seja chamado.
#[derive(Debug)]
pub struct Pending(Option<PathBuf>);

impl Pending {
    pub fn path(&self) -> &Path {
        self.0.as_deref().unwrap_or(Path::new(""))
    }

    pub fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            remove(&dir);
        }
    }
}

fn remove(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!("não foi possível apagar uma pasta de trabalho: {e}");
        }
        _ => {}
    }
}

/// Nome seguro para um arquivo enviado, mantendo a extensão do formato.
pub fn upload_name(name: &str) -> ApiResult<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, ext) = base.rsplit_once('.').ok_or(CoreError::UnsupportedFormat)?;
    let format = Format::from_extension(ext).ok_or(CoreError::UnsupportedFormat)?;
    Ok(format!("{}.{}", sanitize_stem(stem), format.extension()))
}

impl Files {
    /// Os envios de uma execução anterior são apagados; as saídas valem até o fim do prazo.
    pub fn new(root: PathBuf, retention: Duration) -> std::io::Result<Self> {
        let files = Self { root, retention };
        remove(&files.dir(Kind::Upload));
        for kind in [Kind::Upload, Kind::Output, Kind::Archive] {
            std::fs::create_dir_all(files.dir(kind))?;
        }
        Ok(files)
    }

    pub fn retention(&self) -> Duration {
        self.retention
    }

    fn dir(&self, kind: Kind) -> PathBuf {
        self.root.join(match kind {
            Kind::Upload => "uploads",
            Kind::Output => "outputs",
            Kind::Archive => "archives",
        })
    }

    fn entry(&self, kind: Kind, id: Uuid) -> PathBuf {
        self.dir(kind).join(id.to_string())
    }

    pub fn create(&self, kind: Kind, id: Uuid) -> ApiResult<Pending> {
        let dir = self.entry(kind, id);
        match std::fs::create_dir(&dir) {
            Ok(()) => Ok(Pending(Some(dir))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(ApiError::new("conflict", "identificador já usado"))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub fn exists(&self, kind: Kind, id: Uuid) -> bool {
        self.entry(kind, id).is_dir()
    }

    /// Arquivos prontos de uma pasta, em ordem natural. Os ocultos ainda estão sendo gravados.
    pub fn list(&self, kind: Kind, id: Uuid) -> ApiResult<Vec<PathBuf>> {
        let entries = std::fs::read_dir(self.entry(kind, id)).map_err(|_| ApiError::gone())?;
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
            })
            .collect();
        ereader_core::bmp::natural_sort(&mut files);
        if files.is_empty() {
            return Err(ApiError::gone());
        }
        Ok(files)
    }

    pub fn upload(&self, id: Uuid) -> ApiResult<PathBuf> {
        self.list(Kind::Upload, id)?
            .into_iter()
            .next()
            .ok_or_else(ApiError::gone)
    }

    /// Arquivo de uma pasta pelo nome; só devolve o que está na listagem.
    pub fn find(&self, kind: Kind, id: Uuid, name: &str) -> ApiResult<PathBuf> {
        self.list(kind, id)?
            .into_iter()
            .find(|p| p.file_name().is_some_and(|n| n == name))
            .ok_or_else(ApiError::gone)
    }

    pub fn delete(&self, kind: Kind, id: Uuid) {
        remove(&self.entry(kind, id));
    }

    /// Apaga as pastas do histórico indicado e todos os pacotes ZIP.
    pub fn delete_outputs(&self, ids: impl IntoIterator<Item = Uuid>) {
        for id in ids {
            self.delete(Kind::Output, id);
        }
        self.sweep_dir(Kind::Archive, SystemTime::now(), Duration::ZERO);
    }

    /// Apaga o que passou do prazo, contado da última gravação na pasta.
    pub fn sweep(&self, now: SystemTime) -> usize {
        self.sweep_dir(Kind::Upload, now, self.retention)
            + self.sweep_dir(Kind::Output, now, self.retention)
            + self.sweep_dir(Kind::Archive, now, ARCHIVE_AGE.min(self.retention))
    }

    fn sweep_dir(&self, kind: Kind, now: SystemTime, max_age: Duration) -> usize {
        let Ok(entries) = std::fs::read_dir(self.dir(kind)) else {
            return 0;
        };
        let mut removed = 0;
        for entry in entries.flatten() {
            let age = entry
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| now.duration_since(t).unwrap_or_default());
            if age.is_ok_and(|a| a >= max_age) {
                remove(&entry.path());
                removed += 1;
            }
        }
        removed
    }
}

#[cfg(test)]
#[path = "files_test.rs"]
mod tests;
