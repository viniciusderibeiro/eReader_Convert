//! Testes de `error.rs`.

use super::*;
use std::path::PathBuf;

#[test]
fn core_errors_keep_their_code_and_get_a_status() {
    let e = ApiError::from(CoreError::WrongPassword);
    assert_eq!(e.code, "wrong_password");
    assert_eq!(e.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let e = ApiError::from(CoreError::LimitExceeded("x".into()));
    assert_eq!(e.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn internal_paths_are_not_exposed() {
    let e = ApiError::from(CoreError::NotFound(PathBuf::from("/data/files/x")));
    assert_eq!(e.status(), StatusCode::NOT_FOUND);
    assert!(!e.message.contains("/data"));
}
