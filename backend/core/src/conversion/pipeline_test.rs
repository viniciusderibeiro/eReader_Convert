//! Testes de `pipeline.rs`.

use super::*;

#[test]
fn warnings_for_common_cases() {
    let opts = |t| ConvertOptions {
        target: t,
        ..Default::default()
    };
    let codes = |w: Vec<Warning>| w.into_iter().map(|w| w.code).collect::<Vec<_>>();
    assert!(
        codes(plan_warnings(Format::Pdf, Some(false), &opts(Format::Txt)))
            .contains(&"ocr".to_string())
    );
    assert!(
        !codes(plan_warnings(Format::Pdf, Some(true), &opts(Format::Txt)))
            .contains(&"ocr".to_string())
    );
    assert!(
        codes(plan_warnings(Format::Xtc, None, &opts(Format::Xtch)))
            .contains(&"tones_not_recovered".to_string())
    );
    assert!(
        codes(plan_warnings(Format::Epub, Some(true), &opts(Format::Xtc)))
            .contains(&"layout_simplified".to_string())
    );
}
