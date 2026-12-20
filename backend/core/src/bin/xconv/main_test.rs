//! Testes de `main.rs` (CLI xconv).

use super::*;

fn cli(args: &[&str]) -> Result<(), String> {
    run(args.iter().map(ToString::to_string))
}

#[test]
fn rejects_invalid_arguments() {
    assert_eq!(cli(&[]).unwrap_err(), HELP);
    assert!(cli(&["a.pdf", "--nada"]).unwrap_err().contains("--nada"));
    assert!(cli(&["a.pdf", "--to", "docx"]).is_err());
    assert!(cli(&["a.pdf", "--contrast", "x"]).is_err());
    assert!(cli(&["a.pdf", "--to"]).unwrap_err().contains("--to"));
}

#[test]
fn converts_to_the_requested_folder_and_name() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("origem.txt");
    std::fs::write(&source, "Um texto de exemplo.").unwrap();
    let out = dir.path().to_string_lossy();
    cli(&[
        &source.to_string_lossy(),
        "--to",
        "epub",
        "--out",
        &out,
        "--name",
        "livro",
    ])
    .unwrap();
    assert!(dir.path().join("livro.epub").is_file());
}
