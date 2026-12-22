//! Confirmed, transactional migration of VedioNotes storage roots.

use crate::domain::AppError;
use crate::storage_layout::{
    paths_are_distinct_and_non_nested, JournalStage, MigrationJournal, StorageLayout,
    StorageLayoutStore, StoragePaths,
};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const PLAN_TTL_MINUTES: i64 = 10;
const MIN_FREE_SPACE_RESERVE: u64 = 256 * 1024 * 1024;
const COPY_BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageCategory {
    AppData,
    Markdown,
    Logs,
    AllLegacy,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageMigrationRequest {
    pub category: StorageCategory,
    pub target_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationStage {
    Copying,
    Verifying,
    Switching,
    RestartRequired,
    DeletingSource,
    Complete,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartValidationOutcome {
    NoPendingMigration,
    Completed,
    RolledBack,
    DeletePending,
}

pub trait AvailableSpaceProbe: Send + Sync {
    fn available_bytes(&self, path: &Path) -> Result<u64, AppError>;
}

#[derive(Debug, Default)]
pub struct SystemAvailableSpaceProbe;

#[cfg(windows)]
impl AvailableSpaceProbe for SystemAvailableSpaceProbe {
    fn available_bytes(&self, path: &Path) -> Result<u64, AppError> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let existing = nearest_existing_ancestor(path).ok_or_else(space_probe_error)?;
        let wide: Vec<u16> = existing
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut available = 0_u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(space_probe_error());
        }
        Ok(available)
    }
}

#[cfg(not(windows))]
impl AvailableSpaceProbe for SystemAvailableSpaceProbe {
    fn available_bytes(&self, _path: &Path) -> Result<u64, AppError> {
        Ok(u64::MAX)
    }
}

#[derive(Debug, Clone)]
struct MigrationEntry {
    source: PathBuf,
    target: PathBuf,
    exclusions: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
struct PrivatePlan {
    public: StorageMigrationPlan,
    expires_at: DateTime<Utc>,
    entries: Vec<MigrationEntry>,
    previous_paths: StoragePaths,
    next_paths: StoragePaths,
    sources_to_delete: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveMigration {
    stage: MigrationStage,
}

pub struct StorageMigrationService {
    store: StorageLayoutStore,
    available_space: Arc<dyn AvailableSpaceProbe>,
    plans: Mutex<HashMap<String, PrivatePlan>>,
    active: Mutex<Option<ActiveMigration>>,
    cancel_requested: AtomicBool,
}

impl StorageMigrationService {
    pub fn new(
        store: StorageLayoutStore,
        available_space: Arc<dyn AvailableSpaceProbe>,
    ) -> Self {
        Self {
            store,
            available_space,
            plans: Mutex::new(HashMap::new()),
            active: Mutex::new(None),
            cancel_requested: AtomicBool::new(false),
        }
    }

    pub fn new_system(store: StorageLayoutStore) -> Self {
        Self::new(store, Arc::new(SystemAvailableSpaceProbe))
    }

    pub fn plan(
        &self,
        request: StorageMigrationRequest,
    ) -> Result<StorageMigrationPlan, AppError> {
        let layout = self.store.load()?.ok_or_else(storage_setup_required)?;
        if layout.pending_migration.is_some() {
            return Err(storage_busy());
        }
        let target = absolute_lexical(&request.target_dir)?;
        reject_system_root(&target)?;
        ensure_target_empty_or_absent(&target)?;

        let (entries, next_paths, sources_to_delete) =
            build_entries(&layout, request.category, &target)?;
        if !paths_are_distinct_and_non_nested(&next_paths) {
            return Err(storage_path_overlap());
        }
        for entry in &entries {
            reject_overlap(&entry.source, &entry.target)?;
            reject_reparse_ancestors(&entry.target)?;
        }

        let mut file_count = 0_u64;
        let mut total_bytes = 0_u64;
        for entry in &entries {
            let (count, bytes) = source_stats(&entry.source, &entry.exclusions)?;
            file_count = file_count.saturating_add(count);
            total_bytes = total_bytes.saturating_add(bytes);
        }
        let available_bytes = self.available_space.available_bytes(&target)?;
        let reserve = (total_bytes / 10).max(MIN_FREE_SPACE_RESERVE);
        if available_bytes < total_bytes.saturating_add(reserve) {
            return Err(storage_error(
                "STORAGE_INSUFFICIENT_SPACE",
                "目标磁盘空间不足。",
                "请释放空间或选择其他目录后重试。",
            ));
        }

        let migration_id = format!("migration-{}", uuid::Uuid::new_v4());
        let expires_at = Utc::now() + Duration::minutes(PLAN_TTL_MINUTES);
        let public = StorageMigrationPlan {
            migration_id: migration_id.clone(),
            category: request.category,
            source_display: display_sources(&entries),
            target_display: target.to_string_lossy().into_owned(),
            file_count,
            total_bytes,
            available_bytes,
            expires_at: expires_at.to_rfc3339(),
            layout_revision: layout.revision,
        };
        let private = PrivatePlan {
            public: public.clone(),
            expires_at,
            entries,
            previous_paths: layout.paths,
            next_paths,
            sources_to_delete,
        };
        self.plans.lock().unwrap().insert(migration_id, private);
        Ok(public)
    }

    pub fn consume_plan(&self, migration_id: &str, layout_revision: u64) -> Result<(), AppError> {
        self.take_plan(migration_id, layout_revision).map(|_| ())
    }

    pub fn execute<F>(&self, migration_id: &str, mut progress: F) -> Result<(), AppError>
    where
        F: FnMut(&StorageMigrationProgress),
    {
        {
            let mut active = self.active.lock().unwrap();
            if active.is_some() {
                return Err(storage_busy());
            }
            *active = Some(ActiveMigration {
                stage: MigrationStage::Copying,
            });
        }
        self.cancel_requested.store(false, Ordering::SeqCst);
        let result = self.execute_inner(migration_id, &mut progress);
        *self.active.lock().unwrap() = None;
        result
    }

    fn execute_inner<F>(&self, migration_id: &str, progress: &mut F) -> Result<(), AppError>
    where
        F: FnMut(&StorageMigrationProgress),
    {
        let layout = self.store.load()?.ok_or_else(storage_setup_required)?;
        let plan = self.take_plan(migration_id, layout.revision)?;
        let staging = staging_entries(&plan)?;
        let mut copied_files = 0_u64;
        let mut copied_bytes = 0_u64;
        let mut manifests = Vec::new();
        emit_progress(
            progress,
            &plan,
            MigrationStage::Copying,
            copied_files,
            copied_bytes,
            true,
        );

        let execution = (|| {
            for (entry, staged) in plan.entries.iter().zip(&staging) {
                fs::create_dir_all(staged).map_err(|_| storage_copy_failed())?;
                let files = collect_source_files(&entry.source, &entry.exclusions)?;
                for source_file in files {
                    check_cancelled(&self.cancel_requested)?;
                    let relative = source_file
                        .strip_prefix(&entry.source)
                        .map_err(|_| storage_copy_failed())?
                        .to_path_buf();
                    let target_file = staged.join(&relative);
                    if let Some(parent) = target_file.parent() {
                        fs::create_dir_all(parent).map_err(|_| storage_copy_failed())?;
                    }
                    let (size, hash) = copy_file_streaming(
                        &source_file,
                        &target_file,
                        &self.cancel_requested,
                    )?;
                    copied_files = copied_files.saturating_add(1);
                    copied_bytes = copied_bytes.saturating_add(size);
                    manifests.push(FileManifest {
                        staged: target_file,
                        size,
                        hash,
                    });
                    emit_progress(
                        progress,
                        &plan,
                        MigrationStage::Copying,
                        copied_files,
                        copied_bytes,
                        true,
                    );
                }
            }
            set_active_stage(&self.active, MigrationStage::Verifying);
            emit_progress(
                progress,
                &plan,
                MigrationStage::Verifying,
                copied_files,
                copied_bytes,
                false,
            );
            verify_manifests(&manifests)?;
            set_active_stage(&self.active, MigrationStage::Switching);
            emit_progress(
                progress,
                &plan,
                MigrationStage::Switching,
                copied_files,
                copied_bytes,
                false,
            );
            switch_staging_into_place(&plan, &staging)?;
            self.switch_layout(&plan)?;
            emit_progress(
                progress,
                &plan,
                MigrationStage::RestartRequired,
                copied_files,
                copied_bytes,
                false,
            );
            Ok(())
        })();

        if execution.is_err() && self.active_stage() != Some(MigrationStage::Switching) {
            cleanup_staging(&staging);
        }
        execution
    }

    pub fn cancel(&self) -> Result<(), AppError> {
        match self.active_stage() {
            Some(MigrationStage::Copying) => {
                self.cancel_requested.store(true, Ordering::SeqCst);
                Ok(())
            }
            Some(_) => Err(storage_error(
                "STORAGE_MIGRATION_NOT_CANCELLABLE",
                "当前迁移阶段不能取消。",
                "请等待验证和切换完成。",
            )),
            None => Err(storage_error(
                "STORAGE_MIGRATION_NOT_RUNNING",
                "当前没有正在执行的目录迁移。",
                "请先确认迁移计划。",
            )),
        }
    }

    pub fn active_stage(&self) -> Option<MigrationStage> {
        self.active.lock().unwrap().as_ref().map(|state| state.stage)
    }

    pub fn finalize_pending_migration(&self) -> Result<RestartValidationOutcome, AppError> {
        let mut layout = match self.store.load()? {
            Some(layout) => layout,
            None => return Ok(RestartValidationOutcome::NoPendingMigration),
        };
        let Some(mut journal) = layout.pending_migration.clone() else {
            return Ok(RestartValidationOutcome::NoPendingMigration);
        };

        if journal.stage == JournalStage::PendingRestart {
            if let Err(_health_error) = validate_target_health(&journal.next_paths) {
                layout.revision = layout.revision.saturating_add(1);
                layout.paths = journal.previous_paths;
                layout.pending_migration = None;
                self.store.save_atomic(&layout).map_err(|_| {
                    storage_error(
                        "STORAGE_ROLLBACK_FAILED",
                        "新目录验证失败，且无法恢复旧目录配置。",
                        "请不要删除任一目录，并联系支持。",
                    )
                })?;
                return Ok(RestartValidationOutcome::RolledBack);
            }
            journal.stage = JournalStage::DeletingSource;
            layout.pending_migration = Some(journal.clone());
            layout.revision = layout.revision.saturating_add(1);
            self.store.save_atomic(&layout)?;
        }

        for source in &journal.sources_to_delete {
            if let Err(_error) = remove_source(source, &journal.next_paths) {
                return Ok(RestartValidationOutcome::DeletePending);
            }
        }
        layout.pending_migration = None;
        layout.revision = layout.revision.saturating_add(1);
        self.store.save_atomic(&layout)?;
        Ok(RestartValidationOutcome::Completed)
    }

    fn take_plan(&self, migration_id: &str, revision: u64) -> Result<PrivatePlan, AppError> {
        let plan = self
            .plans
            .lock()
            .unwrap()
            .remove(migration_id)
            .ok_or_else(storage_plan_expired)?;
        if Utc::now() > plan.expires_at || plan.public.layout_revision != revision {
            return Err(storage_plan_expired());
        }
        Ok(plan)
    }

    fn switch_layout(&self, plan: &PrivatePlan) -> Result<(), AppError> {
        let current = self.store.load()?.ok_or_else(storage_setup_required)?;
        if current.revision != plan.public.layout_revision {
            return Err(storage_plan_expired());
        }
        let next = StorageLayout {
            schema_version: current.schema_version,
            revision: current.revision.saturating_add(1),
            paths: plan.next_paths.clone(),
            pending_migration: Some(MigrationJournal {
                migration_id: plan.public.migration_id.clone(),
                category: plan.public.category,
                previous_paths: plan.previous_paths.clone(),
                next_paths: plan.next_paths.clone(),
                sources_to_delete: plan.sources_to_delete.clone(),
                stage: JournalStage::PendingRestart,
                created_at: Utc::now().to_rfc3339(),
            }),
        };
        self.store.save_atomic(&next)
    }
}

#[derive(Debug)]
struct FileManifest {
    staged: PathBuf,
    size: u64,
    hash: [u8; 32],
}

fn build_entries(
    layout: &StorageLayout,
    category: StorageCategory,
    target: &Path,
) -> Result<(Vec<MigrationEntry>, StoragePaths, Vec<PathBuf>), AppError> {
    let mut next = layout.paths.clone();
    let mut entries = Vec::new();
    match category {
        StorageCategory::AppData => {
            if is_strict_descendant(&layout.paths.log_dir, &layout.paths.app_data_dir) {
                return Err(storage_error(
                    "STORAGE_PATH_OVERLAP",
                    "旧版日志目录位于应用数据目录内，不能单独迁移应用数据。",
                    "请先迁移日志目录，或使用完整旧版迁移。",
                ));
            }
            entries.push(MigrationEntry {
                source: layout.paths.app_data_dir.clone(),
                target: target.to_path_buf(),
                exclusions: Vec::new(),
            });
            next.app_data_dir = target.to_path_buf();
        }
        StorageCategory::Markdown => {
            entries.push(MigrationEntry {
                source: layout.paths.markdown_dir.clone(),
                target: target.to_path_buf(),
                exclusions: Vec::new(),
            });
            next.markdown_dir = target.to_path_buf();
        }
        StorageCategory::Logs => {
            entries.push(MigrationEntry {
                source: layout.paths.log_dir.clone(),
                target: target.to_path_buf(),
                exclusions: Vec::new(),
            });
            next.log_dir = target.to_path_buf();
        }
        StorageCategory::AllLegacy => {
            let targets = StoragePaths {
                app_data_dir: target.join("AppData"),
                markdown_dir: target.join("Markdown"),
                log_dir: target.join("Logs"),
            };
            entries.push(MigrationEntry {
                source: layout.paths.app_data_dir.clone(),
                target: targets.app_data_dir.clone(),
                exclusions: if is_strict_descendant(
                    &layout.paths.log_dir,
                    &layout.paths.app_data_dir,
                ) {
                    vec![layout.paths.log_dir.clone()]
                } else {
                    Vec::new()
                },
            });
            entries.push(MigrationEntry {
                source: layout.paths.markdown_dir.clone(),
                target: targets.markdown_dir.clone(),
                exclusions: Vec::new(),
            });
            entries.push(MigrationEntry {
                source: layout.paths.log_dir.clone(),
                target: targets.log_dir.clone(),
                exclusions: Vec::new(),
            });
            next = targets;
        }
    }
    let mut sources = entries
        .iter()
        .map(|entry| entry.source.clone())
        .collect::<Vec<_>>();
    sources.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    sources.dedup();
    Ok((entries, next, sources))
}

fn staging_entries(plan: &PrivatePlan) -> Result<Vec<PathBuf>, AppError> {
    plan.entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let parent = entry.target.parent().ok_or_else(storage_path_overlap)?;
            Ok(parent.join(format!(
                ".vedionotes-migrating-{}-{index}",
                plan.public.migration_id
            )))
        })
        .collect()
}

fn switch_staging_into_place(plan: &PrivatePlan, staging: &[PathBuf]) -> Result<(), AppError> {
    for (entry, staged) in plan.entries.iter().zip(staging) {
        if entry.target.exists() {
            ensure_target_empty_or_absent(&entry.target)?;
            fs::remove_dir(&entry.target).map_err(|_| storage_switch_failed())?;
        }
        fs::rename(staged, &entry.target).map_err(|_| storage_switch_failed())?;
    }
    Ok(())
}

fn cleanup_staging(staging: &[PathBuf]) {
    for path in staging {
        let _ = fs::remove_dir_all(path);
    }
}

fn copy_file_streaming(
    source: &Path,
    target: &Path,
    cancelled: &AtomicBool,
) -> Result<(u64, [u8; 32]), AppError> {
    reject_reparse_path(source)?;
    let mut input = File::open(source).map_err(|_| storage_copy_failed())?;
    let mut output = File::create(target).map_err(|_| storage_copy_failed())?;
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut size = 0_u64;
    let mut hash = Sha256::new();
    loop {
        check_cancelled(cancelled)?;
        let read = input.read(&mut buffer).map_err(|_| storage_copy_failed())?;
        if read == 0 {
            break;
        }
        output
            .write_all(&buffer[..read])
            .map_err(|_| storage_copy_failed())?;
        hash.update(&buffer[..read]);
        size = size.saturating_add(read as u64);
    }
    output.sync_all().map_err(|_| storage_copy_failed())?;
    Ok((size, hash.finalize().into()))
}

fn verify_manifests(manifests: &[FileManifest]) -> Result<(), AppError> {
    for manifest in manifests {
        let metadata = fs::metadata(&manifest.staged).map_err(|_| storage_verify_failed())?;
        if metadata.len() != manifest.size || hash_file(&manifest.staged)? != manifest.hash {
            return Err(storage_verify_failed());
        }
        match manifest
            .staged
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("json") => {
                let file = File::open(&manifest.staged).map_err(|_| storage_verify_failed())?;
                serde_json::from_reader::<_, serde_json::Value>(file)
                    .map_err(|_| storage_verify_failed())?;
            }
            Some("sqlite") | Some("db") => verify_sqlite(&manifest.staged)?,
            _ => {}
        }
    }
    Ok(())
}

fn verify_sqlite(path: &Path) -> Result<(), AppError> {
    let connection = rusqlite::Connection::open(path).map_err(|_| storage_verify_failed())?;
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| storage_verify_failed())?;
    if integrity != "ok" {
        return Err(storage_verify_failed());
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<[u8; 32], AppError> {
    let mut file = File::open(path).map_err(|_| storage_verify_failed())?;
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut hash = Sha256::new();
    loop {
        let read = file.read(&mut buffer).map_err(|_| storage_verify_failed())?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash.finalize().into())
}

fn validate_target_health(paths: &StoragePaths) -> Result<(), AppError> {
    if !paths.app_data_dir.is_dir() {
        return Err(storage_restart_validation_failed());
    }
    for name in ["preferences.json", "profiles.json"] {
        let path = paths.app_data_dir.join(name);
        if path.exists() {
            let file = File::open(path).map_err(|_| storage_restart_validation_failed())?;
            serde_json::from_reader::<_, serde_json::Value>(file)
                .map_err(|_| storage_restart_validation_failed())?;
        }
    }
    let database = paths.app_data_dir.join("history.sqlite");
    if database.exists() {
        verify_sqlite(&database).map_err(|_| storage_restart_validation_failed())?;
    }
    write_health_probe(&paths.markdown_dir)?;
    write_health_probe(&paths.log_dir)?;
    Ok(())
}

fn write_health_probe(root: &Path) -> Result<(), AppError> {
    fs::create_dir_all(root).map_err(|_| storage_restart_validation_failed())?;
    let probe = root.join(format!(".vedionotes-health-{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&probe, b"health").map_err(|_| storage_restart_validation_failed())?;
    let mut file = File::options()
        .append(true)
        .open(&probe)
        .map_err(|_| storage_restart_validation_failed())?;
    file.write_all(b"-ok")
        .map_err(|_| storage_restart_validation_failed())?;
    drop(file);
    fs::remove_file(probe).map_err(|_| storage_restart_validation_failed())
}

fn remove_source(source: &Path, next: &StoragePaths) -> Result<(), AppError> {
    if !source.exists() {
        return Ok(());
    }
    for target in [&next.app_data_dir, &next.markdown_dir, &next.log_dir] {
        reject_overlap(source, target)?;
    }
    reject_reparse_path(source)?;
    if source.is_dir() {
        fs::remove_dir_all(source).map_err(|_| storage_delete_pending())
    } else {
        fs::remove_file(source).map_err(|_| storage_delete_pending())
    }
}

fn source_stats(source: &Path, exclusions: &[PathBuf]) -> Result<(u64, u64), AppError> {
    let files = collect_source_files(source, exclusions)?;
    let mut bytes = 0_u64;
    for file in &files {
        bytes = bytes.saturating_add(
            fs::metadata(file)
                .map_err(|_| storage_copy_failed())?
                .len(),
        );
    }
    Ok((files.len() as u64, bytes))
}

fn collect_source_files(source: &Path, exclusions: &[PathBuf]) -> Result<Vec<PathBuf>, AppError> {
    if !source.exists() {
        return Ok(Vec::new());
    }
    reject_reparse_path(source)?;
    if source.is_file() {
        return Ok(vec![source.to_path_buf()]);
    }
    let mut files = Vec::new();
    let mut pending = vec![source.to_path_buf()];
    while let Some(directory) = pending.pop() {
        if exclusions.iter().any(|excluded| paths_equal(&directory, excluded)) {
            continue;
        }
        reject_reparse_path(&directory)?;
        for entry in fs::read_dir(&directory).map_err(|_| storage_copy_failed())? {
            let entry = entry.map_err(|_| storage_copy_failed())?;
            let path = entry.path();
            if exclusions.iter().any(|excluded| paths_equal(&path, excluded)) {
                continue;
            }
            reject_reparse_path(&path)?;
            if entry.file_type().map_err(|_| storage_copy_failed())?.is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn ensure_target_empty_or_absent(target: &Path) -> Result<(), AppError> {
    if !target.exists() {
        return Ok(());
    }
    reject_reparse_path(target)?;
    if !target.is_dir() {
        return Err(storage_target_not_empty());
    }
    let mut entries = fs::read_dir(target).map_err(|_| storage_target_not_empty())?;
    if entries.next().is_some() {
        return Err(storage_target_not_empty());
    }
    Ok(())
}

fn reject_overlap(left: &Path, right: &Path) -> Result<(), AppError> {
    let left = absolute_lexical(left)?;
    let right = absolute_lexical(right)?;
    if paths_equal(&left, &right)
        || is_strict_descendant(&left, &right)
        || is_strict_descendant(&right, &left)
    {
        return Err(storage_path_overlap());
    }
    Ok(())
}

fn reject_system_root(path: &Path) -> Result<(), AppError> {
    let normalized = absolute_lexical(path)?;
    if normalized.parent().is_none() {
        return Err(storage_path_overlap());
    }
    #[cfg(windows)]
    {
        let key = comparison_key(&normalized);
        for variable in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(system) = std::env::var_os(variable) {
                let system_key = comparison_key(Path::new(&system));
                if key == system_key || key.starts_with(&(system_key + "\\")) {
                    return Err(storage_path_overlap());
                }
            }
        }
    }
    Ok(())
}

fn reject_reparse_ancestors(path: &Path) -> Result<(), AppError> {
    let mut current = nearest_existing_ancestor(path);
    while let Some(existing) = current {
        reject_reparse_path(&existing)?;
        current = existing.parent().map(Path::to_path_buf);
    }
    Ok(())
}

fn reject_reparse_path(path: &Path) -> Result<(), AppError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| storage_copy_failed())?;
    if metadata.file_type().is_symlink() {
        return Err(storage_error(
            "STORAGE_REPARSE_POINT_REJECTED",
            "目录迁移不允许符号链接或重解析点。",
            "请选择普通本地目录后重试。",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(storage_error(
                "STORAGE_REPARSE_POINT_REJECTED",
                "目录迁移不允许符号链接或重解析点。",
                "请选择普通本地目录后重试。",
            ));
        }
    }
    Ok(())
}

fn nearest_existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut current = Some(path.to_path_buf());
    while let Some(candidate) = current {
        if candidate.exists() {
            return Some(candidate);
        }
        current = candidate.parent().map(Path::to_path_buf);
    }
    None
}

fn absolute_lexical(path: &Path) -> Result<PathBuf, AppError> {
    if path.as_os_str().is_empty() {
        return Err(storage_path_overlap());
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| storage_path_overlap())?
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    Ok(normalized)
}

#[cfg(windows)]
fn comparison_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

#[cfg(not(windows))]
fn comparison_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    comparison_key(left) == comparison_key(right)
}

fn is_strict_descendant(path: &Path, parent: &Path) -> bool {
    let path = comparison_key(path);
    let mut parent = comparison_key(parent);
    if !parent.ends_with(std::path::MAIN_SEPARATOR) {
        parent.push(std::path::MAIN_SEPARATOR);
    }
    path.starts_with(&parent)
}

fn display_sources(entries: &[MigrationEntry]) -> String {
    entries
        .iter()
        .map(|entry| entry.source.to_string_lossy())
        .collect::<Vec<_>>()
        .join("; ")
}

fn set_active_stage(active: &Mutex<Option<ActiveMigration>>, stage: MigrationStage) {
    if let Some(state) = active.lock().unwrap().as_mut() {
        state.stage = stage;
    }
}

fn emit_progress<F>(
    callback: &mut F,
    plan: &PrivatePlan,
    stage: MigrationStage,
    processed_files: u64,
    processed_bytes: u64,
    cancellable: bool,
) where
    F: FnMut(&StorageMigrationProgress),
{
    callback(&StorageMigrationProgress {
        migration_id: plan.public.migration_id.clone(),
        category: plan.public.category,
        stage,
        processed_files,
        total_files: plan.public.file_count,
        processed_bytes,
        total_bytes: plan.public.total_bytes,
        cancellable,
    });
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), AppError> {
    if cancelled.load(Ordering::SeqCst) {
        return Err(storage_error(
            "STORAGE_MIGRATION_CANCELLED",
            "目录迁移已取消。",
            "源目录保持不变，可稍后重新迁移。",
        ));
    }
    Ok(())
}

fn storage_error(code: &str, message: &str, recovery: &str) -> AppError {
    AppError::new(code, message, recovery)
}

fn storage_path_overlap() -> AppError {
    storage_error(
        "STORAGE_PATH_OVERLAP",
        "源目录和目标目录不能相同或互相包含。",
        "请选择独立的空目录。",
    )
}

fn storage_target_not_empty() -> AppError {
    storage_error(
        "STORAGE_TARGET_NOT_EMPTY",
        "目标目录不是空目录。",
        "请选择不存在或完全空白的目录。",
    )
}

fn storage_plan_expired() -> AppError {
    storage_error(
        "STORAGE_PLAN_EXPIRED",
        "迁移确认已过期或已使用。",
        "请重新选择目录并再次确认。",
    )
}

fn storage_busy() -> AppError {
    storage_error(
        "STORAGE_MIGRATION_BUSY",
        "当前有任务或目录迁移正在进行。",
        "请等待当前操作结束后重试。",
    )
}

fn storage_setup_required() -> AppError {
    storage_error(
        "STORAGE_SETUP_REQUIRED",
        "尚未完成数据存放位置设置。",
        "请先选择数据存放位置。",
    )
}

fn storage_copy_failed() -> AppError {
    storage_error(
        "STORAGE_COPY_FAILED",
        "复制数据时发生错误。",
        "源目录保持不变，请检查磁盘和权限后重试。",
    )
}

fn storage_verify_failed() -> AppError {
    storage_error(
        "STORAGE_VERIFY_FAILED",
        "复制后的数据校验失败。",
        "源目录保持不变，请检查磁盘后重试。",
    )
}

fn storage_switch_failed() -> AppError {
    storage_error(
        "STORAGE_SWITCH_FAILED",
        "无法切换到新的数据目录。",
        "源目录保持不变，请检查目标目录权限。",
    )
}

fn storage_restart_validation_failed() -> AppError {
    storage_error(
        "STORAGE_RESTART_VALIDATION_FAILED",
        "新目录在重启后验证失败。",
        "应用将恢复旧目录配置并保留源数据。",
    )
}

fn storage_delete_pending() -> AppError {
    storage_error(
        "STORAGE_SOURCE_DELETE_PENDING",
        "新目录已启用，但旧目录尚未删除完成。",
        "下次启动时将自动重试删除旧目录。",
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
fn space_probe_error() -> AppError {
    storage_error(
        "STORAGE_SPACE_PROBE_FAILED",
        "无法检查目标磁盘可用空间。",
        "请确认目标磁盘已连接且可访问。",
    )
}
