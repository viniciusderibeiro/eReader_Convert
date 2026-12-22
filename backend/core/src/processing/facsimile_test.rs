//! Testes de `facsimile.rs`.

use super::*;
use crate::model::{EncodedImage, FacsimileRow};

/// Quatro palavras de 100 pixels, 20 de espaço.
fn block(indent: u32) -> Facsimile {
    let words: Vec<(u32, u32)> = (0..4).map(|i| (i * 120, i * 120 + 100)).collect();
    let mut img = GrayImage::from_pixel(460, 20, Luma([255]));
    for &(l, r) in &words {
        (l..r).for_each(|x| (4..16).for_each(|y| img.put_pixel(x, y, Luma([0]))));
    }
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).unwrap();
    Facsimile {
        rows: vec![FacsimileRow {
            image: EncodedImage {
                bytes: png.into_inner(),
                mime: "image/png".into(),
            },
            indent,
            words,
            gap: true,
        }],
        pitch: 10.0,
        text: String::new(),
    }
}

fn ink(img: &GrayImage) -> usize {
    img.pixels().filter(|p| p.0[0] < 128).count()
}

#[test]
fn wide_rows_wrap_between_words() {
    let fits = compose(&block(0), 480, 10.0);
    assert_eq!(fits.len(), 1);
    assert!(fits[0].gap);
    let wrapped = compose(&block(0), 260, 10.0);
    assert_eq!(wrapped.len(), 2);
    assert!(!wrapped[1].gap, "a continuação não abre espaço");
    let total: usize = wrapped.iter().map(|s| ink(&s.image)).sum();
    assert_eq!(total, ink(&fits[0].image), "nenhuma palavra se perde");
    assert!(wrapped.iter().all(|s| s.image.width() == 260));
}

#[test]
fn a_word_wider_than_the_screen_is_reduced() {
    let strips = compose(&block(40), 80, 10.0);
    assert_eq!(strips.len(), 4);
    assert!(strips.iter().all(|s| ink(&s.image) > 0));
}

#[test]
fn stack_joins_everything() {
    let strips = compose(&block(0), 260, 10.0);
    let all = stack(&strips).unwrap();
    assert_eq!(
        ink(&all),
        strips.iter().map(|s| ink(&s.image)).sum::<usize>()
    );
    assert!(stack(&[]).is_none());
}
