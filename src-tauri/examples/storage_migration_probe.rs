use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest, Sha256};
use video_distiller_lib::domain::AppError;
use video_distiller_lib::storage_layout::{
    StorageLayout, StorageLayoutStore, StoragePaths, STORAGE_LAYOUT_SCHEMA_VERSION,
};
use video_distiller_lib::storage_migration::{
    AvailableSpaceProbe, StorageCategory, StorageMigrationRequest, StorageMigrationService,
};

#[derive(Debug)]
struct UnlimitedSpace;

impl AvailableSpaceProbe for UnlimitedSpace {
    fn available_bytes(&self, _path: &Path) -> Result<u64, AppError> {
        Ok(u64::MAX)
    }
}

fn write_json(path: &Path, value: &impl serde::Serialize) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn sha256(path: &Path) -> String {
    let mut digest = Sha256::new();
    digest.update(fs::read(path).unwrap());
    format!("{:x}", digest.finalize())
}

fn seed_layout(root: &Path, revision: u64, nested_legacy_logs: bool) -> (StorageLayoutStore, StoragePaths) {
    let paths = StoragePaths {
        app_data_dir: root.join("legacy/AppData"),
        markdown_dir: root.join("legacy/Markdown"),
        log_dir: if nested_legacy_logs {
            root.join("legacy/AppData/logs")
        } else {
            root.join("legacy/Logs")
        },
    };
    fs::create_dir_all(paths.app_data_dir.join("models")).unwrap();
    fs::create_dir_all(&paths.markdown_dir).unwrap();
    fs::create_dir_all(&paths.log_dir).unwrap();
    fs::write(paths.app_data_dir.join("preferences.json"), b"{\"schemaVersion\":2}").unwrap();
    fs::write(paths.app_data_dir.join("models/model.bin"), b"verified-model-fixture").unwrap();
    fs::write(paths.markdown_dir.join("note.md"), b"# Isolated migration probe\n").unwrap();
    fs::write(paths.log_dir.join("video-distiller.log"), b"safe structured log\n").unwrap();
    let database = Connection::open(paths.app_data_dir.join("history.sqlite")).unwrap();
    database.execute("CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL)", []).unwrap();
    database.execute("INSERT INTO notes (title) VALUES ('fixture')", []).unwrap();
    drop(database);

    let store = StorageLayoutStore::from_manifest_path(root.join("VedioNotes.paths.json"))
        .with_manifest_writable_override(true);
    store.save_atomic(&StorageLayout {
        schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
        revision,
        paths: paths.clone(),
        pending_migration: None,
    }).unwrap();
    (store, paths)
}

fn execute_and_finalize(
    service: &StorageMigrationService,
    category: StorageCategory,
    target: PathBuf,
    events: &mut Vec<serde_json::Value>,
) -> String {
    let plan = service.plan(StorageMigrationRequest { category, target_dir: target }).unwrap();
    let id = plan.migration_id.clone();
    service.execute(&id, |progress| events.push(serde_json::to_value(progress).unwrap())).unwrap();
    service.finalize_pending_migration().unwrap();
    id
}

fn main() {
    let requested_root = std::env::args_os().nth(1).map(PathBuf::from)
        .expect("usage: storage_migration_probe <isolated-output-root>");
    if requested_root.exists() {
        fs::remove_dir_all(&requested_root).unwrap();
    }
    fs::create_dir_all(&requested_root).unwrap();
    let root = fs::canonicalize(requested_root).unwrap();

    let independent = root.join("independent-profile");
    let (store, original) = seed_layout(&independent, 1, false);
    let service = StorageMigrationService::new(store.clone(), Arc::new(UnlimitedSpace));
    let before = store.load().unwrap().unwrap();
    write_json(&root.join("layout-before.json"), &before);
    let model_hash_before = sha256(&original.app_data_dir.join("models/model.bin"));
    let mut events = Vec::new();
    let mut ids = Vec::new();
    ids.push(execute_and_finalize(&service, StorageCategory::AppData, independent.join("portable/VedioNotesData/AppData"), &mut events));
    ids.push(execute_and_finalize(&service, StorageCategory::Markdown, independent.join("portable/VedioNotesData/Markdown"), &mut events));
    ids.push(execute_and_finalize(&service, StorageCategory::Logs, independent.join("portable/VedioNotesData/Logs"), &mut events));
    let after = store.load().unwrap().unwrap();
    write_json(&root.join("layout-after.json"), &after);
    write_json(&root.join("migration-events.json"), &events);

    let database = Connection::open(after.paths.app_data_dir.join("history.sqlite")).unwrap();
    let integrity: String = database.query_row("PRAGMA integrity_check", [], |row| row.get(0)).unwrap();
    let model_hash_after = sha256(&after.paths.app_data_dir.join("models/model.bin"));
    write_json(&root.join("database-integrity.json"), &json!({
        "integrity": integrity,
        "modelHashMatches": model_hash_before == model_hash_after,
        "sourcesDeleted": !original.app_data_dir.exists() && !original.markdown_dir.exists() && !original.log_dir.exists(),
        "migrationIdPrefixes": ids.iter().map(|id| id.chars().take(8).collect::<String>()).collect::<Vec<_>>(),
    }));

    let legacy = root.join("legacy-combined-profile");
    let (legacy_store, legacy_paths) = seed_layout(&legacy, 0, true);
    let legacy_service = StorageMigrationService::new(legacy_store.clone(), Arc::new(UnlimitedSpace));
    let legacy_target = legacy.join("portable/VedioNotesData");
    let mut legacy_events = Vec::new();
    let legacy_id = execute_and_finalize(&legacy_service, StorageCategory::AllLegacy, legacy_target.clone(), &mut legacy_events);
    write_json(&root.join("legacy-result.json"), &json!({
        "migrationIdPrefix": legacy_id.chars().take(8).collect::<String>(),
        "appDataMoved": legacy_target.join("AppData/preferences.json").exists(),
        "markdownMoved": legacy_target.join("Markdown/note.md").exists(),
        "logsMoved": legacy_target.join("Logs/video-distiller.log").exists(),
        "nestedLogsExcluded": !legacy_target.join("AppData/logs").exists(),
        "oldAppDataDeleted": !legacy_paths.app_data_dir.exists(),
    }));

    let rollback = root.join("rollback-profile");
    let (rollback_store, rollback_paths) = seed_layout(&rollback, 1, false);
    let rollback_service = StorageMigrationService::new(rollback_store.clone(), Arc::new(UnlimitedSpace));
    let rollback_target = rollback.join("portable/VedioNotesData/AppData");
    let plan = rollback_service.plan(StorageMigrationRequest {
        category: StorageCategory::AppData,
        target_dir: rollback_target.clone(),
    }).unwrap();
    rollback_service.execute(&plan.migration_id, |_| {}).unwrap();
    fs::write(rollback_target.join("preferences.json"), b"{broken").unwrap();
    let outcome = rollback_service.finalize_pending_migration().unwrap();
    let restored = rollback_store.load().unwrap().unwrap();
    write_json(&root.join("rollback-result.json"), &json!({
        "outcome": format!("{outcome:?}"),
        "layoutRestored": restored.paths.app_data_dir == rollback_paths.app_data_dir,
        "sourceKept": rollback_paths.app_data_dir.exists(),
    }));

    println!("storage migration probe completed: {}", root.display());
}
