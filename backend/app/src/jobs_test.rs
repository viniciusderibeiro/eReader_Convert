//! Testes de `jobs.rs`.

use super::*;

#[test]
fn cancel_reaches_token() {
    let jobs = Jobs::default();
    let t = jobs.start("a");
    assert!(jobs.cancel("a"));
    assert!(t.is_cancelled());
    jobs.finish("a");
    assert!(!jobs.cancel("a"));
}
