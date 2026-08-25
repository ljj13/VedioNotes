# VedioNotes Portable Storage Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make AppData, Markdown, and Logs independently movable, default all large/persistent data beside the EXE, and migrate only after explicit confirmation with restart validation and automatic source deletion.

**Architecture:** Add an out-of-band `StorageLayoutStore` that resolves three authoritative roots before `ManagedServices` starts, with a Windows HKCU locator only when the EXE directory is not writable. A Rust migration state machine copies into staging, verifies content, atomically journals the switch, restarts, validates the new roots, then deletes the old roots; React exposes the same plan/confirm/progress flow for startup migration, About, and Data Management.

**Tech Stack:** Tauri 2, Rust 2021, rusqlite, sha2, winreg (Windows fallback), React 19, TypeScript 5.8, HeroUI 3, Vitest, WebView2 CDP.

**Spec:** `docs/superpowers/specs/2026-08-25-portable-storage-migration-design.md`

## Global Constraints

- Every migration, including “restore default,” requires a fresh user confirmation and one-time migration ID.
- New installs default to `VedioNotesData/AppData`, `VedioNotesData/Markdown`, and `VedioNotesData/Logs` beside the EXE.
- Never silently fall back to `%AppData%`, the Videos folder, or `std::env::temp_dir()` for persistent or large VedioNotes data.
- Source directories are deleted automatically only after the restarted process validates the new layout.
- Target directories must be absent or empty; v1 never merges a non-empty target.
- AppData, Markdown, and Logs final roots must be distinct and non-nested.
- Migration telemetry must not log or emit complete paths or current file names.
- No Python, NTFS junction, new UI library, titlebar change, or unrelated settings refactor.
- Preserve the current `custom-protocol` release feature and verify `http://tauri.localhost/` in the final EXE.
- The current worktree contains existing user changes. Never run `git reset`, `git clean`, bulk formatting, or `git add -A`. Before each commit, inspect `git diff --cached --name-only`; if a listed path contains pre-existing unrelated hunks, leave the task uncommitted and record the checkpoint instead of absorbing those hunks.

---

## File Map

### New Rust files

- `src-tauri/src/storage_layout.rs` — storage layout types, default paths, JSON/HKCU locator, legacy discovery, bootstrap state, atomic persistence.
- `src-tauri/src/storage_migration.rs` — planning, confirmation tokens, validation, copy, SHA-256/SQLite verification, cancellation, journal, rollback, source deletion.
- `src-tauri/tests/storage_layout_test.rs` — default path, locator, legacy, corruption and setup-required tests.
- `src-tauri/tests/storage_migration_test.rs` — planner, copy, verify, cancel, rollback, restart-finalization and deletion tests.
- `src-tauri/examples/storage_migration_probe.rs` — isolated real-filesystem acceptance probe.

### New frontend files

- `src/platform/settings/storage.ts` — typed storage platform adapter and directory chooser.
- `src/features/storage/StorageRoot.tsx` — bootstrap gate, provider and startup legacy migration coordinator.
- `src/features/storage/StorageMigrationDialog.tsx` — shared plan confirmation and progress dialog.
- `src/features/storage/storageContext.ts` — context contract consumed by About and Data Management.
- `src/features/storage/storage-migration.css` — scoped dialog/card/progress responsive styles.
- `src/features/storage/StorageRoot.test.tsx` — initialization, legacy prompt and restart state tests.
- `src/features/storage/StorageMigrationDialog.test.tsx` — confirmation/cancel/progress tests.
- `src/lib/bridge.storage.test.ts` — exact Tauri command and event payload tests.
- `tests/static/storage-migration-contract.test.mjs` — architecture/default-path/no-C-fallback source contract.
- `tests/static/storage-migration-privacy.test.mjs` — path/file-name leakage gate.
- `scripts/storage-migration-visual-probe.mjs` — actual WebView2 screenshot and geometry probe.

### Existing files to modify

- `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/preferences.rs`, `src-tauri/src/data_management.rs`, `src-tauri/src/diagnostics.rs`.
- Rust tests that construct `ManagedServices`, `DataManagementService`, diagnostics, or task work directories.
- `src/lib/types.ts`, `src/lib/bridge.ts`, `src/platform/settings/index.ts`.
- `src/main.tsx`, `src/App.tsx` only where storage bootstrap gating is required.
- `src/features/settings/tabs/AboutTab.tsx`, `AboutTab.test.tsx`, `DataManagementTab.tsx`, `DataManagementTab.test.tsx`.
- `src/styles/cipher-settings.css` only for the existing About directory card action row.

---

### Task 1: Define the authoritative storage layout and atomic JSON store

**Files:**
- Create: `src-tauri/src/storage_layout.rs`
- Create: `src-tauri/tests/storage_layout_test.rs`
- Modify: `src-tauri/src/lib.rs:1-30`

**Interfaces:**
- Produces `StoragePaths`, `StorageLayout`, `MigrationJournal`, `StorageLayoutStore`, `default_storage_paths(executable: &Path)`, and `paths_are_distinct_and_non_nested`.
- `StorageLayoutStore::load()` returns `Result<Option<StorageLayout>, AppError>`.
- `StorageLayoutStore::save_atomic(&StorageLayout)` writes the primary and backup without modifying user content directories.

- [ ] **Step 1: Write failing default-layout and atomic-recovery tests**

```rust
#[test]
fn default_layout_is_beside_the_executable() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("VedioNotes.exe");
    let paths = default_storage_paths(&executable).unwrap();
    assert_eq!(paths.app_data_dir, root.path().join("VedioNotesData/AppData"));
    assert_eq!(paths.markdown_dir, root.path().join("VedioNotesData/Markdown"));
    assert_eq!(paths.log_dir, root.path().join("VedioNotesData/Logs"));
}

#[test]
fn corrupt_primary_recovers_the_last_valid_backup() {
    let fixture = LayoutFixture::new();
    let saved = fixture.layout(7);
    fixture.store.save_atomic(&saved).unwrap();
    std::fs::write(fixture.primary(), b"{broken").unwrap();
    assert_eq!(fixture.store.load().unwrap().unwrap().revision, 7);
}
```

- [ ] **Step 2: Run the tests and confirm RED**

Run:

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_layout_test default_layout_is_beside_the_executable
```

Expected: compile failure because `storage_layout` and `default_storage_paths` do not exist.

- [ ] **Step 3: Implement the minimal layout types and atomic file store**

```rust
pub const STORAGE_LAYOUT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePaths {
    pub app_data_dir: PathBuf,
    pub markdown_dir: PathBuf,
    pub log_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageLayout {
    pub schema_version: u32,
    pub revision: u64,
    #[serde(flatten)]
    pub paths: StoragePaths,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_migration: Option<MigrationJournal>,
}

pub fn default_storage_paths(executable: &Path) -> Result<StoragePaths, AppError> {
    let parent = executable.parent().ok_or_else(storage_executable_parent_error)?;
    let root = parent.join("VedioNotesData");
    Ok(StoragePaths {
        app_data_dir: root.join("AppData"),
        markdown_dir: root.join("Markdown"),
        log_dir: root.join("Logs"),
    })
}
```

Implement `save_atomic` as `VedioNotes.paths.tmp` → `sync_all` → primary-to-backup → temp-to-primary rename. Parse only schema `1`, reject missing/empty roots and run `paths_are_distinct_and_non_nested` before returning a layout.

- [ ] **Step 4: Run the complete layout test target**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_layout_test
```

Expected: all layout/default/backup tests pass.

- [ ] **Step 5: Commit only the new layout unit if staging is clean**

```powershell
git add src-tauri/src/storage_layout.rs src-tauri/tests/storage_layout_test.rs src-tauri/src/lib.rs
git diff --cached --name-only
git commit -m "feat: add portable storage layout store"
```

Expected staged paths: exactly the three paths above; otherwise unstage and record the checkpoint without committing.

---

### Task 2: Add Windows locator fallback, legacy discovery, and setup-required bootstrap

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/storage_layout.rs`
- Modify: `src-tauri/tests/storage_layout_test.rs`

**Interfaces:**
- Consumes `StorageLayoutStore` and `StoragePaths` from Task 1.
- Produces `LayoutFallbackBackend`, `WindowsRegistryLayoutBackend`, `LegacyStorageProbe`, `StorageBootstrapState`, and `StorageLayoutStore::resolve_bootstrap`.
- `StorageBootstrapState.status` is one of `ready`, `storage_setup_required`, `legacy_migration_available`, or `recovered`.

- [ ] **Step 1: Add failing bootstrap precedence tests**

```rust
#[test]
fn legacy_data_is_discovered_before_empty_portable_defaults() {
    let fixture = BootstrapFixture::with_legacy_files();
    let state = fixture.store.resolve_bootstrap(&fixture.legacy_probe()).unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::LegacyMigrationAvailable);
    assert_eq!(state.layout.unwrap().paths.app_data_dir, fixture.legacy_app_data());
    assert!(!fixture.portable_app_data().exists());
}

#[test]
fn unwritable_executable_without_locator_requires_setup() {
    let fixture = BootstrapFixture::unwritable_without_legacy();
    let state = fixture.store.resolve_bootstrap(&fixture.legacy_probe()).unwrap();
    assert_eq!(state.status, StorageBootstrapStatus::StorageSetupRequired);
    assert!(fixture.fallback.load().unwrap().is_none());
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_layout_test legacy_data_is_discovered_before_empty_portable_defaults
```

Expected: compile failure because bootstrap types and `resolve_bootstrap` are absent.

- [ ] **Step 3: Add the registry dependency and injectable fallback**

Add the already-cached Windows dependency as a direct target dependency:

```toml
[target.'cfg(windows)'.dependencies]
winreg = "0.55"
```

Implement:

```rust
pub trait LayoutFallbackBackend: Send + Sync {
    fn load(&self) -> Result<Option<Vec<u8>>, AppError>;
    fn save(&self, bytes: &[u8]) -> Result<(), AppError>;
}

#[cfg(windows)]
pub struct WindowsRegistryLayoutBackend;
```

Use `HKCU\Software\VedioNotes`, value name `StorageLayoutV1`. The value contains only serialized `StorageLayout`; no note, prompt, log, credential or model content.

- [ ] **Step 4: Implement legacy discovery without moving data**

```rust
pub struct LegacyStorageProbe {
    pub app_data_dir: PathBuf,
    pub old_default_markdown_dir: PathBuf,
}

pub fn discover_legacy_layout(probe: &LegacyStorageProbe) -> Result<Option<StorageLayout>, AppError>;
```

Read legacy `preferences.json` only to recover `markdownOutputDir`; map Logs to `legacy_app_data/logs`. Save a legacy layout pointer only after validation, set `legacy_migration_available = true` in the bootstrap response, and create no portable data directories.

- [ ] **Step 5: Verify all bootstrap cases**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_layout_test
```

Expected: portable default, file locator, registry fallback, legacy-first, setup-required, corrupt-primary and unsupported-schema cases all pass.

- [ ] **Step 6: Commit the bootstrap unit**

```powershell
git add src-tauri/Cargo.toml src-tauri/src/storage_layout.rs src-tauri/tests/storage_layout_test.rs
git diff --cached --name-only
git commit -m "feat: resolve portable and legacy storage layouts"
```

---

### Task 3: Make ManagedServices and all file producers consume StorageLayout roots

**Files:**
- Modify: `src-tauri/src/commands.rs:234-340,462-636,1121-1335,2520-2760,3470-3630`
- Modify: `src-tauri/src/data_management.rs:165-325`
- Modify: `src-tauri/src/diagnostics.rs:75-180`
- Modify: `src-tauri/src/preferences.rs:20-55,100-170,279-315`
- Modify: affected Rust tests constructing those services.

**Interfaces:**
- Consumes `StorageLayout.paths` from Task 1.
- Produces `ManagedServices::from_storage_layout`, `app_data_root()`, `markdown_root()`, `log_root()`, `temporary_media_root()`, and `create_task_work_dir(root, task_id)`.
- `DataManagementService::new(app_data_root, temporary_media_root, log_root)` no longer derives Logs from AppData.
- `DiagnosticLogger::new(log_root)` writes directly into the supplied Logs root.

- [ ] **Step 1: Write failing root-isolation tests**

```rust
#[test]
fn managed_services_keep_all_three_roots_independent() {
    let layout = fixture_layout();
    let services = ManagedServices::from_storage_layout(layout.clone());
    assert_eq!(services.app_data_root().unwrap(), layout.paths.app_data_dir);
    assert_eq!(services.markdown_root().unwrap(), layout.paths.markdown_dir);
    assert_eq!(services.log_root().unwrap(), layout.paths.log_dir);
    assert_eq!(services.temporary_media_root().unwrap(), layout.paths.app_data_dir.join("Cache/TemporaryMedia"));
}

#[test]
fn task_workspace_never_uses_the_system_temp_directory() {
    let root = tempfile::tempdir().unwrap();
    let work = create_task_work_dir(&root.path().join("TemporaryMedia"), "task-1").unwrap();
    assert!(work.starts_with(root.path()));
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test data_management_test --test preferences_test
```

Expected: compile failures for the new constructors and `create_task_work_dir` signature.

- [ ] **Step 3: Refactor path ownership without changing business data formats**

Change `ManagedServices` to carry explicit roots:

```rust
pub struct ManagedServices {
    app_data_root: PathBuf,
    markdown_root: PathBuf,
    log_root: PathBuf,
    temporary_media_root: PathBuf,
    pub profile_path: PathBuf,
    pub preferences_path: PathBuf,
    pub history_path: PathBuf,
    pub capability_path: PathBuf,
    // existing registries, credential backend and locks remain
}
```

Keep `ManagedServices::new(profile_path)` only as a test compatibility constructor that derives a complete isolated layout from the supplied temporary parent. Production must call `from_storage_layout`.

- [ ] **Step 4: Remove runtime path bypasses**

Replace all production calls to:

```rust
app.path().app_data_dir()
std::env::temp_dir().join("video-distiller")
dirs::video_dir().join("video-distiller")
```

with the corresponding `ManagedServices` root. In the distillation worker, clone the resolved roots before `spawn_blocking`; use `services.sensevoice_root()`, `services.local_model_root()`, `services.cuda_runtime_root()`, and `services.markdown_root()`.

Retain `AppPreferences.markdown_output_dir` for one compatibility schema cycle, but rename its resolver to `resolve_legacy_markdown_output_dir` and call it only from legacy discovery tests/code.

- [ ] **Step 5: Audit direct path calls**

Run:

```powershell
Get-ChildItem src-tauri\src -Recurse -Filter *.rs | Select-String 'app_data_dir\(\)|dirs::video_dir\(\)|std::env::temp_dir\(\)'
```

Expected: no persistent/model/task-work path uses remain. Any remaining system-temp use must have a code comment proving it is a small, third-party-required ephemeral file and a test that it is removed.

- [ ] **Step 6: Run path-related Rust tests**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test preferences_test --test data_management_test --test diagnostics_test --test task_store_test
```

Expected: all pass and no test touches the real user profile.

- [ ] **Step 7: Commit the rooted-services unit**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/data_management.rs src-tauri/src/diagnostics.rs src-tauri/src/preferences.rs src-tauri/tests
git diff --cached --name-only
git commit -m "refactor: route services through storage layout"
```

If `src-tauri/src/commands.rs` contains unrelated pre-existing hunks, do not commit this task in the dirty worktree.

---

### Task 4: Implement migration planning, path safety, and one-time confirmation IDs

**Files:**
- Create: `src-tauri/src/storage_migration.rs`
- Create: `src-tauri/tests/storage_migration_test.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes `StorageLayoutStore`, `StorageLayout`, `StoragePaths`.
- Produces `StorageCategory`, `StorageMigrationRequest`, `StorageMigrationPlan`, `StorageMigrationService::plan`, and `StorageMigrationService::consume_plan`.
- Uses injectable `AvailableSpaceProbe` and `MigrationClock`; production probes Windows volume space, tests use deterministic values.

- [ ] **Step 1: Write failing plan safety tests**

```rust
#[test]
fn plan_rejects_nested_and_non_empty_targets() {
    let fixture = MigrationFixture::new();
    assert_code(
        fixture.plan(StorageCategory::AppData, fixture.source.join("child")),
        "STORAGE_PATH_OVERLAP",
    );
    let occupied = fixture.root.path().join("occupied");
    std::fs::create_dir_all(&occupied).unwrap();
    std::fs::write(occupied.join("existing.txt"), b"x").unwrap();
    assert_code(fixture.plan(StorageCategory::AppData, occupied), "STORAGE_TARGET_NOT_EMPTY");
}

#[test]
fn migration_id_is_single_use_and_revision_bound() {
    let fixture = MigrationFixture::new();
    let plan = fixture.valid_plan();
    fixture.service.consume_plan(&plan.migration_id, plan.layout_revision).unwrap();
    assert_code(
        fixture.service.consume_plan(&plan.migration_id, plan.layout_revision),
        "STORAGE_PLAN_EXPIRED",
    );
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test migration_id_is_single_use_and_revision_bound
```

Expected: compile failure because migration planner types do not exist.

- [ ] **Step 3: Implement plan types and exact validation rules**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageCategory { AppData, Markdown, Logs, AllLegacy }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageMigrationPlan {
    pub migration_id: String,
    pub category: StorageCategory,
    pub source_display: String,
    pub target_display: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub expires_at: String,
    pub layout_revision: u64,
}
```

Set expiry to 10 minutes. Store the canonical source/target only in the private in-memory plan, never in the emitted progress payload. Reserve `max(total_bytes / 10, 256 MiB)` in the target-space calculation. Reject roots, Windows system directories, overlap, reparse-point escape, three-root collision, non-empty target and a changed layout revision.

- [ ] **Step 4: Add legacy nested-log dependency handling**

If legacy Logs is inside legacy AppData, reject an AppData-only plan with `STORAGE_PATH_OVERLAP` and recovery “请先迁移日志目录，或使用完整旧版迁移”。`AllLegacy` creates three coordinated source/target entries and excludes `logs` from the AppData traversal.

- [ ] **Step 5: Run the planner suite**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test plan_
```

Expected: all plan, expiry, revision, space, permission, reparse and target-content tests pass.

- [ ] **Step 6: Commit the planner unit**

```powershell
git add src-tauri/src/storage_migration.rs src-tauri/tests/storage_migration_test.rs src-tauri/src/lib.rs
git diff --cached --name-only
git commit -m "feat: plan confirmed storage migrations"
```

---

### Task 5: Implement staged copy, progress, cancellation, and verification

**Files:**
- Modify: `src-tauri/src/storage_migration.rs`
- Modify: `src-tauri/tests/storage_migration_test.rs`

**Interfaces:**
- Produces `StorageMigrationProgress`, `MigrationStage`, `MigrationExecution`, `StorageMigrationService::execute`, and `StorageMigrationService::cancel`.
- Progress callbacks contain counts/bytes only; private executor state retains paths.

- [ ] **Step 1: Write failing copy/cancel/verify tests**

```rust
#[test]
fn cancelling_copy_removes_staging_and_preserves_source_and_layout() {
    let fixture = MigrationFixture::with_files(8);
    let original = fixture.store.load().unwrap().unwrap();
    let result = fixture.execute_with_progress(|progress, service| {
        if progress.processed_files == 2 { service.cancel().unwrap(); }
    });
    assert_code(result, "STORAGE_MIGRATION_CANCELLED");
    assert_eq!(fixture.store.load().unwrap().unwrap(), original);
    assert!(fixture.source.join("file-0.bin").exists());
    assert!(!fixture.staging_parent_contains_migration());
}

#[test]
fn sqlite_and_hash_mismatch_fail_before_switching() {
    let fixture = MigrationFixture::with_history_database();
    fixture.inject_target_corruption_after_copy();
    assert_code(fixture.execute(), "STORAGE_VERIFY_FAILED");
    assert_eq!(fixture.store.load().unwrap().unwrap().revision, 1);
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test cancelling_copy_removes_staging_and_preserves_source_and_layout
```

Expected: compile failure for `execute`/`cancel`.

- [ ] **Step 3: Implement streaming copy and redacted progress**

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageMigrationProgress {
    pub migration_id: String,
    pub category: StorageCategory,
    pub stage: MigrationStage,
    pub processed_files: u64,
    pub total_files: u64,
    pub processed_bytes: u64,
    pub total_bytes: u64,
    pub cancellable: bool,
}
```

Copy into `<target-parent>/.vedionotes-migrating-<migrationId>`. Read/write in bounded chunks, check the cancel flag between chunks, reject symlinks/reparse points, preserve relative paths, and remove staging on cancellation or pre-switch failure.

- [ ] **Step 4: Implement verification**

Build a source manifest of relative path, size and streaming SHA-256. Compare it to the staging manifest. Additionally parse `.json` files that belong to VedioNotes configuration and execute:

```rust
let connection = rusqlite::Connection::open(staged_history)?;
let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
if integrity != "ok" { return Err(storage_verify_failed()); }
```

Do not read model files into a `Vec<u8>`.

- [ ] **Step 5: Verify cancellation boundaries**

Copying is cancellable. Set `cancellable = false` before verification begins; `cancel()` during verifying/switching returns `STORAGE_MIGRATION_NOT_CANCELLABLE` and does not mutate files.

- [ ] **Step 6: Run the execution suite**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test execute_
```

Expected: copy, progress monotonicity, cancel, JSON parse, SQLite integrity, SHA mismatch and cleanup tests pass.

- [ ] **Step 7: Commit the executor unit**

```powershell
git add src-tauri/src/storage_migration.rs src-tauri/tests/storage_migration_test.rs
git diff --cached --name-only
git commit -m "feat: copy and verify storage migrations"
```

---

### Task 6: Journal the switch and finalize or roll back after restart

**Files:**
- Modify: `src-tauri/src/storage_layout.rs`
- Modify: `src-tauri/src/storage_migration.rs`
- Modify: `src-tauri/tests/storage_migration_test.rs`

**Interfaces:**
- Produces `MigrationJournal`, `RestartValidationOutcome`, `StorageMigrationService::switch_layout`, and `finalize_pending_migration`.
- `finalize_pending_migration` runs before normal services begin writing and returns `Completed`, `RolledBack`, or `DeletePending`.

- [ ] **Step 1: Write failing restart-finalization tests**

```rust
#[test]
fn restarted_process_validates_target_then_deletes_source() {
    let fixture = MigrationFixture::switched_pending_restart();
    let outcome = fixture.service.finalize_pending_migration().unwrap();
    assert_eq!(outcome, RestartValidationOutcome::Completed);
    assert!(!fixture.source.exists());
    assert!(fixture.target.join("history.sqlite").exists());
    assert!(fixture.store.load().unwrap().unwrap().pending_migration.is_none());
}

#[test]
fn failed_restart_validation_restores_old_layout_and_keeps_source() {
    let fixture = MigrationFixture::switched_with_unreadable_target();
    let outcome = fixture.service.finalize_pending_migration().unwrap();
    assert_eq!(outcome, RestartValidationOutcome::RolledBack);
    assert!(fixture.source.exists());
    assert_eq!(fixture.store.load().unwrap().unwrap().paths, fixture.previous_paths);
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test restarted_process_validates_target_then_deletes_source
```

Expected: compile failure for restart finalization.

- [ ] **Step 3: Implement journal-before-restart switching**

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationJournal {
    pub migration_id: String,
    pub category: StorageCategory,
    pub previous_paths: StoragePaths,
    pub next_paths: StoragePaths,
    pub sources_to_delete: Vec<PathBuf>,
    pub stage: JournalStage,
    pub created_at: String,
}
```

Rename verified staging to the final target first, then atomically save a layout containing `next_paths` plus the journal. Never delete source in the old process.

- [ ] **Step 4: Implement startup health checks and idempotent deletion**

Health checks must open/parse preferences and profiles when present, run SQLite integrity, create/delete a Markdown probe file, and create/append/delete a Logs probe file. On success set journal stage `deleting_source`, save it, delete only the canonical sources recorded by the validated plan, and clear the journal. If deletion is interrupted, the next start resumes from `deleting_source`.

- [ ] **Step 5: Implement rollback**

On target health failure, save `previous_paths` with no pending journal before normal services start. Keep all source files. Return structured `STORAGE_RESTART_VALIDATION_FAILED`; if restoring the locator also fails, return `STORAGE_ROLLBACK_FAILED` and do not delete either side.

- [ ] **Step 6: Run crash/restart tests**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test restart_
```

Expected: successful finalization, rollback, interrupted deletion resume and idempotent second-start tests pass.

- [ ] **Step 7: Commit the journal unit**

```powershell
git add src-tauri/src/storage_layout.rs src-tauri/src/storage_migration.rs src-tauri/tests/storage_migration_test.rs
git diff --cached --name-only
git commit -m "feat: finalize storage moves after restart"
```

---

### Task 7: Add operation exclusion, Tauri commands, redacted events, and restart

**Files:**
- Modify: `src-tauri/src/commands.rs:1-90,234-340,1120-1365,1390-1430`
- Modify: `src-tauri/src/lib.rs:30-135`
- Create or modify: focused Rust command tests under `src-tauri/tests/storage_migration_test.rs`.

**Interfaces:**
- Consumes layout/migration services from Tasks 1-6.
- Produces Tauri commands exactly named `get_storage_layout`, `initialize_storage_layout`, `get_legacy_storage_migration`, `plan_storage_migration`, `execute_storage_migration`, `cancel_storage_migration`, `get_storage_migration_status`.
- Emits `storage-migration://progress` with `StorageMigrationProgress` only.

- [ ] **Step 1: Write failing busy-state and command-helper tests**

```rust
#[test]
fn active_task_or_download_blocks_migration() {
    let state = AppState::new();
    state.cancellation_tokens.lock().unwrap().insert("task-1".into(), Arc::new(AtomicBool::new(false)));
    assert_code(storage_activity_snapshot(&state).ensure_idle(), "STORAGE_BUSY");
}

#[test]
fn initialize_rejects_when_legacy_data_exists() {
    let fixture = CommandFixture::with_legacy_bootstrap();
    assert_code(fixture.initialize_storage_layout(fixture.target_root()), "STORAGE_LEGACY_MIGRATION_REQUIRED");
}
```

- [ ] **Step 2: Run and confirm RED**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test active_task_or_download_blocks_migration
```

Expected: missing activity snapshot/commands.

- [ ] **Step 3: Add shared operation flags and RAII guards**

Extend `AppState` with atomic flags for local model download, CUDA, SenseVoice, cache clearing and storage migration. Add:

```rust
pub struct AtomicOperationGuard<'a>(&'a AtomicBool);

impl<'a> AtomicOperationGuard<'a> {
    pub fn acquire(flag: &'a AtomicBool, code: &'static str) -> Result<Self, AppError>;
}

impl Drop for AtomicOperationGuard<'_> {
    fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); }
}
```

Use guards in every long file-writing command. `start_distillation`, downloads and cache/log clearing reject while migration is active; migration planning/execution rejects while another operation is active.

- [ ] **Step 4: Implement the storage commands through testable helpers**

Keep Tauri wrappers thin and put logic in `*_for_services` helpers. `execute_storage_migration` runs blocking filesystem work in `spawn_blocking`, emits progress, saves the journal, emits a final `restart_required` stage, and calls `app.restart()` only after the final event is emitted.

`initialize_storage_layout(root)` validates that no layout/legacy data exists, creates `AppData/Markdown/Logs`, atomically saves the locator, then restarts. It never calls migration execution and cannot be used when legacy data exists.

- [ ] **Step 5: Register modules, state, commands, and startup finalization**

In `lib.rs`:

```rust
pub mod storage_layout;
pub mod storage_migration;
```

Resolve the executable, locator and legacy probe before diagnostics. Run `finalize_pending_migration`, then always manage both `StorageRuntime` and `ManagedServices`, because existing Tauri commands declare `State<ManagedServices>` even while the setup screen is active. For a ready or legacy-active layout, construct `ManagedServices::from_storage_layout`. For `storage_setup_required`, construct `ManagedServices::unconfigured(default_storage_paths(&executable))`; this constructor must perform no filesystem writes, start no diagnostics, and expose `storage_ready = false`. `StorageRoot` must not mount `App` or invoke any non-storage command until initialization succeeds. Add a Rust assertion that the unconfigured constructor creates no directories and a frontend assertion that setup-required invokes only the seven storage commands. Register all seven commands in `generate_handler!`.

- [ ] **Step 6: Run command and concurrency tests**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --test storage_migration_test command_
& 'G:\Environments\rust\cargo\bin\cargo.exe' check --offline --jobs 1 --manifest-path src-tauri\Cargo.toml
```

Expected: commands serialize camelCase payloads, confirmation cannot be bypassed, busy operations are rejected, and compilation succeeds.

- [ ] **Step 7: Commit the Tauri integration unit**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/storage_migration_test.rs
git diff --cached --name-only
git commit -m "feat: expose confirmed storage migration commands"
```

---

### Task 8: Add TypeScript storage contracts, bridge calls, event listener, and platform adapter

**Files:**
- Modify: `src/lib/types.ts`
- Modify: `src/lib/bridge.ts`
- Create: `src/lib/bridge.storage.test.ts`
- Create: `src/platform/settings/storage.ts`
- Modify: `src/platform/settings/index.ts`
- Modify: `src/platform/settings/settingsPlatform.test.ts`

**Interfaces:**
- Mirrors Rust camelCase types exactly.
- Produces bridge functions `getStorageLayout`, `initializeStorageLayout`, `getLegacyStorageMigration`, `planStorageMigration`, `executeStorageMigration`, `cancelStorageMigration`, `getStorageMigrationStatus`, `onStorageMigrationProgress`.
- Produces `settingsPlatform.storage.chooseDirectory()` using the existing Tauri dialog plugin.

- [ ] **Step 1: Write failing bridge payload tests**

```ts
it('uses a one-time migration id and never sends a confirmed boolean', async () => {
  await executeStorageMigration('migration-7');
  expect(invoke).toHaveBeenCalledWith('execute_storage_migration', { migrationId: 'migration-7' });
  expect(JSON.stringify(invoke.mock.calls)).not.toContain('confirmed');
});

it('forwards only redacted progress fields', async () => {
  const callback = vi.fn();
  await onStorageMigrationProgress(callback);
  emitStorageProgress({ migrationId: 'm1', category: 'logs', stage: 'copying', processedFiles: 1, totalFiles: 3, processedBytes: 10, totalBytes: 30, cancellable: true });
  expect(callback).toHaveBeenCalledWith(expect.not.objectContaining({ path: expect.anything(), fileName: expect.anything() }));
});
```

- [ ] **Step 2: Run and confirm RED**

```powershell
npx vitest run src/lib/bridge.storage.test.ts
```

Expected: imports/functions are missing.

- [ ] **Step 3: Add exact frontend types**

```ts
export type StorageCategory = 'app_data' | 'markdown' | 'logs' | 'all_legacy';
export type StorageBootstrapStatus = 'ready' | 'storage_setup_required' | 'legacy_migration_available' | 'recovered';

export interface StoragePaths {
  appDataDir: string;
  markdownDir: string;
  logDir: string;
}

export interface StorageLayoutSnapshot {
  schemaVersion: 1;
  revision: number;
  paths: StoragePaths;
  defaults: StoragePaths;
  status: StorageBootstrapStatus;
  legacyMigrationAvailable: boolean;
}
```

Add plan/progress/status interfaces with the exact fields in the spec. Do not expose journal source deletion paths to React.

- [ ] **Step 4: Implement bridge and platform adapter**

```ts
export function executeStorageMigration(migrationId: string): Promise<void> {
  return invoke<void>('execute_storage_migration', { migrationId });
}

export function onStorageMigrationProgress(callback: (progress: StorageMigrationProgress) => void): Promise<UnlistenFn> {
  return listen<StorageMigrationProgress>('storage-migration://progress', event => callback(event.payload));
}
```

The adapter’s chooser returns `null` on cancel and rejects arrays. No component imports `@tauri-apps/plugin-dialog` directly.

- [ ] **Step 5: Run bridge/platform tests**

```powershell
npx vitest run src/lib/bridge.storage.test.ts src/platform/settings/settingsPlatform.test.ts
```

Expected: command names, camelCase argument mapping, cancel behavior and event cleanup pass.

- [ ] **Step 6: Commit the frontend contract unit**

```powershell
git add src/lib/types.ts src/lib/bridge.ts src/lib/bridge.storage.test.ts src/platform/settings/storage.ts src/platform/settings/index.ts src/platform/settings/settingsPlatform.test.ts
git diff --cached --name-only
git commit -m "feat: add typed storage migration bridge"
```

---

### Task 9: Build the shared migration context and confirmation/progress dialog

**Files:**
- Create: `src/features/storage/storageContext.ts`
- Create: `src/features/storage/StorageMigrationDialog.tsx`
- Create: `src/features/storage/StorageMigrationDialog.test.tsx`
- Create: `src/features/storage/storage-migration.css`

**Interfaces:**
- Consumes `settingsPlatform.storage` and bridge progress listener.
- Produces `StorageContextValue.requestMigration(category, target)`, `requestRestoreDefault(category)`, `openDirectory(category)`, current layout, pending plan and progress.
- Dialog has plan, executing, restart-required and failure modes.

- [ ] **Step 1: Write failing user-confirmation tests**

```tsx
it('does not execute until the user confirms the returned plan', async () => {
  render(<StorageMigrationHarness />);
  await user.click(screen.getByRole('button', { name: '更改位置' }));
  expect(platform.planStorageMigration).toHaveBeenCalledTimes(1);
  expect(platform.executeStorageMigration).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', { name: '确认迁移' }));
  expect(platform.executeStorageMigration).toHaveBeenCalledWith('migration-1');
});

it('allows cancel only while copying', async () => {
  render(<StorageMigrationHarness initialStage="copying" />);
  expect(screen.getByRole('button', { name: '取消迁移' })).toBeEnabled();
  emitProgress({ stage: 'verifying', cancellable: false });
  expect(screen.queryByRole('button', { name: '取消迁移' })).toBeNull();
});
```

- [ ] **Step 2: Run and confirm RED**

```powershell
npx vitest run src/features/storage/StorageMigrationDialog.test.tsx
```

Expected: missing dialog/context modules.

- [ ] **Step 3: Implement context state transitions**

Use a reducer with explicit states:

```ts
type StorageUiState =
  | { status: 'idle' }
  | { status: 'planning'; category: StorageCategory }
  | { status: 'confirming'; plan: StorageMigrationPlan }
  | { status: 'executing'; plan: StorageMigrationPlan; progress: StorageMigrationProgress }
  | { status: 'restart_required'; plan: StorageMigrationPlan }
  | { status: 'error'; message: string; recovery: string };
```

Canceling the directory picker or confirmation returns to idle. An execution error preserves the current layout and displays the structured recovery message.

- [ ] **Step 4: Implement accessible dialogs and progress**

Use existing HeroUI `AlertDialog`, `Button`, and `ProgressBar`. Source/target display uses `<code>` with `overflow-wrap:anywhere`; the confirmation copy states that the app restarts and deletes the old directory after validation. Disable overlay/Escape close during executing, verifying, switching and restart-required states.

- [ ] **Step 5: Run dialog behavior tests**

```powershell
npx vitest run src/features/storage/StorageMigrationDialog.test.tsx
```

Expected: explicit confirmation, picker cancellation, plan expiry error, copy cancellation, non-cancellable verification, focus and long-path layout tests pass.

- [ ] **Step 6: Commit the shared UI unit**

```powershell
git add src/features/storage/storageContext.ts src/features/storage/StorageMigrationDialog.tsx src/features/storage/StorageMigrationDialog.test.tsx src/features/storage/storage-migration.css
git diff --cached --name-only
git commit -m "feat: add storage migration confirmation dialog"
```

---

### Task 10: Add three movable directory cards and consolidate Data Management

**Files:**
- Modify: `src/features/settings/tabs/AboutTab.tsx:1-170`
- Modify: `src/features/settings/tabs/AboutTab.test.tsx`
- Modify: `src/features/settings/tabs/DataManagementTab.tsx:55-190,260-310`
- Modify: `src/features/settings/tabs/DataManagementTab.test.tsx`
- Modify: `src/styles/cipher-settings.css:1542-1580`
- Modify: `src/platform/settings/data.ts`

**Interfaces:**
- Consumes `useStorage()` from Task 9.
- Removes normal runtime use of `setMarkdownOutputDir` and `chooseExportDirectory` from Data Management.
- About directory cards invoke the same context actions for AppData, Markdown and Logs.

- [ ] **Step 1: Extend About tests and confirm RED**

```tsx
it('offers open, change and restore actions for all three directories', async () => {
  renderAboutWithStorage(customLayout);
  expect(await screen.findAllByRole('button', { name: '打开目录' })).toHaveLength(3);
  expect(screen.getAllByRole('button', { name: '更改位置' })).toHaveLength(3);
  expect(screen.getAllByRole('button', { name: '恢复默认' })).toHaveLength(3);
});

it('disables restore only for directories already at their default', async () => {
  renderAboutWithStorage(mixedLayout);
  expect(screen.getByTestId('app-data-restore')).toBeDisabled();
  expect(screen.getByTestId('markdown-restore')).toBeEnabled();
});
```

- [ ] **Step 2: Run and confirm RED**

```powershell
npx vitest run src/features/settings/tabs/AboutTab.test.tsx src/features/settings/tabs/DataManagementTab.test.tsx
```

Expected: change/restore buttons and storage context integration are absent.

- [ ] **Step 3: Update directory card structure**

Each directory descriptor includes `category`, `isDefault`, and calls context methods. Render a `默认`/`自定义` Chip, path code block, and one action row. Use `onPress`, stable aria-labels such as `更改应用数据目录`, and no absolute positioning.

- [ ] **Step 4: Route Data Management through StorageLayout**

Replace its local `preferences.markdownOutputDir` state and `setMarkdownOutputDir` handler with `layout.paths.markdownDir`, `requestMigration('markdown', selectedPath)` and `requestRestoreDefault('markdown')`. Keep export format preferences unchanged.

- [ ] **Step 5: Update scoped CSS**

```css
.cipher-settings-root .cipher-about-directory-actions {
  margin-top: auto;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

@container settings-shell (max-width: 760px) {
  .cipher-settings-root .cipher-about-directory-actions {
    grid-template-columns: 1fr;
  }
}
```

Buttons keep a minimum 40px height, icons use `currentColor`, paths wrap, and cards use `min-width:0`.

- [ ] **Step 6: Run settings tests**

```powershell
npx vitest run src/features/settings/tabs/AboutTab.test.tsx src/features/settings/tabs/DataManagementTab.test.tsx src/features/settings/CipherSettingsShell.test.tsx
```

Expected: all three categories work, Data Management shares Markdown state, and existing About metadata remains unchanged.

- [ ] **Step 7: Commit the settings UI unit**

```powershell
git add src/features/settings/tabs/AboutTab.tsx src/features/settings/tabs/AboutTab.test.tsx src/features/settings/tabs/DataManagementTab.tsx src/features/settings/tabs/DataManagementTab.test.tsx src/styles/cipher-settings.css src/platform/settings/data.ts
git diff --cached --name-only
git commit -m "feat: make all local directories movable"
```

---

### Task 11: Gate startup and reuse the dialog for legacy migration and first setup

**Files:**
- Create: `src/features/storage/StorageRoot.tsx`
- Create: `src/features/storage/StorageRoot.test.tsx`
- Modify: `src/main.tsx`
- Modify: `src/App.tsx` only if it currently performs bridge calls before its first render boundary.

**Interfaces:**
- Consumes bootstrap state and dialog/context from Tasks 8-9.
- Produces a root that renders `App` only when layout is ready; setup-required renders a directory-root chooser; legacy-ready renders `App` immediately and overlays the shared confirmation dialog.

- [ ] **Step 1: Write failing startup-gate tests**

```tsx
it('does not start normal app data requests before storage setup completes', async () => {
  bridge.getStorageLayout.mockResolvedValue({ status: 'storage_setup_required' });
  render(<StorageRoot><App /></StorageRoot>);
  expect(await screen.findByRole('heading', { name: '选择数据存放位置' })).toBeTruthy();
  expect(bridge.getPreferences).not.toHaveBeenCalled();
  expect(bridge.getProfiles).not.toHaveBeenCalled();
});

it('shows legacy migration only after the workbench renders', async () => {
  bridge.getStorageLayout.mockResolvedValue(legacyBootstrap);
  render(<StorageRoot><App /></StorageRoot>);
  expect(await screen.findByText('新建视频提炼')).toBeTruthy();
  expect(screen.getByRole('heading', { name: '迁移旧版数据' })).toBeTruthy();
  expect(bridge.executeStorageMigration).not.toHaveBeenCalled();
});
```

- [ ] **Step 2: Run and confirm RED**

```powershell
npx vitest run src/features/storage/StorageRoot.test.tsx
```

Expected: missing StorageRoot and normal app requests occur too early.

- [ ] **Step 3: Implement first-setup gating**

`StorageRoot` calls only `getStorageLayout` before deciding what to render. For setup-required, show the VedioNotes identity, explanation that no data will be written to C automatically, chosen root preview (`AppData/Markdown/Logs`), and a confirmation button calling `initializeStorageLayout(root)`. Canceling the picker leaves setup required. Detecting legacy causes `initializeStorageLayout` to surface `STORAGE_LEGACY_MIGRATION_REQUIRED` rather than proceeding.

- [ ] **Step 4: Implement legacy prompt without blocking initial paint**

For `legacy_migration_available`, provide the ready legacy layout to context, render `<App />`, then schedule `requestLegacyMigration()` in an effect. The effect only requests a plan; it never executes. “暂不迁移” closes the dialog for the current process and leaves the old layout active.

- [ ] **Step 5: Mount the gate before App**

In `main.tsx`:

```tsx
root.render(
  <StrictMode>
    <StorageRoot>
      <App />
    </StorageRoot>
  </StrictMode>,
);
```

Import `storage-migration.css` from the storage root, not from an unrelated settings tab.

- [ ] **Step 6: Run startup and App regression tests**

```powershell
npx vitest run src/features/storage/StorageRoot.test.tsx tests/ui/App.test.tsx src/App.local-whisper.test.tsx
```

Expected: setup gate prevents premature bridge calls, legacy prompt requires confirmation, and normal ready startup behavior remains green.

- [ ] **Step 7: Commit the startup unit**

```powershell
git add src/features/storage/StorageRoot.tsx src/features/storage/StorageRoot.test.tsx src/main.tsx src/App.tsx
git diff --cached --name-only
git commit -m "feat: gate startup on portable storage setup"
```

---

### Task 12: Add static security/privacy contracts and full automated regression

**Files:**
- Create: `tests/static/storage-migration-contract.test.mjs`
- Create: `tests/static/storage-migration-privacy.test.mjs`
- Modify: `package.json` only if adding named test scripts is useful; do not replace existing scripts.

**Interfaces:**
- Locks architecture and privacy rules independently of component mocks.

- [ ] **Step 1: Write the failing architecture contract**

```js
assert.match(layoutSource, /VedioNotesData[\\/]AppData/);
assert.match(layoutSource, /VedioNotesData[\\/]Markdown/);
assert.match(layoutSource, /VedioNotesData[\\/]Logs/);
assert.doesNotMatch(runtimeSources, /dirs::video_dir\(\)/);
assert.doesNotMatch(runtimeSources, /app\.path\(\)\.app_data_dir\(\)/);
assert.match(commandsSource, /STORAGE_PLAN_EXPIRED/);
assert.match(migrationSource, /PRAGMA integrity_check/);
```

Make the source selection explicit; exclude tests, fixtures, docs, output evidence and the legacy discovery function from “runtime default” assertions.

- [ ] **Step 2: Write privacy sentinel tests**

Use sentinels:

```text
D:\PRIVATE_STORAGE_SENTINEL\User Notes\secret-name.md
\\private-server\VedioNotes\PROMPT_SENTINEL_PRIVATE_TEXT
```

Run a failed and successful isolated migration and assert the sentinels do not occur in diagnostic logs, Tauri progress JSON, failure summaries or default diagnostic exports. The path layout file is an expected storage location and is excluded from the leak assertion.

- [ ] **Step 3: Run contracts and confirm meaningful failures before final fixes**

```powershell
node tests/static/storage-migration-contract.test.mjs
node tests/static/storage-migration-privacy.test.mjs
```

Expected before all integration work is complete: failures identify the remaining direct path or leak. Fix the named production boundary, never weaken the scan to hide it.

- [ ] **Step 4: Run the complete frontend and static suites**

```powershell
npm test
Get-ChildItem tests\static\*.test.mjs | ForEach-Object { node $_.FullName; if ($LASTEXITCODE -ne 0) { throw "Static gate failed: $($_.Name)" } }
npm run build
```

Expected: all Vitest files, all static gates, TypeScript and Vite production build pass.

- [ ] **Step 5: Run the complete Rust suite**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' check --offline --jobs 1 --manifest-path src-tauri\Cargo.toml
& 'G:\Environments\rust\cargo\bin\cargo.exe' test --offline --jobs 1 --manifest-path src-tauri\Cargo.toml
```

Expected: all non-network tests pass; only tests already explicitly ignored for live external networks remain ignored.

- [ ] **Step 6: Commit the gate unit**

```powershell
git add tests/static/storage-migration-contract.test.mjs tests/static/storage-migration-privacy.test.mjs package.json
git diff --cached --name-only
git commit -m "test: lock portable storage migration boundaries"
```

---

### Task 13: Execute isolated real migrations and build/verify the Release EXE

**Files:**
- Create: `src-tauri/examples/storage_migration_probe.rs`
- Create: `scripts/storage-migration-visual-probe.mjs`
- Generate: `outputs/storage-migration-evidence/*`
- Create: `outputs/storage-migration-evidence/final-report.md`

**Interfaces:**
- The Rust example uses only public storage layout/migration APIs and an explicitly supplied test root.
- The CDP script attaches to the built Tauri EXE and records URL, screenshots, geometry and visible migration state.

- [ ] **Step 1: Implement the isolated filesystem probe**

The probe creates this fixture under its CLI argument, never under the real profile:

```text
legacy/AppData/history.sqlite
legacy/AppData/preferences.json
legacy/AppData/models/model.bin
legacy/AppData/logs/video-distiller.log
legacy/Markdown/note.md
portable/VedioNotesData/*
```

It runs the initial `AllLegacy` plan, records that execution cannot start before `consume_plan`, executes, simulates restart finalization, and writes `database-integrity.json`, `migration-events.json`, `layout-before.json`, `layout-pending.json`, and `layout-after.json`.

- [ ] **Step 2: Run three independent migrations plus legacy combination**

```powershell
& 'G:\Environments\rust\cargo\bin\cargo.exe' run --offline --jobs 1 --manifest-path src-tauri\Cargo.toml --example storage_migration_probe -- outputs\storage-migration-evidence\profile
```

Expected evidence:

- AppData, Markdown and Logs each move successfully after a fresh confirmation ID.
- Old source roots exist before restart finalization and are absent after it.
- SQLite integrity is `ok`; JSON and model hashes match.
- A forced target-health failure restores the old layout and keeps the old source.
- Progress JSON contains no complete paths or file names.

- [ ] **Step 3: Build the Release EXE with embedded frontend**

```powershell
npm run build
& 'G:\Environments\rust\cargo\bin\cargo.exe' build --release --offline --jobs 1 --manifest-path src-tauri\Cargo.toml
```

Expected: `src-tauri/target/release/VedioNotes.exe` gets a new timestamp and non-zero SHA-256.

- [ ] **Step 4: Run real WebView2 validation**

Launch the EXE with an isolated storage/registry test backend and WebView2 remote debugging. Use `scripts/storage-migration-visual-probe.mjs` to capture:

- setup-required at 1280×800;
- legacy confirmation before execute;
- copying progress with cancel enabled;
- verifying state without cancel;
- About three-directory cards at 1536, 1024 and 760 widths;
- restored normal workbench after successful restart.

For each capture record `getBoundingClientRect`, `scrollWidth - clientWidth`, active stage and URL. Expected URL is exactly `http://tauri.localhost/`; horizontal overflow is `0`.

- [ ] **Step 5: Inspect evidence manually**

Open every PNG with the local image viewer. Confirm paths wrap, buttons remain inside cards, confirmation text is readable, progress does not jump backwards, narrow layouts do not overlap, and no Edge localhost error page appears.

- [ ] **Step 6: Write the final report and hashes**

Report exact commands and outcomes, test counts, isolated root, migration IDs redacted to prefixes, SQLite result, source deletion/rollback evidence, screenshot paths, EXE path/time/size/SHA-256, and any unexecuted item with its reason. Do not claim manual Tauri verification unless the actual EXE probe ran.

- [ ] **Step 7: Final diff and commit decision**

```powershell
git -c safe.directory=D:/Project/notes diff --check
git -c safe.directory=D:/Project/notes status --short
```

If all task commits were safe, commit the probe/report source files with:

```powershell
git add src-tauri/examples/storage_migration_probe.rs scripts/storage-migration-visual-probe.mjs tests/static/storage-migration-contract.test.mjs tests/static/storage-migration-privacy.test.mjs
git diff --cached --name-only
git commit -m "test: verify portable storage migrations end to end"
```

Do not stage generated private fixture contents or the user’s real paths.
