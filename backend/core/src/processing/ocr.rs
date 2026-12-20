//! OCR local com o executável do Tesseract (decisão D-A1).
//!
//! O processo é iniciado diretamente (sem shell), com argumentos fixos e validados; a imagem vai
//! para a pasta temporária privada da tarefa. A conversão pode ser cancelada a qualquer momento:
//! o processo do Tesseract é encerrado.

use image::GrayImage;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::error::{CoreError, Result};
use crate::progress::CancelToken;

/// Variável de ambiente com o caminho do executável (ou da pasta) do Tesseract.
pub const TESSERACT_ENV: &str = "TESSERACT_PATH";

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    }
}

fn as_exe(p: PathBuf) -> PathBuf {
    if p.is_dir() { p.join(exe_name()) } else { p }
}

fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = std::env::var_os(TESSERACT_ENV).filter(|p| !p.is_empty()) {
        out.push(as_exe(PathBuf::from(p)));
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(var) {
                out.push(PathBuf::from(base).join("Tesseract-OCR").join(exe_name()));
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            out.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("Tesseract-OCR")
                    .join(exe_name()),
            );
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        out.extend(std::env::split_paths(&path).map(|d| d.join(exe_name())));
    }
    out
}

fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: não abre janela de console.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// Executa e espera o processo, respeitando cancelamento e prazo.
fn run(
    mut cmd: Command,
    cancel: &CancelToken,
    limit: Duration,
) -> Result<(bool, Vec<u8>, Vec<u8>)> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::OcrUnavailable(e.to_string()))?;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stdout.as_mut() {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stderr.as_mut() {
            let _ = s.take(64 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if let Err(e) = cancel.check() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CoreError::Timeout);
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let out = out_thread.join().unwrap_or_default();
    let err = err_thread.join().unwrap_or_default();
    Ok((status.success(), out, err))
}

/// Valida a lista de idiomas ("por+eng"): apenas letras minúsculas, dígitos e "_".
pub fn parse_languages(langs: &str) -> Result<Vec<String>> {
    let list: Vec<String> = langs
        .split('+')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    let valid = |l: &String| {
        l.len() <= 32
            && l.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    if list.is_empty() || !list.iter().all(valid) {
        return Err(CoreError::InvalidConfig(format!(
            "idiomas de OCR inválidos: {langs}"
        )));
    }
    Ok(list)
}

/// Interpreta a saída de `tesseract --list-langs`.
pub fn parse_list_langs(output: &str) -> Vec<String> {
    output
        .lines()
        .skip_while(|l| {
            !l.to_ascii_lowercase()
                .contains("list of available languages")
        })
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// Normaliza o texto reconhecido: remove o caractere de quebra de página e espaços nas pontas.
pub fn clean_output(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw)
        .replace('\u{c}', "")
        .trim()
        .to_string()
}

#[derive(Debug, Clone)]
pub struct Tesseract {
    exe: PathBuf,
    languages: Vec<String>,
}

impl Tesseract {
    /// Localiza um Tesseract funcional e os idiomas instalados.
    pub fn locate() -> Result<Self> {
        for exe in candidates() {
            if !exe.is_file() {
                continue;
            }
            let mut cmd = command(&exe);
            cmd.arg("--list-langs");
            let Ok((true, out, err)) = run(cmd, &CancelToken::new(), Duration::from_secs(15))
            else {
                continue;
            };
            // Versões antigas escrevem a lista em stderr.
            let mut languages = parse_list_langs(&String::from_utf8_lossy(&out));
            if languages.is_empty() {
                languages = parse_list_langs(&String::from_utf8_lossy(&err));
            }
            return Ok(Self { exe, languages });
        }
        Err(CoreError::OcrUnavailable(format!(
            "Tesseract não encontrado; instale-o ou defina {TESSERACT_ENV}"
        )))
    }

    pub fn languages(&self) -> &[String] {
        &self.languages
    }

    pub fn path(&self) -> &Path {
        &self.exe
    }

    /// Idiomas pedidos que estão instalados; erro se nenhum estiver.
    pub fn usable_languages(&self, wanted: &str) -> Result<String> {
        let wanted = parse_languages(wanted)?;
        let usable: Vec<&String> = wanted
            .iter()
            .filter(|l| self.languages.contains(l))
            .collect();
        if usable.is_empty() {
            return Err(CoreError::OcrUnavailable(format!(
                "idiomas {} não instalados no Tesseract",
                wanted.join("+")
            )));
        }
        Ok(usable
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("+"))
    }

    /// Reconhece o texto de uma página.
    pub fn recognize(
        &self,
        img: &GrayImage,
        languages: &str,
        cancel: &CancelToken,
    ) -> Result<String> {
        let langs = self.usable_languages(languages)?;
        let dir = crate::temp::job_dir()?;
        let input = dir.path().join("pagina.png");
        img.save(&input)
            .map_err(|e| CoreError::Ocr(e.to_string()))?;
        let mut cmd = command(&self.exe);
        cmd.arg(&input)
            .arg("stdout")
            .args(["-l", &langs, "--psm", "3", "--dpi", "300"]);
        let (ok, out, err) = run(cmd, cancel, Duration::from_secs(300))?;
        if !ok {
            return Err(CoreError::Ocr(
                String::from_utf8_lossy(&err).trim().to_string(),
            ));
        }
        Ok(clean_output(&out))
    }
}

#[cfg(test)]
#[path = "ocr_test.rs"]
mod tests;
