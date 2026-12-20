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
    assert!(s.dir().join(PROFILES_FILE).exists());
}

#[test]
fn corrupt_file_is_quarantined() {
    let (_d, s) = store();
    std::fs::write(s.dir().join(SETTINGS_FILE), "{ quebrado").unwrap();
    assert_eq!(s.load_settings(), Settings::default());
    assert_eq!(
        std::fs::read_to_string(s.dir().join("settings.json.broken")).unwrap(),
        "{ quebrado"
    );
    std::fs::write(s.dir().join(SETTINGS_FILE), "42").unwrap();
    s.load_settings();
    assert!(s.dir().join("settings.json.2.broken").exists());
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
    assert!(!s.dir().join("settings.json.tmp").exists());
}

#[test]
fn migrates_v0() {
    let (_d, s) = store();
    std::fs::write(
        s.dir().join(SETTINGS_FILE),
        r#"{"theme":"light","historyMax":500,"outputFolder":"C:/saida"}"#,
    )
    .unwrap();
    let st = s.load_settings();
    assert_eq!(st.schema_version, SCHEMA_VERSION);
    assert_eq!(st.history_limit, 500);
    assert_eq!(st.output_dir, Some(PathBuf::from("C:/saida")));
}

#[test]
fn history_is_capped() {
    let (_d, s) = store();
    for i in 0..60 {
        let e = HistoryEntry {
            id: i.to_string(),
            date: i,
            sources: vec![],
            outputs: vec![],
            target: Format::Xtc,
            profile_id: "x".into(),
            preset: None,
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
    assert_eq!(h.entries[0].id, "59", "mais recente primeiro");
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
