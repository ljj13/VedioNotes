use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use video_distiller_lib::storage_layout::{
    default_storage_paths, paths_are_distinct_and_non_nested, JournalStage,
    LayoutFallbackBackend, LegacyStorageProbe, MigrationJournal, StorageBootstrapStatus, StorageLayout,
    StorageLayoutStore, StoragePaths, STORAGE_LAYOUT_SCHEMA_VERSION,
};
use video_distiller_lib::commands::ManagedServices;
use std::sync::{Arc, Mutex};

struct LayoutFixture {
    root: TempDir,
    store: StorageLayoutStore,
}

impl LayoutFixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let store = StorageLayoutStore::from_manifest_path(root.path().join("VedioNotes.paths.json"));
        Self { root, store }
    }

    fn primary(&self) -> PathBuf {
        self.root.path().join("VedioNotes.paths.json")
    }

    fn layout(&self, revision: u64) -> StorageLayout {
        StorageLayout {
            schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
            revision,
            paths: StoragePaths {
                app_data_dir: self.root.path().join("data/AppData"),
                markdown_dir: self.root.path().join("data/Markdown"),
                log_dir: self.root.path().join("data/Logs"),
            },
            pending_migration: None,
        }
    }
}

#[test]
fn default_layout_is_beside_the_executable() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("VedioNotes.exe");
    let paths = default_storage_paths(&executable).unwrap();
    assert_eq!(
        paths.app_data_dir,
        root.path().join("VedioNotesData/AppData")
    );
    assert_eq!(
        paths.markdown_dir,
        root.path().join("VedioNotesData/Markdown")
    );
    assert_eq!(paths.log_dir, root.path().join("VedioNotesData/Logs"));
}

#[test]
fn corrupt_primary_recovers_the_last_valid_backup() {
    let fixture = LayoutFixture::new();
    let first = fixture.layout(6);
    let saved = fixture.layout(7);
    fixture.store.save_atomic(&first).unwrap();
    fixture.store.save_atomic(&saved).unwrap();
    fs::write(fixture.primary(), b"{broken").unwrap();
    assert_eq!(fixture.store.load().unwrap().unwrap().revision, 6);
}

#[test]
fn bootstrap_marks_backup_recovery_explicitly() {
    let fixture = LayoutFixture::new();
    fixture.store.save_atomic(&fixture.layout(6)).unwrap();
    fixture.store.save_atomic(&fixture.layout(7)).unwrap();
    fs::write(fixture.primary(), b"{broken").unwrap();
    let state = fixture
        .store
        .resolve_bootstrap(&LegacyStorageProbe {
            app_data_dir: fixture.root.path().join("missing-legacy"),
            old_default_markdown_dir: fixture.root.path().join("missing-markdown"),
        })
        .unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::Recovered);
    assert_eq!(state.layout.unwrap().revision, 6);
}

#[test]
fn save_does_not_create_user_content_directories() {
    let fixture = LayoutFixture::new();
    let layout = fixture.layout(1);
    fixture.store.save_atomic(&layout).unwrap();
    assert!(!layout.paths.app_data_dir.exists());
    assert!(!layout.paths.markdown_dir.exists());
    assert!(!layout.paths.log_dir.exists());
}

#[test]
fn nested_or_duplicate_roots_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let app_data = root.path().join("AppData");
    let duplicate = StoragePaths {
        app_data_dir: app_data.clone(),
        markdown_dir: app_data.clone(),
        log_dir: root.path().join("Logs"),
    };
    assert!(!paths_are_distinct_and_non_nested(&duplicate));

    let nested = StoragePaths {
        app_data_dir: app_data.clone(),
        markdown_dir: app_data.join("Markdown"),
        log_dir: root.path().join("Logs"),
    };
    assert!(!paths_are_distinct_and_non_nested(&nested));
}

#[test]
fn unsupported_schema_is_rejected_without_overwriting_the_manifest() {
    let fixture = LayoutFixture::new();
    let mut layout = fixture.layout(1);
    layout.schema_version = STORAGE_LAYOUT_SCHEMA_VERSION + 1;
    let bytes = serde_json::to_vec_pretty(&layout).unwrap();
    fs::write(fixture.primary(), &bytes).unwrap();
    let error = fixture.store.load().unwrap_err();
    assert_eq!(error.code, "STORAGE_LAYOUT_UNSUPPORTED_SCHEMA");
    assert_eq!(fs::read(fixture.primary()).unwrap(), bytes);
}

#[test]
fn migration_journal_round_trips_without_flattening_paths() {
    let fixture = LayoutFixture::new();
    let mut layout = fixture.layout(3);
    layout.pending_migration = Some(MigrationJournal {
        migration_id: "migration-test".into(),
        category: video_distiller_lib::storage_migration::StorageCategory::AppData,
        previous_paths: layout.paths.clone(),
        next_paths: layout.paths.clone(),
        sources_to_delete: vec![layout.paths.app_data_dir.clone()],
        stage: JournalStage::PendingRestart,
        created_at: "2026-08-25T00:00:00Z".into(),
    });
    fixture.store.save_atomic(&layout).unwrap();
    assert_eq!(fixture.store.load().unwrap(), Some(layout));
}

#[derive(Default)]
struct MemoryFallback {
    bytes: Mutex<Option<Vec<u8>>>,
}

impl LayoutFallbackBackend for MemoryFallback {
    fn load(&self) -> Result<Option<Vec<u8>>, video_distiller_lib::domain::AppError> {
        Ok(self.bytes.lock().unwrap().clone())
    }

    fn save(&self, bytes: &[u8]) -> Result<(), video_distiller_lib::domain::AppError> {
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
}

#[test]
fn legacy_data_is_discovered_before_empty_portable_defaults() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("portable/VedioNotes.exe");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    let legacy_app_data = root.path().join("legacy/AppData");
    let legacy_markdown = root.path().join("legacy/Markdown");
    fs::create_dir_all(&legacy_app_data).unwrap();
    fs::create_dir_all(&legacy_markdown).unwrap();
    fs::write(legacy_app_data.join("history.sqlite"), b"legacy").unwrap();
    fs::write(legacy_markdown.join("note.md"), b"# legacy").unwrap();
    fs::write(
        legacy_app_data.join("preferences.json"),
        serde_json::json!({ "markdownOutputDir": legacy_markdown }).to_string(),
    )
    .unwrap();

    let store = StorageLayoutStore::from_executable(&executable).unwrap();
    let state = store
        .resolve_bootstrap(&LegacyStorageProbe {
            app_data_dir: legacy_app_data.clone(),
            old_default_markdown_dir: root.path().join("old-videos"),
        })
        .unwrap();

    assert_eq!(
        state.status,
        StorageBootstrapStatus::LegacyMigrationAvailable
    );
    assert_eq!(state.layout.unwrap().paths.app_data_dir, legacy_app_data);
    assert!(!root.path().join("portable/VedioNotesData/AppData").exists());
}

#[test]
fn unwritable_executable_without_locator_requires_setup() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("portable/VedioNotes.exe");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    let fallback = Arc::new(MemoryFallback::default());
    let store = StorageLayoutStore::from_executable(&executable)
        .unwrap()
        .with_fallback(fallback.clone())
        .with_manifest_writable_override(false);
    let state = store
        .resolve_bootstrap(&LegacyStorageProbe {
            app_data_dir: root.path().join("missing-legacy"),
            old_default_markdown_dir: root.path().join("missing-markdown"),
        })
        .unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::StorageSetupRequired);
    assert!(state.layout.is_none());
    assert!(fallback.load().unwrap().is_none());
}

#[test]
fn fallback_layout_is_loaded_when_file_locator_is_unavailable() {
    let fixture = LayoutFixture::new();
    let fallback = Arc::new(MemoryFallback::default());
    let layout = fixture.layout(11);
    fallback
        .save(&serde_json::to_vec_pretty(&layout).unwrap())
        .unwrap();
    let store = StorageLayoutStore::from_manifest_path(fixture.primary())
        .with_fallback(fallback)
        .with_manifest_writable_override(false);
    assert_eq!(store.load().unwrap(), Some(layout));
}

#[test]
fn writable_clean_install_uses_portable_defaults_without_creating_content() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("portable/VedioNotes.exe");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    let store = StorageLayoutStore::from_executable(&executable)
        .unwrap()
        .with_manifest_writable_override(true);
    let state = store
        .resolve_bootstrap(&LegacyStorageProbe {
            app_data_dir: root.path().join("missing-legacy"),
            old_default_markdown_dir: root.path().join("missing-markdown"),
        })
        .unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::Ready);
    let layout = state.layout.unwrap();
    assert_eq!(
        layout.paths.app_data_dir,
        root.path().join("portable/VedioNotesData/AppData")
    );
    assert!(!layout.paths.app_data_dir.exists());
    assert!(!layout.paths.markdown_dir.exists());
    assert!(!layout.paths.log_dir.exists());
}

#[test]
fn managed_services_keep_all_three_roots_independent() {
    let fixture = LayoutFixture::new();
    let layout = fixture.layout(9);
    let services = ManagedServices::from_storage_layout(layout.clone());
    assert_eq!(services.app_data_root().unwrap(), layout.paths.app_data_dir);
    assert_eq!(services.markdown_root().unwrap(), layout.paths.markdown_dir);
    assert_eq!(services.log_root().unwrap(), layout.paths.log_dir);
    assert_eq!(
        services.temporary_media_root().unwrap(),
        layout.paths.app_data_dir.join("Cache/TemporaryMedia")
    );
}
