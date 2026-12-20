//! Testes de `profile.rs`.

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
