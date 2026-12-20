//! Testes de `limits.rs`.

use super::*;

#[test]
fn defaults_match_requirements() {
    let l = Limits::default();
    assert_eq!(l.max_file_bytes, 500 * MB);
    assert_eq!(l.max_pages, 5_000);
    assert!(l.validate().is_ok());
}

#[test]
fn rejects_over_limits() {
    let l = Limits::default();
    assert!(l.check_file_size(501 * MB).is_err());
    assert!(l.check_file_size(500 * MB).is_ok());
    assert!(l.check_pages(5_001).is_err());
    assert!(l.check_dimensions(0, 10).is_err());
    assert!(l.check_dimensions(9_000, 10).is_err());
    assert!(l.check_dimensions(480, 800).is_ok());
}

#[test]
fn partial_json_uses_defaults() {
    let l: Limits = serde_json::from_str(r#"{"maxPages": 10}"#).unwrap_or_default();
    assert_eq!(l.max_pages, 10);
    assert_eq!(l.max_file_bytes, 500 * MB);
}
