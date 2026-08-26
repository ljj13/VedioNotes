use std::fs;
use tempfile::tempdir;
use video_distiller_lib::note_styles::{NoteStyleKind, NoteStylePrompt};
use video_distiller_lib::preferences::{AppPreferences, PreferencesStore, PREFERENCES_SCHEMA_VERSION};

#[test]
fn fresh_preferences_contain_all_enabled_builtin_styles() {
    let preferences = AppPreferences::default();
    assert_eq!(preferences.schema_version, PREFERENCES_SCHEMA_VERSION);
    assert_eq!(preferences.note_styles.len(), 9);
    assert!(preferences.note_styles.iter().all(|style| style.enabled));
    assert_eq!(preferences.selected_note_style_id, "concise");
    assert_eq!(preferences.note_styles_revision, 1);
}

#[test]
fn schema_one_is_migrated_without_overwriting_user_fields() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    fs::write(
        &path,
        r#"{
          "schemaVersion": 1,
          "markdownOutputDir": null,
          "localComputeMode": "cpu",
          "appearance": {"theme":"dark","compactDensity":true,"reducedMotion":false}
        }"#,
    )
    .unwrap();

    let preferences = PreferencesStore::new(&path).load().unwrap();

    assert_eq!(preferences.schema_version, 2);
    assert_eq!(preferences.note_styles.len(), 9);
    assert_eq!(preferences.selected_note_style_id, "concise");
    assert!(preferences.appearance.compact_density);
}

#[test]
fn partial_style_configuration_is_completed_without_overwriting_edits() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    let edited = NoteStylePrompt {
        id: "minimal".into(),
        kind: NoteStyleKind::Builtin,
        name: "我的精简".into(),
        description: "保留修改".into(),
        prompt: "这是用户自己修改过的提示词".into(),
        enabled: false,
        order: 10,
        created_at: None,
        updated_at: None,
    };
    fs::write(
        &path,
        serde_json::json!({
            "schemaVersion": 2,
            "markdownOutputDir": null,
            "noteStyles": [edited],
            "selectedNoteStyleId": "minimal",
            "noteStylesRevision": 7
        })
        .to_string(),
    )
    .unwrap();

    let preferences = PreferencesStore::new(&path).load().unwrap();
    let concise = preferences.note_styles.iter().find(|style| style.id == "concise").unwrap();

    assert_eq!(preferences.note_styles.len(), 9);
    assert_eq!(concise.name, "我的精简");
    assert_eq!(concise.prompt, "这是用户自己修改过的提示词");
    assert!(!concise.enabled);
    assert_eq!(preferences.selected_note_style_id, "detailed");
    assert_eq!(preferences.note_styles_revision, 7);
}

#[test]
fn invalid_note_styles_field_recovers_without_losing_other_preferences() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    fs::write(
        &path,
        r#"{
          "schemaVersion": 2,
          "markdownOutputDir": null,
          "localComputeMode": "cpu",
          "noteStyles": "damaged",
          "selectedNoteStyleId": 42
        }"#,
    )
    .unwrap();

    let preferences = PreferencesStore::new(&path).load().unwrap();
    assert_eq!(preferences.note_styles.len(), 9);
    assert_eq!(preferences.local_compute_mode, video_distiller_lib::cuda_runtime::LocalComputeMode::Cpu);
}

#[test]
fn save_creates_backup_and_corrupt_primary_recovers_from_it() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    let store = PreferencesStore::new(&path);
    let mut first = AppPreferences::default();
    first.note_styles[0].name = "备份中的名称".into();
    store.save(&first).unwrap();

    let mut second = first.clone();
    second.note_styles[0].name = "新名称".into();
    store.save(&second).unwrap();
    fs::write(&path, b"{ truncated").unwrap();

    let recovered = store.load().unwrap();
    assert_eq!(recovered.note_styles[0].name, "备份中的名称");
}

#[test]
fn future_schema_is_rejected_without_overwriting_the_file() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    let input = br#"{"schemaVersion":999,"markdownOutputDir":null}"#;
    fs::write(&path, input).unwrap();

    let error = PreferencesStore::new(&path).load().unwrap_err();
    assert_eq!(error.code, "preferences_version_unsupported");
    assert_eq!(fs::read(path).unwrap(), input);
}
