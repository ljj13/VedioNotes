use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use video_distiller_lib::storage_layout::{
    StorageLayout, StorageLayoutStore, StoragePaths, STORAGE_LAYOUT_SCHEMA_VERSION,
};
use video_distiller_lib::storage_migration::{
    AvailableSpaceProbe, RestartValidationOutcome, StorageCategory, StorageMigrationRequest,
    StorageMigrationService,
};
use video_distiller_lib::commands::{
    initialize_storage_layout_for_runtime, storage_activity_snapshot, AppState, ManagedServices,
    StorageRuntime,
};
use video_distiller_lib::storage_layout::{StorageBootstrapState, StorageBootstrapStatus};
use std::sync::atomic::AtomicBool;

#[derive(Debug)]
struct FixedSpace(u64);

impl AvailableSpaceProbe for FixedSpace {
    fn available_bytes(&self, _path: &Path) -> Result<u64, video_distiller_lib::domain::AppError> {
        Ok(self.0)
    }
}

struct MigrationFixture {
    root: TempDir,
    store: StorageLayoutStore,
    service: StorageMigrationService,
    source: PathBuf,
    target: PathBuf,
}

impl MigrationFixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source-app-data");
        let markdown = root.path().join("source-markdown");
        let logs = root.path().join("source-logs");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&markdown).unwrap();
        fs::create_dir_all(&logs).unwrap();
        fs::write(source.join("preferences.json"), b"{}").unwrap();
        fs::write(markdown.join("note.md"), b"# note").unwrap();
        fs::write(logs.join("video-distiller.log"), b"safe log").unwrap();
        let store = StorageLayoutStore::from_manifest_path(root.path().join("VedioNotes.paths.json"))
            .with_manifest_writable_override(true);
        store
            .save_atomic(&StorageLayout {
                schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
                revision: 1,
                paths: StoragePaths {
                    app_data_dir: source.clone(),
                    markdown_dir: markdown,
                    log_dir: logs,
                },
                pending_migration: None,
            })
            .unwrap();
        let service = StorageMigrationService::new(store.clone(), Arc::new(FixedSpace(u64::MAX)));
        let target = root.path().join("target-app-data");
        Self {
            root,
            store,
            service,
            source,
            target,
        }
    }

    fn plan(&self, category: StorageCategory, target_dir: PathBuf) -> Result<video_distiller_lib::storage_migration::StorageMigrationPlan, video_distiller_lib::domain::AppError> {
        self.service.plan(StorageMigrationRequest { category, target_dir })
    }

    fn valid_plan(&self) -> video_distiller_lib::storage_migration::StorageMigrationPlan {
        self.plan(StorageCategory::AppData, self.target.clone()).unwrap()
    }
}

fn assert_code<T: std::fmt::Debug>(
    result: Result<T, video_distiller_lib::domain::AppError>,
    code: &str,
) {
    assert_eq!(result.unwrap_err().code, code);
}

#[test]
fn plan_rejects_nested_and_non_empty_targets() {
    let fixture = MigrationFixture::new();
    assert_code(
        fixture.plan(StorageCategory::AppData, fixture.source.join("child")),
        "STORAGE_PATH_OVERLAP",
    );
    let occupied = fixture.root.path().join("occupied");
    fs::create_dir_all(&occupied).unwrap();
    fs::write(occupied.join("existing.txt"), b"x").unwrap();
    assert_code(
        fixture.plan(StorageCategory::AppData, occupied),
        "STORAGE_TARGET_NOT_EMPTY",
    );
}

#[test]
fn migration_id_is_single_use_and_revision_bound() {
    let fixture = MigrationFixture::new();
    let plan = fixture.valid_plan();
    fixture
        .service
        .consume_plan(&plan.migration_id, plan.layout_revision)
        .unwrap();
    assert_code(
        fixture
            .service
            .consume_plan(&plan.migration_id, plan.layout_revision),
        "STORAGE_PLAN_EXPIRED",
    );
}

#[test]
fn execute_switches_only_after_copy_and_restart_finalization_deletes_source() {
    let fixture = MigrationFixture::new();
    let plan = fixture.valid_plan();
    fixture
        .service
        .execute(&plan.migration_id, |_| {})
        .unwrap();
    let pending = fixture.store.load().unwrap().unwrap();
    assert_eq!(pending.paths.app_data_dir, fixture.target);
    assert!(pending.pending_migration.is_some());
    assert!(fixture.source.exists());
    assert_eq!(
        fixture.service.finalize_pending_migration().unwrap(),
        RestartValidationOutcome::Completed
    );
    assert!(!fixture.source.exists());
    assert!(fixture.target.join("preferences.json").exists());
    assert!(fixture
        .store
        .load()
        .unwrap()
        .unwrap()
        .pending_migration
        .is_none());
}

#[test]
fn cancelling_copy_preserves_source_and_layout() {
    let fixture = MigrationFixture::new();
    for index in 0..8 {
        fs::write(
            fixture.source.join(format!("file-{index}.bin")),
            vec![index as u8; 256 * 1024],
        )
        .unwrap();
    }
    let original = fixture.store.load().unwrap().unwrap();
    let plan = fixture.valid_plan();
    let mut requested = false;
    let result = fixture.service.execute(&plan.migration_id, |progress| {
        if !requested && progress.processed_files >= 2 {
            requested = true;
            fixture.service.cancel().unwrap();
        }
    });
    assert_code(result, "STORAGE_MIGRATION_CANCELLED");
    assert_eq!(fixture.store.load().unwrap().unwrap(), original);
    assert!(fixture.source.join("file-0.bin").exists());
    assert!(!fixture.target.exists());
}

#[test]
fn failed_restart_validation_restores_old_layout_and_keeps_source() {
    let fixture = MigrationFixture::new();
    let plan = fixture.valid_plan();
    fixture.service.execute(&plan.migration_id, |_| {}).unwrap();
    fs::write(fixture.target.join("preferences.json"), b"{broken").unwrap();
    assert_eq!(
        fixture.service.finalize_pending_migration().unwrap(),
        RestartValidationOutcome::RolledBack
    );
    assert!(fixture.source.exists());
    assert_eq!(
        fixture.store.load().unwrap().unwrap().paths.app_data_dir,
        fixture.source
    );
}

#[test]
fn insufficient_space_is_rejected_before_confirmation() {
    let fixture = MigrationFixture::new();
    let service = StorageMigrationService::new(fixture.store.clone(), Arc::new(FixedSpace(1)));
    assert_code(
        service.plan(StorageMigrationRequest {
            category: StorageCategory::AppData,
            target_dir: fixture.target,
        }),
        "STORAGE_INSUFFICIENT_SPACE",
    );
}

#[test]
fn invalid_configuration_json_fails_before_layout_switch() {
    let fixture = MigrationFixture::new();
    fs::write(fixture.source.join("preferences.json"), b"{broken").unwrap();
    let plan = fixture.valid_plan();
    assert_code(
        fixture.service.execute(&plan.migration_id, |_| {}),
        "STORAGE_VERIFY_FAILED",
    );
    assert_eq!(
        fixture.store.load().unwrap().unwrap().paths.app_data_dir,
        fixture.source
    );
    assert!(!fixture.target.exists());
}

#[test]
fn verification_stage_rejects_cancellation_without_aborting_switch() {
    let fixture = MigrationFixture::new();
    let plan = fixture.valid_plan();
    let mut cancel_code = None;
    fixture
        .service
        .execute(&plan.migration_id, |progress| {
            if progress.stage == video_distiller_lib::storage_migration::MigrationStage::Verifying {
                cancel_code = fixture.service.cancel().err().map(|error| error.code);
            }
        })
        .unwrap();
    assert_eq!(
        cancel_code.as_deref(),
        Some("STORAGE_MIGRATION_NOT_CANCELLABLE")
    );
    assert_eq!(
        fixture.store.load().unwrap().unwrap().paths.app_data_dir,
        fixture.target
    );
}

#[test]
fn all_legacy_moves_nested_logs_once_into_independent_roots() {
    let root = tempfile::tempdir().unwrap();
    let app_data = root.path().join("legacy/AppData");
    let markdown = root.path().join("legacy/Markdown");
    let logs = app_data.join("logs");
    fs::create_dir_all(&logs).unwrap();
    fs::create_dir_all(&markdown).unwrap();
    fs::write(app_data.join("preferences.json"), b"{}").unwrap();
    fs::write(logs.join("video-distiller.log"), b"log").unwrap();
    fs::write(markdown.join("note.md"), b"# note").unwrap();
    let store = StorageLayoutStore::from_manifest_path(root.path().join("VedioNotes.paths.json"))
        .with_manifest_writable_override(true);
    store
        .save_atomic(&StorageLayout {
            schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
            revision: 0,
            paths: StoragePaths {
                app_data_dir: app_data.clone(),
                markdown_dir: markdown,
                log_dir: logs,
            },
            pending_migration: None,
        })
        .unwrap();
    let service = StorageMigrationService::new(store.clone(), Arc::new(FixedSpace(u64::MAX)));
    let target_root = root.path().join("portable/VedioNotesData");
    let plan = service
        .plan(StorageMigrationRequest {
            category: StorageCategory::AllLegacy,
            target_dir: target_root.clone(),
        })
        .unwrap();
    assert_eq!(plan.file_count, 3);
    service.execute(&plan.migration_id, |_| {}).unwrap();
    service.finalize_pending_migration().unwrap();
    assert!(target_root.join("AppData/preferences.json").exists());
    assert!(target_root.join("Logs/video-distiller.log").exists());
    assert!(!target_root.join("AppData/logs").exists());
    assert!(!app_data.exists());
}

#[test]
fn active_task_or_download_blocks_migration() {
    let state = AppState::new();
    state
        .cancellation_tokens
        .lock()
        .unwrap()
        .insert("task-1".into(), Arc::new(AtomicBool::new(false)));
    assert_code(storage_activity_snapshot(&state).ensure_idle(), "STORAGE_BUSY");
}

#[test]
fn unconfigured_services_do_not_create_storage_directories() {
    let root = tempfile::tempdir().unwrap();
    let paths = StoragePaths {
        app_data_dir: root.path().join("AppData"),
        markdown_dir: root.path().join("Markdown"),
        log_dir: root.path().join("Logs"),
    };
    let services = ManagedServices::unconfigured(paths.clone());
    assert!(!services.storage_ready());
    assert!(!paths.app_data_dir.exists());
    assert!(!paths.markdown_dir.exists());
    assert!(!paths.log_dir.exists());
}

#[test]
fn initialize_rejects_when_legacy_data_exists() {
    let fixture = MigrationFixture::new();
    let layout = fixture.store.load().unwrap().unwrap();
    let runtime = StorageRuntime::new(
        StorageBootstrapState {
            status: StorageBootstrapStatus::LegacyMigrationAvailable,
            layout: Some(layout.clone()),
            defaults: layout.paths,
            legacy_migration_available: true,
        },
        fixture.store.clone(),
        Arc::new(StorageMigrationService::new(
            fixture.store.clone(),
            Arc::new(FixedSpace(u64::MAX)),
        )),
    );
    assert_code(
        initialize_storage_layout_for_runtime(
            &runtime,
            fixture.root.path().join("new-layout"),
        ),
        "STORAGE_LEGACY_MIGRATION_REQUIRED",
    );
}

#[test]
fn initialize_setup_creates_only_the_confirmed_three_roots() {
    let fixture = MigrationFixture::new();
    let setup_store = StorageLayoutStore::from_manifest_path(
        fixture.root.path().join("setup/VedioNotes.paths.json"),
    )
    .with_manifest_writable_override(true);
    let defaults = StoragePaths {
        app_data_dir: fixture.root.path().join("default/AppData"),
        markdown_dir: fixture.root.path().join("default/Markdown"),
        log_dir: fixture.root.path().join("default/Logs"),
    };
    let runtime = StorageRuntime::new(
        StorageBootstrapState {
            status: StorageBootstrapStatus::StorageSetupRequired,
            layout: None,
            defaults,
            legacy_migration_available: false,
        },
        setup_store.clone(),
        Arc::new(StorageMigrationService::new(
            setup_store,
            Arc::new(FixedSpace(u64::MAX)),
        )),
    );
    let root = fixture.root.path().join("chosen/VedioNotesData");
    let state = initialize_storage_layout_for_runtime(&runtime, root.clone()).unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::Ready);
    assert!(root.join("AppData").is_dir());
    assert!(root.join("Markdown").is_dir());
    assert!(root.join("Logs").is_dir());
    assert!(!fixture.root.path().join("default/AppData").exists());
}
