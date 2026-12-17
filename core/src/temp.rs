//! Pasta temporária privada.
//!
//! Windows: `%TEMP%\ereader-convert`. Linux: `$XDG_CACHE_HOME/ereader-convert/tmp` (ou
//! `~/.cache/...`), com permissão 700. Cada tarefa usa uma subpasta apagada ao terminar (sucesso,
//! erro ou cancelamento); sobras são removidas na inicialização com [`cleanup`].

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::Result;

static BASE: OnceLock<PathBuf> = OnceLock::new();

/// Define a pasta-base (chamar antes do primeiro uso).
pub fn set_base_dir(dir: PathBuf) {
    let _ = BASE.set(dir);
}

fn default_base() -> PathBuf {
    if cfg!(windows) {
        return std::env::temp_dir().join("ereader-convert");
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    cache.join("ereader-convert").join("tmp")
}

pub fn base_dir() -> PathBuf {
    BASE.get().cloned().unwrap_or_else(default_base)
}

fn make_private(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Cria uma subpasta temporária privada, apagada quando o valor é descartado.
pub fn job_dir() -> Result<tempfile::TempDir> {
    let base = base_dir();
    make_private(&base)?;
    Ok(tempfile::Builder::new().prefix("job-").tempdir_in(&base)?)
}

/// Remove sobras de execuções anteriores. Devolve quantas entradas foram apagadas.
pub fn cleanup() -> Result<usize> {
    let base = base_dir();
    if !base.exists() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in std::fs::read_dir(&base)? {
        let path = entry?.path();
        let ok = if path.is_dir() {
            std::fs::remove_dir_all(&path).is_ok()
        } else {
            std::fs::remove_file(&path).is_ok()
        };
        removed += usize::from(ok);
    }
    make_private(&base)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_dir_is_removed_on_drop() {
        let d = job_dir().unwrap();
        let p = d.path().to_path_buf();
        std::fs::write(p.join("x.png"), b"1").unwrap();
        assert!(p.starts_with(base_dir()));
        drop(d);
        assert!(!p.exists());
    }

    #[cfg(unix)]
    #[test]
    fn base_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let _d = job_dir().unwrap();
        let mode = std::fs::metadata(base_dir()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
