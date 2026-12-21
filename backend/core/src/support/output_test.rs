//! Testes de `output.rs`.

use super::*;
use std::io::Write;

#[test]
fn sanitizes_names() {
    assert_eq!(
        sanitize_stem("a/b\\c:d*e?f\"g<h>i|j"),
        "a_b_c_d_e_f_g_h_i_j"
    );
    assert_eq!(sanitize_stem("  ..oculto. "), "oculto");
    assert_eq!(sanitize_stem("CON"), "_CON");
    assert_eq!(sanitize_stem("com1.livro"), "_com1.livro");
    assert_eq!(sanitize_stem(""), "documento");
    assert_eq!(sanitize_stem("../../etc/passwd"), "_.._etc_passwd");
    assert_eq!(
        sanitize_stem(&"x".repeat(400)).chars().count(),
        MAX_STEM_CHARS
    );
    assert_eq!(sanitize_stem("Livro\u{0007}bom"), "Livro_bom");
}

#[test]
fn long_names_in_any_script_fit_the_linux_limit() {
    let stem = sanitize_stem(&"漢".repeat(400));
    assert_eq!(stem.len() % 3, 0, "não corta um caractere ao meio");
    let dir = tempfile::tempdir().unwrap();
    let mut set = OutputSet::new();
    let target = dir.path().join(format!("{stem}_0001.xtch"));
    write!(set.create(&target).unwrap(), "x").unwrap();
    set.commit().unwrap();
    assert!(target.exists());
}

fn single(ext: &'static str) -> impl Fn(&str) -> Vec<String> {
    move |s| vec![format!("{s}.{ext}")]
}

#[test]
fn conflict_rename_adds_suffix() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("livro.xtc"), b"a").unwrap();
    std::fs::write(dir.path().join("livro (2).xtc"), b"a").unwrap();
    let out = resolve_group(
        dir.path(),
        "livro",
        ConflictPolicy::Rename,
        &[],
        single("xtc"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(out[0], dir.path().join("livro (3).xtc"));
}

#[test]
fn conflict_skip_and_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("livro.xtc"), b"a").unwrap();
    let skip = resolve_group(
        dir.path(),
        "livro",
        ConflictPolicy::Skip,
        &[],
        single("xtc"),
    )
    .unwrap();
    assert!(skip.is_none());
    let over = resolve_group(
        dir.path(),
        "livro",
        ConflictPolicy::Overwrite,
        &[],
        single("xtc"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(over[0], dir.path().join("livro.xtc"));
}

#[test]
fn never_targets_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("livro.pdf");
    std::fs::write(&original, b"%PDF-").unwrap();
    for policy in [
        ConflictPolicy::Overwrite,
        ConflictPolicy::Skip,
        ConflictPolicy::Rename,
    ] {
        let out = resolve_group(
            dir.path(),
            "livro",
            policy,
            std::slice::from_ref(&original),
            single("pdf"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out[0], dir.path().join("livro (2).pdf"));
    }
}

#[test]
fn group_conflict_applies_to_all_members() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("livro_0002.bmp"), b"a").unwrap();
    let names = |s: &str| (1..=3).map(|i| format!("{s}_{i:04}.bmp")).collect();
    let out = resolve_group(dir.path(), "livro", ConflictPolicy::Rename, &[], names)
        .unwrap()
        .unwrap();
    assert!(
        out.iter()
            .all(|p| p.to_string_lossy().contains("livro (2)_"))
    );
}

#[test]
fn dropped_set_removes_temporaries_and_keeps_existing() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("livro.xtc");
    std::fs::write(&target, b"existente").unwrap();
    {
        let mut set = OutputSet::new();
        let mut w = set.create(&target).unwrap();
        w.write_all(b"novo").unwrap();
    }
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "temporário deveria ter sido apagado");
    assert_eq!(std::fs::read(&target).unwrap(), b"existente");
}

#[test]
fn commit_publishes() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("novo.txt");
    let mut set = OutputSet::new();
    {
        let mut w = set.create(&target).unwrap();
        w.write_all(b"ok").unwrap();
        w.flush().unwrap();
    }
    let done = set.commit().unwrap();
    assert_eq!(done, vec![target.clone()]);
    assert_eq!(std::fs::read(&target).unwrap(), b"ok");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
