//! Dados do aplicativo em arquivos JSON no volume do contêiner (sem banco de dados ou telemetria).
//!
//! - Gravação atômica: `.tmp` + rename.
//! - Arquivo ausente: valores padrão. Arquivo corrompido: copiado para `.broken` e substituído
//!   pelos padrões.
//! - `settings.json` tem `schemaVersion`, com migração entre versões.
//! - Nunca guarda conteúdo de documentos nem senhas.

use ereader_core::pipeline::{OutputInfo, Warning};
use ereader_core::profile::{ProfileFile, default_profiles};
use ereader_core::{ConvertOptions, Format, Limits};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use uuid::Uuid;

use crate::error::ApiError;

pub const SETTINGS_FILE: &str = "settings.json";
pub const PRESETS_FILE: &str = "presets.json";
pub const PROFILES_FILE: &str = "profiles.json";
pub const HISTORY_FILE: &str = "history.json";

pub const SCHEMA_VERSION: u32 = 3;
pub const HISTORY_MIN: u32 = 50;
pub const HISTORY_MAX: u32 = 2_000;
pub const HISTORY_DEFAULT: u32 = 200;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub theme: Theme,
    pub history_limit: u32,
    pub profile_id: String,
    pub options: ConvertOptions,
    pub limits: Limits,
    pub locale: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            theme: Theme::Dark,
            history_limit: HISTORY_DEFAULT,
            profile_id: "xteink-x4-classic".into(),
            options: ConvertOptions::default(),
            limits: Limits::default(),
            locale: "pt-BR".into(),
        }
    }
}

impl Settings {
    /// Corrige valores fora dos intervalos permitidos.
    pub fn normalized(mut self) -> Self {
        self.schema_version = SCHEMA_VERSION;
        self.history_limit = self.history_limit.clamp(HISTORY_MIN, HISTORY_MAX);
        if self.limits.validate().is_err() {
            self.limits = Limits::default();
        }
        self.options.image = self.options.image.sanitized();
        self.options.text = self.options.text.sanitized();
        self
    }
}

/// Migra o JSON bruto de versões anteriores para a atual.
pub fn migrate_settings(mut raw: serde_json::Value) -> serde_json::Value {
    let version = raw
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    if version < 1 {
        // v0 (protótipo): "historyMax" virou "historyLimit".
        if let Some(obj) = raw.as_object_mut() {
            if let Some(v) = obj.remove("historyMax") {
                obj.entry("historyLimit").or_insert(v);
            }
            obj.insert("schemaVersion".into(), 1.into());
        }
    }
    if version < 2 {
        // v1 gravava todas as opções mesmo sem escolha do usuário. O recorte de margens passou a vir
        // ligado e o pontilhamento, com intensidade total: os valores antigos eram só o padrão da época.
        if let Some(image) = raw
            .pointer_mut("/options/image")
            .and_then(serde_json::Value::as_object_mut)
        {
            if image.get("cropMargins") == Some(&false.into()) {
                image.remove("cropMargins");
            }
            let strength = image
                .get("ditherStrength")
                .and_then(serde_json::Value::as_f64);
            if strength.is_some_and(|s| (s - 0.8).abs() < 1e-6) {
                image.remove("ditherStrength");
            }
        }
        if let Some(obj) = raw.as_object_mut() {
            obj.insert("schemaVersion".into(), 2.into());
        }
    }
    if version < 3 {
        // v3: "justify" virou "align" (original, justify ou left).
        if let Some(text) = raw
            .pointer_mut("/options/text")
            .and_then(serde_json::Value::as_object_mut)
            && text.remove("justify") == Some(false.into())
        {
            text.insert("align".into(), "left".into());
        }
        if let Some(obj) = raw.as_object_mut() {
            obj.insert("schemaVersion".into(), 3.into());
        }
    }
    raw
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub profile_id: String,
    pub options: ConvertOptions,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PresetFile {
    pub presets: Vec<Preset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryStatus {
    Success,
    Error,
    Cancelled,
}

/// Arquivo de origem ou de saída: só o nome, sem o caminho interno do servidor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

impl From<&OutputInfo> for FileRef {
    fn from(o: &OutputInfo) -> Self {
        Self {
            name: o
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            sha256: o.sha256.clone(),
            bytes: o.bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    /// O mesmo identificador da pasta com os arquivos convertidos.
    pub id: Uuid,
    /// Data em milissegundos Unix.
    pub date: u64,
    pub sources: Vec<FileRef>,
    pub outputs: Vec<FileRef>,
    pub target: Format,
    pub profile_id: String,
    pub status: HistoryStatus,
    pub error: Option<ApiError>,
    pub pages: usize,
    #[serde(default)]
    pub warnings: Vec<Warning>,
    #[serde(default)]
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryFile {
    pub entries: Vec<HistoryEntry>,
}

/// Acesso aos arquivos do diretório de dados.
#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    /// Uma alteração por vez: requisições simultâneas não podem perder a gravação uma da outra.
    writing: Mutex<()>,
}

impl Store {
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            writing: Mutex::new(()),
        })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Copia o arquivo corrompido para `<nome>.broken` (sem apagar cópias anteriores).
    fn quarantine(&self, name: &str) {
        let src = self.path(name);
        let mut dst = self.path(&format!("{name}.broken"));
        let mut n = 2;
        while dst.exists() {
            dst = self.path(&format!("{name}.{n}.broken"));
            n += 1;
        }
        if let Err(e) = std::fs::copy(&src, &dst) {
            tracing::warn!("não foi possível copiar {name} para .broken: {e}");
        } else {
            tracing::warn!("{name} corrompido; cópia salva em {}", dst.display());
        }
    }

    fn read_raw(&self, name: &str) -> Option<String> {
        match std::fs::read_to_string(self.path(name)) {
            Ok(s) => Some(s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                tracing::warn!("falha ao ler {name}: {e}");
                None
            }
        }
    }

    pub fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let Some(raw) = self.read_raw(name) else {
            return T::default();
        };
        match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => {
                self.quarantine(name);
                T::default()
            }
        }
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(value)?;
        let tmp = self.path(&format!("{name}.tmp"));
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&json)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, self.path(name))
    }

    /// Lê, altera e grava um arquivo sem que outra requisição grave no meio.
    pub fn update<T: Serialize + DeserializeOwned + Default>(
        &self,
        name: &str,
        change: impl FnOnce(&mut T),
    ) -> std::io::Result<T> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut value = self.load(name);
        change(&mut value);
        self.save(name, &value)?;
        Ok(value)
    }

    pub fn load_settings(&self) -> Settings {
        let Some(raw) = self.read_raw(SETTINGS_FILE) else {
            return Settings::default();
        };
        let parsed = serde_json::from_str::<serde_json::Value>(&raw)
            .map(migrate_settings)
            .and_then(serde_json::from_value::<Settings>);
        match parsed {
            Ok(s) => s.normalized(),
            Err(_) => {
                self.quarantine(SETTINGS_FILE);
                Settings::default()
            }
        }
    }

    pub fn save_settings(&self, s: &Settings) -> std::io::Result<()> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        self.save(SETTINGS_FILE, &s.clone().normalized())
    }

    /// Perfis do usuário; grava os padrões na primeira execução para facilitar a edição.
    pub fn load_profiles(&self) -> ProfileFile {
        let Some(raw) = self.read_raw(PROFILES_FILE) else {
            let defaults = default_profiles();
            if let Err(e) = self.save(PROFILES_FILE, &defaults) {
                tracing::warn!("não foi possível gravar profiles.json: {e}");
            }
            return defaults;
        };
        match ProfileFile::parse(&raw) {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("profiles.json inválido: {e}");
                self.quarantine(PROFILES_FILE);
                default_profiles()
            }
        }
    }

    pub fn append_history(&self, entry: HistoryEntry, limit: u32) -> std::io::Result<()> {
        self.update(HISTORY_FILE, |file: &mut HistoryFile| {
            file.entries.insert(0, entry);
            file.entries
                .truncate(limit.clamp(HISTORY_MIN, HISTORY_MAX) as usize);
        })
        .map(drop)
    }
}

#[cfg(test)]
#[path = "storage_test.rs"]
mod tests;
