//! Testes de `files.rs`.

use super::*;

const HOUR: Duration = Duration::from_secs(3600);

fn files() -> (tempfile::TempDir, Files) {
    let dir = tempfile::tempdir().unwrap();
    let files = Files::new(dir.path().join("files"), 24 * HOUR).unwrap();
    (dir, files)
}

fn add(files: &Files, kind: Kind, names: &[&str]) -> Uuid {
    let id = Uuid::new_v4();
    let dir = files.create(kind, id).unwrap();
    for n in names {
        std::fs::write(dir.path().join(n), b"x").unwrap();
    }
    dir.keep();
    id
}

#[test]
fn uploaded_names_lose_folders_and_keep_the_format() {
    assert_eq!(upload_name("Livro: 1.PDF").unwrap(), "Livro_ 1.pdf");
    assert_eq!(upload_name("../../etc/passwd.txt").unwrap(), "passwd.txt");
    assert_eq!(upload_name("C:\\x\\a.epub").unwrap(), "a.epub");
    assert_eq!(upload_name(".pdf").unwrap(), "documento.pdf");
    for bad in ["virus.exe", "sem-extensao", ""] {
        assert_eq!(upload_name(bad).unwrap_err().code, "unsupported_format");
    }
}

#[test]
fn only_listed_files_can_be_downloaded() {
    let (_d, f) = files();
    std::fs::write(f.root.join("segredo.txt"), b"x").unwrap();
    let id = add(&f, Kind::Output, &["a.pdf", ".a.pdf.part"]);
    assert!(f.find(Kind::Output, id, "a.pdf").is_ok());
    for name in ["../../segredo.txt", ".a.pdf.part", "", "..", "b.pdf"] {
        assert_eq!(
            f.find(Kind::Output, id, name).unwrap_err().code,
            "not_found",
            "{name}"
        );
    }
    assert!(f.find(Kind::Upload, id, "a.pdf").is_err());
}

#[test]
fn unfinished_folders_are_removed() {
    let (_d, f) = files();
    let id = Uuid::new_v4();
    let pending = f.create(Kind::Output, id).unwrap();
    assert_eq!(f.create(Kind::Output, id).unwrap_err().code, "conflict");
    drop(pending);
    assert!(!f.exists(Kind::Output, id));
}

#[test]
fn pages_are_listed_in_natural_order() {
    let (_d, f) = files();
    let id = add(&f, Kind::Output, &["p10.bmp", "p2.bmp"]);
    let names: Vec<_> = f
        .list(Kind::Output, id)
        .unwrap()
        .iter()
        .map(|p| p.file_name().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["p2.bmp", "p10.bmp"]);
}

#[test]
fn old_files_expire_and_archives_expire_first() {
    let (_d, f) = files();
    let ids = [Kind::Upload, Kind::Output, Kind::Archive].map(|k| (k, add(&f, k, &["a.pdf"])));
    let now = SystemTime::now();
    assert_eq!(f.sweep(now), 0);
    assert_eq!(f.sweep(now + 2 * HOUR), 1);
    assert!(!f.exists(Kind::Archive, ids[2].1));
    assert_eq!(f.sweep(now + 25 * HOUR), 2);
}

#[test]
fn restart_discards_uploads_but_keeps_outputs() {
    let (_d, f) = files();
    let upload = add(&f, Kind::Upload, &["a.pdf"]);
    let output = add(&f, Kind::Output, &["a.xtc"]);
    let again = Files::new(f.root.clone(), 24 * HOUR).unwrap();
    assert!(!again.exists(Kind::Upload, upload));
    assert!(again.exists(Kind::Output, output));
}
