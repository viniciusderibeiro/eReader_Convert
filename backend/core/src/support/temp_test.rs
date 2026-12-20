//! Testes de `temp.rs`.

use super::*;

#[test]
fn job_dir_is_removed_on_drop() {
    let d = job_dir().unwrap();
    let p = d.path().to_path_buf();
    std::fs::write(p.join("x.png"), b"1").unwrap();
    assert!(p.starts_with(base_dir()));
    drop(d);
    assert!(!p.exists());
}

#[cfg(unix)]
#[test]
fn base_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let _d = job_dir().unwrap();
    let mode = std::fs::metadata(base_dir()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
