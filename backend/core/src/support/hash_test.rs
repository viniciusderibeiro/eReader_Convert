//! Testes de `hash.rs`.

use super::*;

#[test]
fn known_vector() {
    assert_eq!(
        sha256_bytes(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn file_matches_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.bin");
    let data: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&p, &data).unwrap();
    assert_eq!(sha256_file(&p).unwrap(), sha256_bytes(&data));
}
