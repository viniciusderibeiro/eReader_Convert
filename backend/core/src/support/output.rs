//! Gravação segura das saídas.
//!
//! - Nomes sanitizados (caracteres proibidos, nomes reservados do Windows, tamanho).
//! - Regra de conflito: renomear com " (2)", " (3)"…, substituir ou pular.
//! - Escrita em arquivo temporário `.nome.ext.<id>.part` na mesma pasta do destino e renomeação
//!   somente após o sucesso. Se a conversão falhar ou for cancelada, os temporários são apagados e
//!   arquivos que já existiam não são tocados.
//! - O arquivo de origem nunca é usado como destino.

use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictPolicy {
    /// Acrescenta " (2)", " (3)"… ao nome.
    #[default]
    Rename,
    /// Substitui o arquivo existente (nunca o original).
    Overwrite,
    /// Não gera a saída.
    Skip,
}

const MAX_STEM_CHARS: usize = 150;
/// O Linux limita nomes a 255 bytes; a folga cobre extensão, numeração e o sufixo do temporário.
const MAX_STEM_BYTES: usize = 190;
const WINDOWS_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Torna um nome de arquivo (sem extensão) seguro em Windows e Linux.
pub fn sanitize_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let mut s: String = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    // Evita nomes ocultos ou que comecem por "..".
    while s.starts_with('.') {
        s.remove(0);
    }
    let end = s
        .char_indices()
        .take(MAX_STEM_CHARS)
        .map(|(i, c)| i + c.len_utf8())
        .take_while(|end| *end <= MAX_STEM_BYTES)
        .last()
        .unwrap_or(0);
    if end < s.len() {
        s.truncate(end);
        s = s.trim_end_matches(['.', ' ']).to_string();
    }
    let upper_base = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    if WINDOWS_RESERVED.contains(&upper_base.as_str()) {
        s.insert(0, '_');
    }
    if s.is_empty() {
        "documento".to_string()
    } else {
        s
    }
}

/// Mesmo caminho, comparando a forma canônica quando possível.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn exists(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// Calcula os caminhos finais de um grupo de saídas que compartilham o mesmo nome-base.
///
/// `names` recebe o nome-base (já com sufixo de conflito, se houver) e devolve os nomes de arquivo
/// do grupo. Devolve `None` quando a política é `Skip` e algum destino já existe.
pub fn resolve_group(
    dir: &Path,
    stem: &str,
    policy: ConflictPolicy,
    protected: &[PathBuf],
    names: impl Fn(&str) -> Vec<String>,
) -> Result<Option<Vec<PathBuf>>> {
    let stem = sanitize_stem(stem);
    let build = |s: &str| -> Vec<PathBuf> { names(s).into_iter().map(|n| dir.join(n)).collect() };
    let hits_protected = |paths: &[PathBuf]| {
        paths
            .iter()
            .any(|p| protected.iter().any(|q| same_file(p, q)))
    };

    let first = build(&stem);
    let any_exists = first.iter().any(|p| exists(p));
    if !any_exists && !hits_protected(&first) {
        return Ok(Some(first));
    }
    match policy {
        ConflictPolicy::Skip if !hits_protected(&first) => Ok(None),
        ConflictPolicy::Overwrite if !hits_protected(&first) => {
            if first.iter().any(|p| p.is_dir()) {
                return Err(CoreError::OutputExists(first[0].clone()));
            }
            Ok(Some(first))
        }
        // Rename, ou qualquer política quando o destino seria o próprio original.
        _ => {
            for n in 2..10_000u32 {
                let candidate = build(&format!("{stem} ({n})"));
                if !candidate.iter().any(|p| exists(p)) && !hits_protected(&candidate) {
                    return Ok(Some(candidate));
                }
            }
            Err(CoreError::OutputExists(first[0].clone()))
        }
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path_for(target: &Path) -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("saida");
    let tmp = format!(".{name}.{}-{nanos:x}-{n}.part", std::process::id());
    target.with_file_name(tmp)
}

/// Conjunto de saídas gravadas em temporários e publicadas juntas em [`OutputSet::commit`].
///
/// Se for descartado sem `commit`, todos os temporários são apagados.
#[derive(Debug)]
pub struct OutputSet {
    pending: Vec<(PathBuf, PathBuf)>,
    committed: bool,
}

impl OutputSet {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            committed: false,
        }
    }

    /// Cria o temporário para `target` e devolve um escritor com buffer.
    pub fn create(&mut self, target: &Path) -> Result<BufWriter<File>> {
        if let Some(parent) = target.parent()
            && !parent.as_os_str().is_empty()
            && !parent.is_dir()
        {
            return Err(CoreError::NotFound(parent.to_path_buf()));
        }
        let tmp = temp_path_for(target);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .read(true)
            .open(&tmp)?;
        self.pending.push((tmp, target.to_path_buf()));
        Ok(BufWriter::with_capacity(256 * 1024, file))
    }

    pub fn targets(&self) -> impl Iterator<Item = &Path> {
        self.pending.iter().map(|(_, t)| t.as_path())
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Renomeia os temporários para os destinos finais.
    pub fn commit(mut self) -> Result<Vec<PathBuf>> {
        let mut done = Vec::with_capacity(self.pending.len());
        for (tmp, target) in &self.pending {
            if let Err(e) = std::fs::rename(tmp, target) {
                // Desfaz o que esta conversão já publicou; arquivos pré-existentes já foram
                // substituídos apenas na política Overwrite, por escolha do usuário.
                for p in &done {
                    let _ = std::fs::remove_file(p);
                }
                return Err(e.into());
            }
            done.push(target.clone());
        }
        self.committed = true;
        Ok(done)
    }
}

impl Default for OutputSet {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for OutputSet {
    fn drop(&mut self) {
        if !self.committed {
            for (tmp, _) in &self.pending {
                let _ = std::fs::remove_file(tmp);
            }
        }
    }
}

#[cfg(test)]
#[path = "output_test.rs"]
mod tests;
