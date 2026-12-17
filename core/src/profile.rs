//! Perfis de dispositivo, definidos em JSON para incluir aparelhos sem alterar o código.

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::format::Format;

const DEFAULT_PROFILES: &str = include_str!("../assets/profiles.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProfile {
    pub id: String,
    pub name: String,
    /// Largura da tela em pixels, na orientação retrato.
    pub width: u32,
    /// Altura da tela em pixels, na orientação retrato.
    pub height: u32,
    /// Densidade aproximada, usada para converter pontos tipográficos em pixels.
    pub ppi: u32,
    /// Formatos aceitos pelo aparelho.
    pub formats: Vec<Format>,
    pub default_format: Format,
    /// Falso quando a resolução ainda não foi confirmada no aparelho.
    #[serde(default = "yes")]
    pub confirmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

fn yes() -> bool {
    true
}

impl DeviceProfile {
    pub fn allows(&self, format: Format) -> bool {
        self.formats.contains(&format)
    }

    pub fn ensure_allows(&self, format: Format) -> Result<()> {
        if self.allows(format) {
            Ok(())
        } else {
            Err(CoreError::FormatNotAllowed {
                format: format.label().into(),
                profile: self.name.clone(),
            })
        }
    }

    pub fn validate(&self) -> Result<()> {
        let bad = |m: &str| {
            Err(CoreError::InvalidConfig(format!(
                "perfil '{}': {m}",
                self.id
            )))
        };
        if self.id.trim().is_empty() {
            return bad("id vazio");
        }
        if !(16..=8000).contains(&self.width) || !(16..=8000).contains(&self.height) {
            return bad("resolução fora do intervalo 16–8000");
        }
        if !(50..=1200).contains(&self.ppi) {
            return bad("ppi fora do intervalo 50–1200");
        }
        if self.formats.is_empty() || !self.allows(self.default_format) {
            return bad("formato padrão não está entre os formatos aceitos");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFile {
    pub version: u32,
    pub profiles: Vec<DeviceProfile>,
}

impl ProfileFile {
    pub fn parse(json: &str) -> Result<Self> {
        let file: Self = serde_json::from_str(json)
            .map_err(|e| CoreError::InvalidConfig(format!("perfis: {e}")))?;
        if file.profiles.is_empty() {
            return Err(CoreError::InvalidConfig("nenhum perfil definido".into()));
        }
        let mut seen = std::collections::HashSet::new();
        for p in &file.profiles {
            p.validate()?;
            if !seen.insert(p.id.as_str()) {
                return Err(CoreError::InvalidConfig(format!(
                    "perfil duplicado: {}",
                    p.id
                )));
            }
        }
        Ok(file)
    }

    pub fn find(&self, id: &str) -> Option<&DeviceProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }
}

/// Perfis embutidos no aplicativo.
pub fn default_profiles() -> ProfileFile {
    // O JSON embutido é validado em teste; em caso improvável de falha, devolve o X4 Classic.
    ProfileFile::parse(DEFAULT_PROFILES).unwrap_or_else(|_| ProfileFile {
        version: 1,
        profiles: vec![x4_classic()],
    })
}

pub fn x4_classic() -> DeviceProfile {
    DeviceProfile {
        id: "xteink-x4-classic".into(),
        name: "Xteink X4 Classic".into(),
        width: 480,
        height: 800,
        ppi: 217,
        formats: Format::ALL.to_vec(),
        default_format: Format::Xtch,
        confirmed: true,
        notes: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_profiles_are_valid() {
        let f = ProfileFile::parse(DEFAULT_PROFILES).unwrap();
        let classic = f.find("xteink-x4-classic").unwrap();
        assert_eq!((classic.width, classic.height), (480, 800));
        assert!(classic.allows(Format::Xtc) && classic.allows(Format::Xtch));
        assert!(!f.find("xteink-x4-pro").unwrap().confirmed);
    }

    #[test]
    fn rejects_invalid_profiles() {
        let bad = r#"{"version":1,"profiles":[{"id":"x","name":"x","width":0,"height":800,
            "ppi":217,"formats":["pdf"],"defaultFormat":"pdf"}]}"#;
        assert!(ProfileFile::parse(bad).is_err());
        let wrong_default = r#"{"version":1,"profiles":[{"id":"x","name":"x","width":480,
            "height":800,"ppi":217,"formats":["pdf"],"defaultFormat":"xtc"}]}"#;
        assert!(ProfileFile::parse(wrong_default).is_err());
        assert!(ProfileFile::parse("não é json").is_err());
    }

    #[test]
    fn format_not_allowed() {
        let mut p = x4_classic();
        p.formats = vec![Format::Pdf];
        p.default_format = Format::Pdf;
        assert_eq!(
            p.ensure_allows(Format::Xtc).unwrap_err().code(),
            "format_not_allowed"
        );
    }
}
