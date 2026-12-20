//! Testes de `options.rs`.

use super::*;

#[test]
fn depth_follows_target() {
    let mut o = ConvertOptions {
        depth: Depth::Gray8,
        ..Default::default()
    };
    o.target = Format::Xtc;
    assert_eq!(o.effective_depth(), Depth::Mono);
    o.target = Format::Xtch;
    assert_eq!(o.effective_depth(), Depth::Gray4);
    o.target = Format::Pdf;
    assert_eq!(o.effective_depth(), Depth::Gray8);
}

#[test]
fn json_round_trip_with_partial_input() {
    let o: ConvertOptions =
        serde_json::from_str(r#"{"target":"pdf","image":{"contrast":20}}"#).unwrap();
    assert_eq!(o.target, Format::Pdf);
    assert_eq!(o.image.contrast, 20);
    assert!(o.image.dither);
    let back: ConvertOptions = serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
    assert_eq!(back, o);
}

#[test]
fn text_options_are_clamped() {
    let t = TextOptions {
        font_size: f32::NAN,
        margin_mm: -5.0,
        ..Default::default()
    }
    .sanitized();
    assert_eq!(t.font_size, TextOptions::default().font_size);
    assert_eq!(t.margin_mm, 0.0);
}
