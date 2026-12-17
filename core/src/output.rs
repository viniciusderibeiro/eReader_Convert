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
    if s.chars().count() > MAX_STEM_CHARS {
        s = s.chars().take(MAX_STEM_CHARS).collect();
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
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sanitizes_names() {
        assert_eq!(
            sanitize_stem("a/b\\c:d*e?f\"g<h>i|j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_stem("  ..oculto. "), "oculto");
        assert_eq!(sanitize_stem("CON"), "_CON");
        assert_eq!(sanitize_stem("com1.livro"), "_com1.livro");
        assert_eq!(sanitize_stem(""), "documento");
        assert_eq!(sanitize_stem("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(
            sanitize_stem(&"x".repeat(400)).chars().count(),
            MAX_STEM_CHARS
        );
        assert_eq!(sanitize_stem("Livro\u{0007}bom"), "Livro_bom");
    }

    fn single(ext: &'static str) -> impl Fn(&str) -> Vec<String> {
        move |s| vec![format!("{s}.{ext}")]
    }

    #[test]
    fn conflict_rename_adds_suffix() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("livro.xtc"), b"a").unwrap();
        std::fs::write(dir.path().join("livro (2).xtc"), b"a").unwrap();
        let out = resolve_group(
            dir.path(),
            "livro",
            ConflictPolicy::Rename,
            &[],
            single("xtc"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out[0], dir.path().join("livro (3).xtc"));
    }

    #[test]
    fn conflict_skip_and_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("livro.xtc"), b"a").unwrap();
        let skip = resolve_group(
            dir.path(),
            "livro",
            ConflictPolicy::Skip,
            &[],
            single("xtc"),
        )
        .unwrap();
        assert!(skip.is_none());
        let over = resolve_group(
            dir.path(),
            "livro",
            ConflictPolicy::Overwrite,
            &[],
            single("xtc"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(over[0], dir.path().join("livro.xtc"));
    }

    #[test]
    fn never_targets_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("livro.pdf");
        std::fs::write(&original, b"%PDF-").unwrap();
        for policy in [
            ConflictPolicy::Overwrite,
            ConflictPolicy::Skip,
            ConflictPolicy::Rename,
        ] {
            let out = resolve_group(
                dir.path(),
                "livro",
                policy,
                std::slice::from_ref(&original),
                single("pdf"),
            )
            .unwrap()
            .unwrap();
            assert_eq!(out[0], dir.path().join("livro (2).pdf"));
        }
    }

    #[test]
    fn group_conflict_applies_to_all_members() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("livro_0002.bmp"), b"a").unwrap();
        let names = |s: &str| (1..=3).map(|i| format!("{s}_{i:04}.bmp")).collect();
        let out = resolve_group(dir.path(), "livro", ConflictPolicy::Rename, &[], names)
            .unwrap()
            .unwrap();
        assert!(
            out.iter()
                .all(|p| p.to_string_lossy().contains("livro (2)_"))
        );
    }

    #[test]
    fn dropped_set_removes_temporaries_and_keeps_existing() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("livro.xtc");
        std::fs::write(&target, b"existente").unwrap();
        {
            let mut set = OutputSet::new();
            let mut w = set.create(&target).unwrap();
            w.write_all(b"novo").unwrap();
        }
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(names.len(), 1, "temporário deveria ter sido apagado");
        assert_eq!(std::fs::read(&target).unwrap(), b"existente");
    }

    #[test]
    fn commit_publishes() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("novo.txt");
        let mut set = OutputSet::new();
        {
            let mut w = set.create(&target).unwrap();
            w.write_all(b"ok").unwrap();
            w.flush().unwrap();
        }
        let done = set.commit().unwrap();
        assert_eq!(done, vec![target.clone()]);
        assert_eq!(std::fs::read(&target).unwrap(), b"ok");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
