use tempfile::tempdir;
use video_distiller_lib::domain::{InputSource, NoteStyle, TaskOptions};
use video_distiller_lib::note_styles::{builtin_note_style_defaults, task_prompt_snapshot};
use video_distiller_lib::history_store::{HistoryEntryInput, HistoryStore};
use video_distiller_lib::task_store::{TaskRecordInput, TaskState, TaskStore};

#[test]
fn records_failed_tasks_and_returns_only_a_typed_retry_snapshot() {
    let temp = tempdir().unwrap();
    let store = TaskStore::open(temp.path().join("history.sqlite")).unwrap();
    let mut input = TaskRecordInput::running("task-1");
    input.title = "线性代数课程".into();
    input.source = InputSource::BilibiliUrl {
        url: "https://www.bilibili.com/video/BV1safe".into(),
    };
    input.source_label = "Bilibili 公开链接".into();
    input.transcription_profile_id = "local-whisper".into();
    input.transcription_profile_name = "本地 Whisper".into();
    input.transcription_model = "small".into();
    input.summary_profile_id = "deepseek-main".into();
    input.summary_profile_name = "DeepSeek".into();
    input.summary_model = "deepseek-chat".into();
    input.compute = "cuda".into();
    input.options = TaskOptions {
        note_template: "core_distillation".into(),
        include_screenshots: true,
        note_style: NoteStyle::Academic,
        ..TaskOptions::default()
    };

    let id = store.insert_task(&input).unwrap();
    store
        .finish_task(
            id,
            TaskState::Failed,
            Some("local_whisper_output_unreadable"),
            None,
        )
        .unwrap();

    let record = &store.list_tasks("线性代数").unwrap()[0];
    assert_eq!(record.state, TaskState::Failed);
    assert_eq!(record.error_code.as_deref(), Some("local_whisper_output_unreadable"));
    assert!(record.finished_at.is_some());
    assert!(record.duration_ms.is_some());
    assert_eq!(record.diagnostic_log_id.as_deref(), Some("app-diagnostics"));

    let retry = store.retry_request(id).unwrap();
    assert_eq!(retry.source, input.source);
    assert_eq!(retry.options, input.options);
    assert_eq!(retry.transcription_profile_id, "local-whisper");
    assert_eq!(retry.summary_profile_id, "deepseek-main");
}

#[test]
fn task_creation_persists_the_immutable_prompt_audit_snapshot_in_the_same_row() {
    let temp = tempdir().unwrap();
    let database = temp.path().join("history.sqlite");
    let store = TaskStore::open(database.clone()).unwrap();
    let style = builtin_note_style_defaults().remove(0);
    let snapshot = task_prompt_snapshot(&style, "deepseek", "deepseek-chat");
    let mut input = TaskRecordInput::running("task-with-style-snapshot");
    input.options.note_style_id = Some(style.id.clone());
    input.options.prompt_snapshot = Some(snapshot.clone());
    let id = store.insert_task(&input).unwrap();

    let connection = rusqlite::Connection::open(database).unwrap();
    let row = connection.query_row(
        "SELECT note_style_id, note_style_name, note_style_prompt_snapshot,
                note_style_prompt_sha256, system_prompt_version, output_schema_version,
                provider_id, model_id, generation_parameters
         FROM task_records WHERE id = ?1",
        rusqlite::params![id],
        |row| Ok((
            row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?,
            row.get::<_, String>(3)?, row.get::<_, u32>(4)?, row.get::<_, u32>(5)?,
            row.get::<_, String>(6)?, row.get::<_, String>(7)?, row.get::<_, String>(8)?,
        )),
    ).unwrap();
    assert_eq!(row.0, "concise");
    assert_eq!(row.1, style.name);
    assert_eq!(row.2, style.prompt);
    assert_eq!(row.3, snapshot.note_style.prompt_sha256);
    assert_eq!(row.4, snapshot.system_prompt_version);
    assert_eq!(row.5, 1);
    assert_eq!(row.6, "deepseek");
    assert_eq!(row.7, "deepseek-chat");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&row.8).unwrap(), serde_json::json!({}));

    let retry = store.retry_request(id).unwrap();
    assert_eq!(retry.options.prompt_snapshot, Some(snapshot));
}

#[test]
fn task_schema_is_idempotent_and_terminal_state_updates_do_not_store_messages_or_paths() {
    let temp = tempdir().unwrap();
    let database = temp.path().join("history.sqlite");
    let store = TaskStore::open(database.clone()).unwrap();
    let id = store
        .insert_task(&TaskRecordInput::running("task-cancelled"))
        .unwrap();
    store
        .finish_task(id, TaskState::Cancelled, Some("cancelled"), None)
        .unwrap();
    drop(store);

    let reopened = TaskStore::open(database).unwrap();
    let record = reopened.get_task(id).unwrap().unwrap();
    assert_eq!(record.state, TaskState::Cancelled);
    assert_eq!(record.error_code.as_deref(), Some("cancelled"));
    assert!(!record.error_code.as_deref().unwrap().contains('\\'));
    assert!(!record.error_code.as_deref().unwrap().contains('/'));
}

#[test]
fn deleting_a_note_preserves_its_task_history_and_clears_only_the_note_link() {
    let temp = tempdir().unwrap();
    let database = temp.path().join("history.sqlite");
    let markdown = temp.path().join("owned.md");
    let transcript = temp.path().join("owned.txt");
    std::fs::write(&markdown, "# 已完成笔记").unwrap();
    std::fs::write(&transcript, "transcript").unwrap();

    let history = HistoryStore::open(database.clone()).unwrap();
    let note_id = history
        .create(&HistoryEntryInput {
            title: "已完成笔记".into(),
            source: "https://example.com/video".into(),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::Minimal,
            created_at: "2026-08-02T08:00:00Z".into(),
            markdown_path: markdown,
            transcript_path: transcript,
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
        })
        .unwrap();

    let tasks = TaskStore::open(database).unwrap();
    let task_id = tasks
        .insert_task(&TaskRecordInput::running("task-with-deletable-note"))
        .unwrap();
    tasks
        .finish_task(task_id, TaskState::Succeeded, None, Some(note_id))
        .unwrap();

    history.delete(note_id).unwrap();

    assert!(history.library_entry(note_id).unwrap().is_none());
    let retained = tasks.get_task(task_id).unwrap().expect("task history remains");
    assert_eq!(retained.state, TaskState::Succeeded);
    assert_eq!(retained.note_id, None);
}
