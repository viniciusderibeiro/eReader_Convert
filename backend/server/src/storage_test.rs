//! Testes de `storage.rs`.

use super::*;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::new(dir.path().join("dados")).unwrap();
    (dir, s)
}

#[test]
fn missing_files_use_defaults() {
    let (_d, s) = store();
    assert_eq!(s.load_settings(), Settings::default());
    assert!(s.load::<HistoryFile>(HISTORY_FILE).entries.is_empty());
    assert_eq!(s.load_profiles(), default_profiles());
    assert!(s.dir.join(PROFILES_FILE).exists());
}

#[test]
fn corrupt_file_is_quarantined() {
    let (_d, s) = store();
    std::fs::write(s.dir.join(SETTINGS_FILE), "{ quebrado").unwrap();
    assert_eq!(s.load_settings(), Settings::default());
    assert_eq!(
        std::fs::read_to_string(s.dir.join("settings.json.broken")).unwrap(),
        "{ quebrado"
    );
    std::fs::write(s.dir.join(SETTINGS_FILE), "42").unwrap();
    s.load_settings();
    assert!(s.dir.join("settings.json.2.broken").exists());
}

#[test]
fn save_is_atomic_and_round_trips() {
    let (_d, s) = store();
    // history_limit abaixo do mínimo → 50
    let st = Settings {
        theme: Theme::Light,
        history_limit: 10,
        ..Default::default()
    };
    s.save_settings(&st).unwrap();
    let back = s.load_settings();
    assert_eq!(back.theme, Theme::Light);
    assert_eq!(back.history_limit, HISTORY_MIN);
    assert!(!s.dir.join("settings.json.tmp").exists());
}

#[test]
fn migrates_v0() {
    let (_d, s) = store();
    std::fs::write(
        s.dir.join(SETTINGS_FILE),
        r#"{"theme":"light","historyMax":500}"#,
    )
    .unwrap();
    let st = s.load_settings();
    assert_eq!(st.schema_version, SCHEMA_VERSION);
    assert_eq!(st.history_limit, 500);
}

#[test]
fn history_is_capped() {
    let (_d, s) = store();
    for i in 0..60 {
        let e = HistoryEntry {
            id: Uuid::from_u128(u128::from(i)),
            date: i,
            sources: vec![],
            outputs: vec![],
            target: Format::Xtc,
            profile_id: "x".into(),
            status: HistoryStatus::Success,
            error: None,
            pages: 1,
            warnings: vec![],
            elapsed_ms: 0,
        };
        s.append_history(e, 50).unwrap();
    }
    let h: HistoryFile = s.load(HISTORY_FILE);
    assert_eq!(h.entries.len(), 50);
    assert_eq!(h.entries[0].date, 59, "mais recente primeiro");
}

#[test]
fn v1_defaults_do_not_disable_the_new_engine() {
    let raw = serde_json::json!({
        "schemaVersion": 1,
        "options": { "target": "xtc", "image": { "cropMargins": false, "ditherStrength": 0.8, "contrast": 15 } }
    });
    let image = serde_json::from_value::<Settings>(migrate_settings(raw))
        .unwrap()
        .options
        .image;
    assert!(image.crop_margins && image.enhance);
    assert_eq!((image.contrast, image.dither_strength), (15, 1.0));

    // Na versão atual, desligar é uma escolha do usuário.
    let raw = serde_json::json!({
        "schemaVersion": 2,
        "options": { "image": { "cropMargins": false } }
    });
    let s: Settings = serde_json::from_value(migrate_settings(raw)).unwrap();
    assert!(!s.options.image.crop_margins);
}

#[test]
fn migrates_v2_text_options() {
    let raw = serde_json::json!({
        "schemaVersion": 2,
        "options": { "text": { "font": "serif", "justify": false, "fontSize": 11.0 } }
    });
    let s: Settings = serde_json::from_value(migrate_settings(raw)).unwrap();
    let text = s.options.text;
    assert_eq!(text.font, ereader_core::options::FontFamily::Serif);
    assert_eq!(text.align, ereader_core::options::TextAlign::Left);
    assert_eq!(text.font_size, 11.0);

    let raw = serde_json::json!({
        "schemaVersion": 2,
        "options": { "text": { "font": "monospace", "justify": true } }
    });
    let s: Settings = serde_json::from_value(migrate_settings(raw)).unwrap();
    assert_eq!(
        s.options.text.font,
        ereader_core::options::FontFamily::Monospace
    );
    assert_eq!(
        s.options.text.align,
        ereader_core::options::TextAlign::Original
    );
    assert_eq!(
        s.options.pdf_layout,
        ereader_core::options::PdfLayout::Reflow
    );
}

#[test]
fn simultaneous_updates_are_all_kept() {
    let (_d, s) = store();
    std::thread::scope(|scope| {
        for i in 0..8 {
            let s = &s;
            scope.spawn(move || {
                s.update(PRESETS_FILE, |f: &mut PresetFile| {
                    f.presets.push(Preset {
                        id: format!("p{i}"),
                        name: "x".into(),
                        profile_id: "x".into(),
                        options: ConvertOptions::default(),
                    });
                })
                .unwrap();
            });
        }
    });
    assert_eq!(s.load::<PresetFile>(PRESETS_FILE).presets.len(), 8);
}

#[test]
fn desktop_settings_are_still_readable() {
    let (_d, s) = store();
    std::fs::write(
        s.dir.join(SETTINGS_FILE),
        r#"{"schemaVersion":2,"theme":"light","outputDir":"C:/saida","conflict":"skip"}"#,
    )
    .unwrap();
    assert_eq!(s.load_settings().theme, Theme::Light);
}
