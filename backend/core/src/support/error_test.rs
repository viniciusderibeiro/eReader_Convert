//! Testes de `error.rs`.

use super::*;

#[test]
fn codes_are_stable_snake_case() {
    let samples = [
        CoreError::UnsupportedFormat,
        CoreError::corrupt("x"),
        CoreError::Cancelled,
        CoreError::PasswordRequired,
    ];
    for e in samples {
        let code = e.code();
        assert!(
            code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{code}"
        );
    }
}
