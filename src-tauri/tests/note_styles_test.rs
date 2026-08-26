use video_distiller_lib::note_styles::{
    builtin_note_style_defaults, normalize_builtin_id, prompt_sha256, validate_note_style_prompt,
    BUILTIN_NOTE_STYLE_VERSION, PUBLIC_FACT_CONSTRAINTS_VERSION,
};

#[test]
fn builtin_registry_has_nine_stable_ordered_enabled_styles() {
    let styles = builtin_note_style_defaults();
    let ids = styles.iter().map(|style| style.id.as_str()).collect::<Vec<_>>();
    let orders = styles.iter().map(|style| style.order).collect::<Vec<_>>();

    assert_eq!(BUILTIN_NOTE_STYLE_VERSION, 1);
    assert_eq!(PUBLIC_FACT_CONSTRAINTS_VERSION, 1);
    assert_eq!(
        ids,
        [
            "concise",
            "detailed",
            "tutorial",
            "academic",
            "xiaohongshu",
            "lifestyle",
            "task-oriented",
            "business",
            "meeting-minutes",
        ]
    );
    assert_eq!(orders, [10, 20, 30, 40, 50, 60, 70, 80, 90]);
    assert!(styles.iter().all(|style| style.enabled));
    assert!(styles.iter().all(|style| style.kind.as_str() == "builtin"));
    assert!(styles.iter().all(|style| !style.prompt.trim().is_empty()));
}

#[test]
fn legacy_ids_map_to_canonical_ids() {
    assert_eq!(normalize_builtin_id("minimal"), Some("concise"));
    assert_eq!(normalize_builtin_id("life_journal"), Some("lifestyle"));
    assert_eq!(normalize_builtin_id("task_oriented"), Some("task-oriented"));
    assert_eq!(normalize_builtin_id("meeting_minutes"), Some("meeting-minutes"));
    assert_eq!(normalize_builtin_id("detailed"), Some("detailed"));
    assert_eq!(normalize_builtin_id("custom-anything"), None);
}

#[test]
fn validation_counts_unicode_characters_not_utf8_bytes() {
    let mut style = builtin_note_style_defaults().remove(0);
    style.name = "中".repeat(40);
    style.description = "文".repeat(120);
    style.prompt = "字".repeat(12_000);
    assert!(validate_note_style_prompt(&style).is_ok());

    style.name.push('超');
    let error = validate_note_style_prompt(&style).expect_err("41 characters must fail");
    assert_eq!(error.code, "NOTE_STYLE_INVALID_INPUT");
    assert_eq!(error.field_errors.unwrap()["name"], "名称最多 40 个字符");
}

#[test]
fn builtin_prompts_match_the_versioned_sha256_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/note-style-prompts-v1.json"
    ))
    .unwrap();
    assert_eq!(fixture["builtinPromptVersion"], BUILTIN_NOTE_STYLE_VERSION);
    assert_eq!(fixture["publicFactConstraintsVersion"], PUBLIC_FACT_CONSTRAINTS_VERSION);

    let expected = fixture["styles"].as_array().unwrap();
    let actual = builtin_note_style_defaults();
    assert_eq!(expected.len(), actual.len());
    for (expected, actual) in expected.iter().zip(actual.iter()) {
        assert_eq!(expected["id"], actual.id);
        assert_eq!(expected["order"], actual.order);
        assert_eq!(expected["name"], actual.name);
        assert_eq!(expected["description"], actual.description);
        assert_eq!(expected["promptSha256"], prompt_sha256(&actual.prompt));
    }
}
