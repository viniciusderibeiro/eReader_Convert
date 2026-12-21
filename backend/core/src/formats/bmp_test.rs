//! Testes de `bmp.rs`.

use super::*;
use image::Luma;

#[test]
fn natural_order() {
    let mut v: Vec<PathBuf> = ["p10.bmp", "p2.bmp", "P1.bmp"]
        .iter()
        .map(PathBuf::from)
        .collect();
    natural_sort(&mut v);
    let names: Vec<_> = v.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["P1.bmp", "p2.bmp", "p10.bmp"]);
}

#[test]
fn write_then_read_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let img = GrayImage::from_fn(7, 5, |x, y| Luma([((x * 30 + y * 7) % 256) as u8]));
    let p = dir.path().join("a.bmp");
    let mut f = std::fs::File::create(&p).unwrap();
    write_gray_bmp(&mut f, &img).unwrap();
    drop(f);
    assert_eq!(
        crate::format::sniff(&std::fs::read(&p).unwrap()),
        Some(crate::Format::Bmp)
    );
    let mut src = BmpSource::open(vec![p], &Limits::default()).unwrap();
    let hint = RenderHint {
        max_width: 10,
        max_height: 10,
    };
    assert_eq!(src.render_page(0, hint).unwrap(), img);
}

#[test]
fn rejects_corrupt_and_oversized() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("bad.bmp");
    std::fs::write(&p, b"BM\x00\x00garbage-garbage-garbage-garbage").unwrap();
    assert!(BmpSource::open(vec![p], &Limits::default()).is_err());

    let big = dir.path().join("big.bmp");
    let mut f = std::fs::File::create(&big).unwrap();
    write_gray_bmp(&mut f, &GrayImage::new(300, 10)).unwrap();
    drop(f);
    let limits = Limits {
        max_render_dimension: 200,
        ..Limits::default()
    };
    assert_eq!(
        BmpSource::open(vec![big], &limits).err().unwrap().code(),
        "limit_exceeded"
    );
}

#[test]
fn names_are_numbered() {
    assert_eq!(output_names("livro", 1), ["livro.bmp"]);
    assert_eq!(output_names("livro", 2), ["livro_001.bmp", "livro_002.bmp"]);
    assert_eq!(output_names("x", 1200)[0], "x_0001.bmp");
}

#[test]
fn group_title_drops_the_page_number() {
    assert_eq!(group_title("manga_001"), "manga");
    assert_eq!(group_title("Volume 2 - 010"), "Volume 2");
    assert_eq!(group_title("001"), "001");
}
