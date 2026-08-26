use std::path::PathBuf;

use serde_json::json;
use video_distiller_lib::domain::{AppError, NoteStyle};
use video_distiller_lib::history_store::{HistoryEntryInput, HistoryStore};
use video_distiller_lib::task_store::{TaskRecordInput, TaskState, TaskStore};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: note_consistency_probe <output-directory>")?;
    std::fs::create_dir_all(&output)?;
    let database = output.join("isolated-history.sqlite");
    if database.exists() {
        std::fs::remove_file(&database)?;
    }
    for suffix in ["-shm", "-wal"] {
        let sidecar = PathBuf::from(format!("{}{}", database.display(), suffix));
        if sidecar.exists() {
            std::fs::remove_file(sidecar)?;
        }
    }

    let source_assets = output.join("source-assets");
    std::fs::create_dir_all(&source_assets)?;
    let history = app(HistoryStore::open(database.clone()))?;
    let mut ids = Vec::new();
    for index in 0..3 {
        let markdown = source_assets.join(format!("note-{index}.md"));
        let transcript = source_assets.join(format!("note-{index}.txt"));
        std::fs::write(&markdown, format!("# 原始标题 {index}\n\n正文 {index}"))?;
        std::fs::write(&transcript, format!("transcript {index}"))?;
        ids.push(app(history.create(&HistoryEntryInput {
            title: format!("验收笔记 {index}"),
            source: format!("https://example.invalid/video/{index}"),
            note_template: "core_distillation".into(),
            note_style: NoteStyle::Minimal,
            created_at: format!("2026-08-0{}T08:00:00Z", index + 1),
            markdown_path: markdown,
            transcript_path: transcript,
            thumbnail_path: None,
            screenshot_paths: Vec::new(),
        }))?);
    }

    let tasks = app(TaskStore::open(database.clone()))?;
    let task_id = app(tasks.insert_task(&TaskRecordInput::running("acceptance-task")))?;
    app(tasks.finish_task(task_id, TaskState::Succeeded, None, Some(ids[0])))?;

    let before = app(history.recent(10))?;
    let markdown_before = app(history.read_markdown(ids[1]))?;
    let renamed = app(history.rename(ids[1], "  # 隔离验收：重命名后的标题\n ", 0))?;
    let markdown_unchanged = app(history.read_markdown(ids[1]))? == markdown_before;
    let searchable_by_new_title = app(history.search("重命名后的标题"))?.iter().any(|item| item.id == ids[1]);

    for id in &ids {
        app(history.delete(*id))?;
    }
    let empty_before_restart = app(history.recent(10))?.is_empty();
    drop(history);

    let reopened = app(HistoryStore::open(database.clone()))?;
    let empty_after_restart = app(reopened.recent(10))?.is_empty();
    let task_after_delete = app(tasks.get_task(task_id))?.ok_or("task record missing")?;
    let connection = rusqlite::Connection::open(&database)?;
    let note_count: i64 = connection.query_row("SELECT COUNT(*) FROM history_entries", [], |row| row.get(0))?;
    let task_count: i64 = connection.query_row("SELECT COUNT(*) FROM task_records", [], |row| row.get(0))?;

    let report = json!({
        "database": database,
        "initialNoteCount": before.len(),
        "initialRecentTitles": before.iter().map(|item| item.title.as_str()).collect::<Vec<_>>(),
        "renamed": {
            "id": renamed.id,
            "title": renamed.title,
            "revision": renamed.revision,
            "markdownUnchanged": markdown_unchanged,
            "searchableByNewTitle": searchable_by_new_title
        },
        "afterDeleteAll": {
            "noteCount": note_count,
            "recentEmptyBeforeRestart": empty_before_restart,
            "recentEmptyAfterRestart": empty_after_restart,
            "taskHistoryCount": task_count,
            "retainedTaskId": task_after_delete.id,
            "retainedTaskState": task_after_delete.state,
            "retainedTaskNoteId": task_after_delete.note_id
        }
    });
    std::fs::write(output.join("database-evidence.json"), serde_json::to_vec_pretty(&report)?)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn app<T>(result: Result<T, AppError>) -> std::io::Result<T> {
    result.map_err(|error| std::io::Error::other(format!("{}: {}", error.code, error.message)))
}
