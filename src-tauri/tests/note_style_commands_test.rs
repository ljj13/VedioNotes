use tempfile::tempdir;
use video_distiller_lib::commands::{
    create_note_style_for_services, delete_custom_note_style_for_services,
    list_note_styles_for_services, restore_builtin_note_style_for_services,
    select_note_style_for_services, set_note_style_enabled_for_services,
    update_note_style_for_services, ManagedServices,
};
use video_distiller_lib::note_styles::{CreateNoteStyleInput, UpdateNoteStylePatch};

fn services() -> (tempfile::TempDir, ManagedServices) {
    let temp = tempdir().unwrap();
    let services = ManagedServices::new(temp.path().join("profiles.json"));
    (temp, services)
}

#[test]
fn commands_return_normalized_state_and_increment_revision() {
    let (_temp, services) = services();
    let initial = list_note_styles_for_services(&services).unwrap();
    let created = create_note_style_for_services(
        &services,
        CreateNoteStyleInput {
            name: "自定义结构".into(),
            description: "我的结构".into(),
            prompt: "请按我的结构整理。".into(),
            enabled: true,
        },
        initial.revision,
    )
    .unwrap();

    assert_eq!(created.revision, initial.revision + 1);
    let custom = created.styles.last().unwrap();
    assert!(custom.id.starts_with("custom-"));
    assert_eq!(custom.name, "自定义结构");
}

#[test]
fn stale_revision_is_rejected_without_overwriting_newer_data() {
    let (_temp, services) = services();
    let initial = list_note_styles_for_services(&services).unwrap();
    let updated = update_note_style_for_services(
        &services,
        "concise",
        UpdateNoteStylePatch {
            name: Some("第一次修改".into()),
            description: None,
            prompt: None,
        },
        initial.revision,
    )
    .unwrap();

    let error = update_note_style_for_services(
        &services,
        "concise",
        UpdateNoteStylePatch {
            name: Some("旧窗口覆盖".into()),
            description: None,
            prompt: None,
        },
        initial.revision,
    )
    .unwrap_err();

    assert_eq!(error.code, "NOTE_STYLE_REVISION_CONFLICT");
    assert_eq!(error.current_revision, Some(updated.revision));
    assert!(error.retryable);
    let current = list_note_styles_for_services(&services).unwrap();
    assert_eq!(current.styles[0].name, "第一次修改");
}

#[test]
fn last_enabled_style_cannot_be_disabled() {
    let (_temp, services) = services();
    let mut state = list_note_styles_for_services(&services).unwrap();
    for id in [
        "detailed",
        "tutorial",
        "academic",
        "xiaohongshu",
        "lifestyle",
        "task-oriented",
        "business",
        "meeting-minutes",
    ] {
        state = set_note_style_enabled_for_services(&services, id, false, state.revision).unwrap();
    }
    let error = set_note_style_enabled_for_services(
        &services,
        "concise",
        false,
        state.revision,
    )
    .unwrap_err();
    assert_eq!(error.code, "NOTE_STYLE_LAST_ENABLED");
}

#[test]
fn disabling_selected_style_falls_back_but_editor_item_remains_available() {
    let (_temp, services) = services();
    let initial = list_note_styles_for_services(&services).unwrap();
    let selected = select_note_style_for_services(&services, "academic", initial.revision).unwrap();
    let disabled = set_note_style_enabled_for_services(
        &services,
        "academic",
        false,
        selected.revision,
    )
    .unwrap();
    assert_ne!(disabled.selected_note_style_id, "academic");
    assert!(disabled.styles.iter().any(|style| style.id == "academic" && !style.enabled));
}

#[test]
fn restore_builtin_preserves_enabled_and_order_while_delete_rejects_builtin() {
    let (_temp, services) = services();
    let initial = list_note_styles_for_services(&services).unwrap();
    let changed = update_note_style_for_services(
        &services,
        "academic",
        UpdateNoteStylePatch {
            name: Some("改名".into()),
            description: Some("改说明".into()),
            prompt: Some("改提示词".into()),
        },
        initial.revision,
    )
    .unwrap();
    let disabled = set_note_style_enabled_for_services(
        &services,
        "academic",
        false,
        changed.revision,
    )
    .unwrap();
    let restored = restore_builtin_note_style_for_services(
        &services,
        "academic",
        disabled.revision,
    )
    .unwrap();
    let academic = restored.styles.iter().find(|style| style.id == "academic").unwrap();
    assert_eq!(academic.name, "学术");
    assert!(!academic.enabled);
    assert_eq!(academic.order, 40);

    let error = delete_custom_note_style_for_services(
        &services,
        "academic",
        restored.revision,
    )
    .unwrap_err();
    assert_eq!(error.code, "NOTE_STYLE_BUILTIN_DELETE_FORBIDDEN");
}
