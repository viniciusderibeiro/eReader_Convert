//! Dados do aplicativo em arquivos JSON locais (sem banco de dados, servidor ou telemetria).
//!
//! - Gravação atômica: `.tmp` + rename.
//! - Arquivo ausente: valores padrão. Arquivo corrompido: copiado para `.broken` e substituído
//!   pelos padrões.
//! - `settings.json` tem `schemaVersion`, com migração entre versões.
//! - Nunca guarda conteúdo de documentos nem senhas.

use ereader_core::output::ConflictPolicy;
use ereader_core::pipeline::{OutputInfo, Warning};
use ereader_core::profile::{ProfileFile, default_profiles};
use ereader_core::{ConvertOptions, Format, Limits};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "settings.json";
pub const PRESETS_FILE: &str = "presets.json";
pub const PROFILES_FILE: &str = "profiles.json";
pub const HISTORY_FILE: &str = "history.json";

pub const SCHEMA_VERSION: u32 = 1;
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
    /// Pasta de saída; `None` = mesma pasta do original.
    pub output_dir: Option<PathBuf>,
    pub conflict: ConflictPolicy,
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
            output_dir: None,
            conflict: ConflictPolicy::Rename,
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
        // v0 (protótipo): "historyMax" virou "historyLimit"; "outputFolder" virou "outputDir".
        if let Some(obj) = raw.as_object_mut() {
            if let Some(v) = obj.remove("historyMax") {
                obj.entry("historyLimit").or_insert(v);
            }
            if let Some(v) = obj.remove("outputFolder") {
                obj.entry("outputDir").or_insert(v);
            }
            obj.insert("schemaVersion".into(), 1.into());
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
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    /// Data em milissegundos Unix.
    pub date: u64,
    pub sources: Vec<OutputInfo>,
    pub outputs: Vec<OutputInfo>,
    pub target: Format,
    pub profile_id: String,
    pub preset: Option<String>,
    pub status: HistoryStatus,
    pub error: Option<HistoryError>,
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
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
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
        let mut file: HistoryFile = self.load(HISTORY_FILE);
        file.entries.insert(0, entry);
        file.entries
            .truncate(limit.clamp(HISTORY_MIN, HISTORY_MAX) as usize);
        self.save(HISTORY_FILE, &file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().join("dados")).unwrap();
        (dir, s)
    }

    #[test]
    fn missing_files_use_defaults() {
        let (_d, s) = store();
        assert_eq!(s.load_settings(), Settings::default());
        assert!(s.load::<HistoryFile>(HISTORY_FILE).entries.is_empty());
        assert_eq!(s.load_profiles(), default_profiles());
        assert!(s.dir().join(PROFILES_FILE).exists());
    }

    #[test]
    fn corrupt_file_is_quarantined() {
        let (_d, s) = store();
        std::fs::write(s.dir().join(SETTINGS_FILE), "{ quebrado").unwrap();
        assert_eq!(s.load_settings(), Settings::default());
        assert_eq!(
            std::fs::read_to_string(s.dir().join("settings.json.broken")).unwrap(),
            "{ quebrado"
        );
        std::fs::write(s.dir().join(SETTINGS_FILE), "42").unwrap();
        s.load_settings();
        assert!(s.dir().join("settings.json.2.broken").exists());
    }

    #[test]
    fn save_is_atomic_and_round_trips() {
        let (_d, s) = store();
        // history_limit abaixo do mínimo → 50
        let st = Settings {
            theme: Theme::Light,
            history_limit: 10,
            ..Default::default()
        };
        s.save_settings(&st).unwrap();
        let back = s.load_settings();
        assert_eq!(back.theme, Theme::Light);
        assert_eq!(back.history_limit, HISTORY_MIN);
        assert!(!s.dir().join("settings.json.tmp").exists());
    }

    #[test]
    fn migrates_v0() {
        let (_d, s) = store();
        std::fs::write(
            s.dir().join(SETTINGS_FILE),
            r#"{"theme":"light","historyMax":500,"outputFolder":"C:/saida"}"#,
        )
        .unwrap();
        let st = s.load_settings();
        assert_eq!(st.schema_version, SCHEMA_VERSION);
        assert_eq!(st.history_limit, 500);
        assert_eq!(st.output_dir, Some(PathBuf::from("C:/saida")));
    }

    #[test]
    fn history_is_capped() {
        let (_d, s) = store();
        for i in 0..60 {
            let e = HistoryEntry {
                id: i.to_string(),
                date: i,
                sources: vec![],
                outputs: vec![],
                target: Format::Xtc,
                profile_id: "x".into(),
                preset: None,
                status: HistoryStatus::Success,
                error: None,
                pages: 1,
                warnings: vec![],
                elapsed_ms: 0,
            };
            s.append_history(e, 50).unwrap();
        }
        let h: HistoryFile = s.load(HISTORY_FILE);
        assert_eq!(h.entries.len(), 50);
        assert_eq!(h.entries[0].id, "59", "mais recente primeiro");
    }
}
