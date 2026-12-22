//! Authoritative persistent-storage layout and crash-safe manifest persistence.

use crate::domain::AppError;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

pub const STORAGE_LAYOUT_SCHEMA_VERSION: u32 = 1;
pub const STORAGE_MANIFEST_NAME: &str = "VedioNotes.paths.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePaths {
    pub app_data_dir: PathBuf,
    pub markdown_dir: PathBuf,
    pub log_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationJournal {
    pub migration_id: String,
    pub category: crate::storage_migration::StorageCategory,
    pub previous_paths: StoragePaths,
    pub next_paths: StoragePaths,
    pub sources_to_delete: Vec<PathBuf>,
    pub stage: JournalStage,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalStage {
    PendingRestart,
    DeletingSource,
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

pub trait LayoutFallbackBackend: Send + Sync {
    fn load(&self) -> Result<Option<Vec<u8>>, AppError>;
    fn save(&self, bytes: &[u8]) -> Result<(), AppError>;
}

#[cfg(windows)]
#[derive(Debug, Default)]
pub struct WindowsRegistryLayoutBackend;

#[cfg(windows)]
impl LayoutFallbackBackend for WindowsRegistryLayoutBackend {
    fn load(&self) -> Result<Option<Vec<u8>>, AppError> {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let current_user = RegKey::predef(HKEY_CURRENT_USER);
        let key = match current_user.open_subkey("Software\\VedioNotes") {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(locator_read_error()),
        };
        match key.get_raw_value("StorageLayoutV1") {
            Ok(value) => Ok(Some(value.bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(locator_read_error()),
        }
    }

    fn save(&self, bytes: &[u8]) -> Result<(), AppError> {
        use winreg::enums::{HKEY_CURRENT_USER, REG_BINARY};
        use winreg::{RegKey, RegValue};

        let current_user = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = current_user
            .create_subkey("Software\\VedioNotes")
            .map_err(|_| locator_write_error())?;
        key.set_raw_value(
            "StorageLayoutV1",
            &RegValue {
                bytes: bytes.to_vec(),
                vtype: REG_BINARY,
            },
        )
        .map_err(|_| locator_write_error())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBootstrapStatus {
    Ready,
    StorageSetupRequired,
    LegacyMigrationAvailable,
    Recovered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageBootstrapState {
    pub status: StorageBootstrapStatus,
    pub layout: Option<StorageLayout>,
    pub defaults: StoragePaths,
    pub legacy_migration_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageLayoutSnapshot {
    pub schema_version: u32,
    pub revision: u64,
    pub paths: StoragePaths,
    pub defaults: StoragePaths,
    pub status: StorageBootstrapStatus,
    pub legacy_migration_available: bool,
}

impl From<StorageBootstrapState> for StorageLayoutSnapshot {
    fn from(state: StorageBootstrapState) -> Self {
        let schema_version = state
            .layout
            .as_ref()
            .map(|layout| layout.schema_version)
            .unwrap_or(STORAGE_LAYOUT_SCHEMA_VERSION);
        let revision = state
            .layout
            .as_ref()
            .map(|layout| layout.revision)
            .unwrap_or(0);
        let paths = state
            .layout
            .as_ref()
            .map(|layout| layout.paths.clone())
            .unwrap_or_else(|| state.defaults.clone());
        Self {
            schema_version,
            revision,
            paths,
            defaults: state.defaults,
            status: state.status,
            legacy_migration_available: state.legacy_migration_available,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LegacyStorageProbe {
    pub app_data_dir: PathBuf,
    pub old_default_markdown_dir: PathBuf,
}

#[derive(Clone)]
pub struct StorageLayoutStore {
    manifest_path: PathBuf,
    executable_path: Option<PathBuf>,
    fallback: Option<Arc<dyn LayoutFallbackBackend>>,
    manifest_writable_override: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutLoadOrigin {
    Primary,
    Backup,
    Fallback,
}

impl StorageLayoutStore {
    pub fn from_executable(executable: &Path) -> Result<Self, AppError> {
        let parent = executable.parent().ok_or_else(|| {
            storage_error(
                "STORAGE_EXECUTABLE_PARENT_UNAVAILABLE",
                "无法确定程序所在目录。",
                "请重新安装或从有效目录启动 VedioNotes。",
            )
        })?;
        Ok(Self {
            manifest_path: parent.join(STORAGE_MANIFEST_NAME),
            executable_path: Some(executable.to_path_buf()),
            fallback: None,
            manifest_writable_override: None,
        })
    }

    pub fn from_manifest_path(manifest_path: PathBuf) -> Self {
        Self {
            manifest_path,
            executable_path: None,
            fallback: None,
            manifest_writable_override: None,
        }
    }

    pub fn with_fallback(mut self, fallback: Arc<dyn LayoutFallbackBackend>) -> Self {
        self.fallback = Some(fallback);
        self
    }

    pub fn with_manifest_writable_override(mut self, writable: bool) -> Self {
        self.manifest_writable_override = Some(writable);
        self
    }

    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    pub fn backup_path(&self) -> PathBuf {
        self.manifest_path.with_extension("json.bak")
    }

    fn temporary_path(&self) -> PathBuf {
        self.manifest_path.with_extension("json.tmp")
    }

    pub fn load(&self) -> Result<Option<StorageLayout>, AppError> {
        Ok(self.load_with_origin()?.map(|(layout, _)| layout))
    }

    fn load_with_origin(&self) -> Result<Option<(StorageLayout, LayoutLoadOrigin)>, AppError> {
        if !self.manifest_path.exists() {
            return match self.load_backup_if_present()? {
                Some(layout) => Ok(Some((layout, LayoutLoadOrigin::Backup))),
                None => Ok(self
                    .load_fallback()?
                    .map(|layout| (layout, LayoutLoadOrigin::Fallback))),
            };
        }

        match self.read_validated(&self.manifest_path) {
            Ok(layout) => Ok(Some((layout, LayoutLoadOrigin::Primary))),
            Err(primary_error) if primary_error.code == "STORAGE_LAYOUT_CORRUPT" => {
                match self.load_backup_if_present()? {
                    Some(layout) => Ok(Some((layout, LayoutLoadOrigin::Backup))),
                    None => match self.load_fallback()? {
                        Some(layout) => Ok(Some((layout, LayoutLoadOrigin::Fallback))),
                        None => Err(primary_error),
                    },
                }
            }
            Err(error) => Err(error),
        }
    }

    pub fn save_atomic(&self, layout: &StorageLayout) -> Result<(), AppError> {
        validate_layout(layout)?;
        let bytes = serde_json::to_vec_pretty(layout).map_err(|_| {
            storage_error(
                "STORAGE_LAYOUT_SERIALIZE_FAILED",
                "无法生成数据目录配置。",
                "请重试；若问题持续，请检查应用版本。",
            )
        })?;
        if !self.manifest_is_writable() {
            return self.save_fallback(&bytes);
        }
        match self.save_file_atomic(&bytes) {
            Ok(()) => Ok(()),
            Err(_error) if self.fallback.is_some() => self.save_fallback(&bytes),
            Err(error) => Err(error),
        }
    }

    pub fn resolve_bootstrap(
        &self,
        legacy_probe: &LegacyStorageProbe,
    ) -> Result<StorageBootstrapState, AppError> {
        let executable = self
            .executable_path
            .clone()
            .unwrap_or_else(|| self.manifest_path.with_file_name("VedioNotes.exe"));
        let defaults = default_storage_paths(&executable)?;
        if let Some((layout, origin)) = self.load_with_origin()? {
            let legacy = is_legacy_layout(&layout);
            return Ok(StorageBootstrapState {
                status: if legacy {
                    StorageBootstrapStatus::LegacyMigrationAvailable
                } else if origin == LayoutLoadOrigin::Backup {
                    StorageBootstrapStatus::Recovered
                } else {
                    StorageBootstrapStatus::Ready
                },
                layout: Some(layout),
                defaults,
                legacy_migration_available: legacy,
            });
        }
        if let Some(layout) = discover_legacy_layout(legacy_probe)? {
            if self.manifest_is_writable() || self.fallback.is_some() {
                self.save_atomic(&layout)?;
            }
            return Ok(StorageBootstrapState {
                status: StorageBootstrapStatus::LegacyMigrationAvailable,
                layout: Some(layout),
                defaults,
                legacy_migration_available: true,
            });
        }
        if !self.manifest_is_writable() {
            return Ok(StorageBootstrapState {
                status: StorageBootstrapStatus::StorageSetupRequired,
                layout: None,
                defaults,
                legacy_migration_available: false,
            });
        }
        let layout = StorageLayout {
            schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
            revision: 1,
            paths: defaults.clone(),
            pending_migration: None,
        };
        self.save_atomic(&layout)?;
        Ok(StorageBootstrapState {
            status: StorageBootstrapStatus::Ready,
            layout: Some(layout),
            defaults,
            legacy_migration_available: false,
        })
    }

    fn save_file_atomic(&self, bytes: &[u8]) -> Result<(), AppError> {
        let parent = self.manifest_path.parent().ok_or_else(|| {
            storage_error(
                "STORAGE_LAYOUT_WRITE_FAILED",
                "无法保存数据目录配置。",
                "请选择其他可写目录后重试。",
            )
        })?;
        fs::create_dir_all(parent).map_err(|_| {
            storage_error(
                "STORAGE_LAYOUT_WRITE_FAILED",
                "无法保存数据目录配置。",
                "请选择其他可写目录后重试。",
            )
        })?;

        let temporary = self.temporary_path();
        let mut file = File::create(&temporary).map_err(|_| layout_write_error())?;
        file.write_all(&bytes).map_err(|_| layout_write_error())?;
        file.sync_all().map_err(|_| layout_write_error())?;
        drop(file);

        let backup = self.backup_path();
        if self.manifest_path.exists() {
            if backup.exists() {
                fs::remove_file(&backup).map_err(|_| layout_write_error())?;
            }
            fs::rename(&self.manifest_path, &backup).map_err(|_| layout_write_error())?;
        }
        if let Err(_error) = fs::rename(&temporary, &self.manifest_path) {
            if backup.exists() && !self.manifest_path.exists() {
                let _ = fs::rename(&backup, &self.manifest_path);
            }
            let _ = fs::remove_file(&temporary);
            return Err(layout_write_error());
        }
        sync_directory(parent);
        Ok(())
    }

    fn manifest_is_writable(&self) -> bool {
        if let Some(writable) = self.manifest_writable_override {
            return writable;
        }
        let Some(parent) = self.manifest_path.parent() else {
            return false;
        };
        if !parent.exists() || !parent.is_dir() {
            return false;
        }
        let probe = parent.join(format!(".vedionotes-write-probe-{}.tmp", uuid::Uuid::new_v4()));
        match File::options().create_new(true).write(true).open(&probe) {
            Ok(file) => {
                drop(file);
                let _ = fs::remove_file(probe);
                true
            }
            Err(_) => false,
        }
    }

    fn load_fallback(&self) -> Result<Option<StorageLayout>, AppError> {
        let Some(fallback) = &self.fallback else {
            return Ok(None);
        };
        let Some(bytes) = fallback.load()? else {
            return Ok(None);
        };
        parse_layout_bytes(&bytes).map(Some)
    }

    fn save_fallback(&self, bytes: &[u8]) -> Result<(), AppError> {
        let fallback = self.fallback.as_ref().ok_or_else(layout_write_error)?;
        fallback.save(bytes)
    }

    fn load_backup_if_present(&self) -> Result<Option<StorageLayout>, AppError> {
        let backup = self.backup_path();
        if !backup.exists() {
            return Ok(None);
        }
        self.read_validated(&backup).map(Some)
    }

    fn read_validated(&self, path: &Path) -> Result<StorageLayout, AppError> {
        let bytes = fs::read(path).map_err(|_| {
            storage_error(
                "STORAGE_LAYOUT_READ_FAILED",
                "无法读取数据目录配置。",
                "请检查目录权限后重试。",
            )
        })?;
        parse_layout_bytes(&bytes)
    }
}

pub fn discover_legacy_layout(
    probe: &LegacyStorageProbe,
) -> Result<Option<StorageLayout>, AppError> {
    let app_data_present = directory_has_entries(&probe.app_data_dir)?;
    let preferences = probe.app_data_dir.join("preferences.json");
    let configured_markdown = read_legacy_markdown_dir(&preferences);
    let markdown_dir = configured_markdown
        .filter(|path| directory_has_entries(path).unwrap_or(false))
        .unwrap_or_else(|| probe.old_default_markdown_dir.clone());
    let markdown_present = directory_has_entries(&markdown_dir)?;
    if !app_data_present && !markdown_present {
        return Ok(None);
    }
    Ok(Some(StorageLayout {
        schema_version: STORAGE_LAYOUT_SCHEMA_VERSION,
        revision: 0,
        paths: StoragePaths {
            app_data_dir: probe.app_data_dir.clone(),
            markdown_dir,
            log_dir: probe.app_data_dir.join("logs"),
        },
        pending_migration: None,
    }))
}

fn parse_layout_bytes(bytes: &[u8]) -> Result<StorageLayout, AppError> {
    let layout: StorageLayout = serde_json::from_slice(bytes).map_err(|_| {
        storage_error(
            "STORAGE_LAYOUT_CORRUPT",
            "数据目录配置已损坏。",
            "应用将尝试使用上一次有效配置。",
        )
    })?;
    validate_layout(&layout)?;
    Ok(layout)
}

fn directory_has_entries(path: &Path) -> Result<bool, AppError> {
    if !path.exists() || !path.is_dir() {
        return Ok(false);
    }
    let mut entries = fs::read_dir(path).map_err(|_| {
        storage_error(
            "STORAGE_LEGACY_SCAN_FAILED",
            "无法检查旧版数据目录。",
            "请检查目录权限后重试。",
        )
    })?;
    Ok(entries.next().is_some())
}

fn read_legacy_markdown_dir(preferences_path: &Path) -> Option<PathBuf> {
    let bytes = fs::read(preferences_path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value
        .get("markdownOutputDir")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn default_storage_paths(executable: &Path) -> Result<StoragePaths, AppError> {
    let parent = executable.parent().ok_or_else(|| {
        storage_error(
            "STORAGE_EXECUTABLE_PARENT_UNAVAILABLE",
            "无法确定程序所在目录。",
            "请重新安装或从有效目录启动 VedioNotes。",
        )
    })?;
    let root = parent.join("VedioNotesData");
    Ok(StoragePaths {
        app_data_dir: root.join("AppData"),
        markdown_dir: root.join("Markdown"),
        log_dir: root.join("Logs"),
    })
}

pub fn paths_are_distinct_and_non_nested(paths: &StoragePaths) -> bool {
    let roots = [
        normalize_lexically(&paths.app_data_dir),
        normalize_lexically(&paths.markdown_dir),
        normalize_lexically(&paths.log_dir),
    ];
    if roots.iter().any(|path| path.as_os_str().is_empty() || !path.is_absolute()) {
        return false;
    }
    for left in 0..roots.len() {
        for right in (left + 1)..roots.len() {
            if paths_equal(&roots[left], &roots[right])
                || path_starts_with(&roots[left], &roots[right])
                || path_starts_with(&roots[right], &roots[left])
            {
                return false;
            }
        }
    }
    true
}

fn validate_layout(layout: &StorageLayout) -> Result<(), AppError> {
    if layout.schema_version != STORAGE_LAYOUT_SCHEMA_VERSION {
        return Err(storage_error(
            "STORAGE_LAYOUT_UNSUPPORTED_SCHEMA",
            "数据目录配置来自不受支持的版本。",
            "请升级 VedioNotes 后重试。",
        ));
    }
    if !paths_are_distinct_and_non_nested(&layout.paths) && !is_legacy_layout(layout) {
        return Err(storage_error(
            "STORAGE_LAYOUT_INVALID_PATHS",
            "三个数据目录必须是互不包含的绝对路径。",
            "请为应用数据、Markdown 和日志选择不同目录。",
        ));
    }
    Ok(())
}

fn is_legacy_layout(layout: &StorageLayout) -> bool {
    layout.revision == 0
        && layout.pending_migration.is_none()
        && path_starts_with(&layout.paths.log_dir, &layout.paths.app_data_dir)
        && !paths_equal(&layout.paths.app_data_dir, &layout.paths.markdown_dir)
        && !path_starts_with(&layout.paths.markdown_dir, &layout.paths.app_data_dir)
        && !path_starts_with(&layout.paths.app_data_dir, &layout.paths.markdown_dir)
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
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

fn path_starts_with(path: &Path, parent: &Path) -> bool {
    let path_key = comparison_key(path);
    let mut parent_key = comparison_key(parent);
    let separator = std::path::MAIN_SEPARATOR;
    if !parent_key.ends_with(separator) {
        parent_key.push(separator);
    }
    path_key.starts_with(&parent_key)
}

fn storage_error(code: &str, message: &str, recovery: &str) -> AppError {
    AppError::new(code, message, recovery)
}

fn layout_write_error() -> AppError {
    storage_error(
        "STORAGE_LAYOUT_WRITE_FAILED",
        "无法保存数据目录配置。",
        "请选择其他可写目录后重试。",
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
fn locator_read_error() -> AppError {
    storage_error(
        "STORAGE_LOCATOR_READ_FAILED",
        "无法读取备用数据目录配置。",
        "请检查当前 Windows 用户的注册表权限。",
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
fn locator_write_error() -> AppError {
    storage_error(
        "STORAGE_LOCATOR_WRITE_FAILED",
        "无法保存备用数据目录配置。",
        "请选择可写的程序目录或检查当前 Windows 用户权限。",
    )
}

#[cfg(windows)]
fn sync_directory(_path: &Path) {}

#[cfg(not(windows))]
fn sync_directory(path: &Path) {
    if let Ok(directory) = File::open(path) {
        let _ = directory.sync_all();
    }
}
