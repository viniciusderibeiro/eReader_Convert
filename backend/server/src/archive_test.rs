//! Testes de `archive.rs`.

use super::*;

#[test]
fn archive_is_named_after_a_single_document() {
    let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
    let pages = paths(&["livro_001.bmp", "livro_002.bmp"]);
    assert_eq!(archive_name(std::slice::from_ref(&pages)), "livro.zip");
    assert_eq!(archive_name(&[paths(&["1984.pdf"])]), "1984.zip");
    assert_eq!(archive_name(&[pages.clone(), pages]), "eReader Convert.zip");
}

#[test]
fn repeated_names_are_kept_apart() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for sub in ["a", "b"] {
        let folder = dir.path().join(sub);
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("livro.xtc");
        std::fs::write(&file, sub).unwrap();
        files.push(file);
    }
    let target = dir.path().join("x.zip");
    write(&target, &files).unwrap();
    let mut zip = zip::ZipArchive::new(File::open(&target).unwrap()).unwrap();
    let names: Vec<_> = (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut text = String::new();
            std::io::Read::read_to_string(&mut f, &mut text).unwrap();
            (f.name().unwrap().to_string(), text)
        })
        .collect();
    assert_eq!(
        names,
        [
            ("livro.xtc".to_string(), "a".to_string()),
            ("livro (2).xtc".to_string(), "b".to_string())
        ]
    );
}
