//! Pacote ZIP com os arquivos de uma ou mais conversões.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::{ApiError, ApiResult};

/// Nome do pacote: o do documento, quando há só um, ou o do aplicativo.
pub fn archive_name(jobs: &[Vec<PathBuf>]) -> String {
    let stem = match jobs {
        [only] => only
            .first()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .map(|s| {
                let base = s.trim_end_matches(|c: char| c.is_ascii_digit());
                match base.strip_suffix('_') {
                    Some(b) if !b.is_empty() && base.len() < s.len() => b.to_string(),
                    _ => s,
                }
            }),
        _ => None,
    };
    format!("{}.zip", stem.as_deref().unwrap_or("eReader Convert"))
}

/// Acrescenta " (2)", " (3)"… quando documentos diferentes geraram o mesmo nome.
fn unique(name: &str, used: &mut HashSet<String>) -> String {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut candidate = name.to_string();
    let mut n = 2;
    while !used.insert(candidate.to_lowercase()) {
        candidate = format!("{stem} ({n}).{ext}");
        n += 1;
    }
    candidate
}

/// Grava o pacote sem comprimir: os formatos de saída quase não diminuem.
pub fn write(target: &Path, files: &[PathBuf]) -> ApiResult<()> {
    let zip_error = |e: zip::result::ZipError| ApiError::internal(e.to_string());
    let mut zip = ZipWriter::new(BufWriter::new(File::create(target)?));
    let mut used = HashSet::new();
    for path in files {
        let mut source = File::open(path)?;
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(source.metadata()?.len() >= u64::from(u32::MAX));
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        zip.start_file(unique(&name, &mut used), options)
            .map_err(zip_error)?;
        std::io::copy(&mut source, &mut zip)?;
    }
    zip.finish().map_err(zip_error)?.flush()?;
    Ok(())
}

#[cfg(test)]
#[path = "archive_test.rs"]
mod tests;
