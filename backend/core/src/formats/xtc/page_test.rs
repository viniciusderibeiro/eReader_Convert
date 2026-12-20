//! Testes de `page.rs`.

use super::*;

#[test]
fn xtg_header_and_bits() {
    // 10×2: primeira linha preta com o pixel 9 branco; segunda toda branca.
    let mut img = GrayImage::from_pixel(10, 2, Luma([0]));
    img.put_pixel(9, 0, Luma([255]));
    for x in 0..10 {
        img.put_pixel(x, 1, Luma([255]));
    }
    let bytes = encode_xtg(&img).unwrap();
    assert_eq!(&bytes[..4], b"XTG\0");
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 10);
    assert_eq!(
        u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]),
        4
    );
    assert_eq!(&bytes[22..], &[0x00, 0b0100_0000, 0xFF, 0b1100_0000]);
    assert_eq!(decode(&bytes, &Limits::default()).unwrap(), img);
}

#[test]
fn xth_layout_480x800_matches_spec_sizes() {
    let img = GrayImage::from_pixel(480, 800, Luma([255]));
    let bytes = encode_xth(&img).unwrap();
    assert_eq!(&bytes[..4], b"XTH\0");
    assert_eq!(bytes.len(), 22 + 96_000);
    assert!(
        bytes[22..].iter().all(|&b| b == 0),
        "branco = valor 0 nos dois planos"
    );
}

#[test]
fn xth_column_order_and_value_mapping() {
    // 2×8: coluna direita (x=1) vem primeiro. Pixel (1,0) preto, (0,0) cinza claro.
    let mut img = GrayImage::from_pixel(2, 8, Luma([255]));
    img.put_pixel(1, 0, Luma([0])); // valor 3 → bit alto 1, bit baixo 1
    img.put_pixel(0, 0, Luma([170])); // valor 2 → bit alto 1, bit baixo 0
    img.put_pixel(0, 7, Luma([85])); // valor 1 → bit alto 0, bit baixo 1
    let b = encode_xth(&img).unwrap();
    let (p1, p2) = (&b[22..24], &b[24..26]);
    assert_eq!(p1, &[0x80, 0x80]);
    assert_eq!(p2, &[0x80, 0x01]);
    assert_eq!(decode(&b, &Limits::default()).unwrap(), img);
}

#[test]
fn xth_round_trip_odd_height() {
    let img = GrayImage::from_fn(13, 11, |x, y| {
        Luma([[0, 85, 170, 255][((x + y) % 4) as usize]])
    });
    let b = encode_xth(&img).unwrap();
    assert_eq!(b.len(), 22 + 2 * 13 * 2);
    assert_eq!(decode(&b, &Limits::default()).unwrap(), img);
}

#[test]
fn rejects_bad_headers() {
    let img = GrayImage::from_pixel(8, 8, Luma([0]));
    let mut b = encode_xtg(&img).unwrap();
    assert!(decode(&b[..20], &Limits::default()).is_err());
    b[9] = 1; // compressão
    assert!(decode(&b, &Limits::default()).is_err());
    let mut b = encode_xtg(&img).unwrap();
    b[10] = 99; // dataSize
    assert!(decode(&b, &Limits::default()).is_err());
    let b = encode_xtg(&img).unwrap();
    assert!(decode(&b[..b.len() - 1], &Limits::default()).is_err());
}

proptest::proptest! {
    #[test]
    fn decode_never_panics(data in proptest::collection::vec(proptest::num::u8::ANY, 0..200)) {
        let _ = decode(&data, &Limits::default());
    }
}
