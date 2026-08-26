//! 偏好设置存储——读写 preferences.json（外观、导出、输出目录、日志级别等全局设置）.

use crate::domain::{default_sensevoice_languages, AppError, SenseVoiceLanguage, TranscriptionMode};
use crate::cuda_runtime::LocalComputeMode;
use crate::data_management::{AppearancePreferences, ExportPreferences, LogLevel};
use crate::note_styles::{
    builtin_note_style_defaults, normalize_builtin_id, normalize_selection, sort_note_styles,
    validate_note_styles, NoteStyleKind, NoteStylePrompt, NoteStylesState,
};
use crate::sensevoice_models::SenseVoiceModelId;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const PREFERENCES_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// AppPreferences
pub struct AppPreferences {
    #[serde(default = "legacy_schema_version")]
    pub schema_version: u32,
    pub markdown_output_dir: Option<String>,
    #[serde(default)]
    pub local_compute_mode: LocalComputeMode,
    #[serde(default)]
    pub transcription_mode: TranscriptionMode,
    #[serde(default)]
    pub sensevoice_model: SenseVoiceModelId,
    #[serde(default = "default_sensevoice_languages")]
    pub sensevoice_languages: Vec<SenseVoiceLanguage>,
    #[serde(default)]
    pub appearance: AppearancePreferences,
    #[serde(default)]
    pub export: ExportPreferences,
    #[serde(default)]
    pub log_level: LogLevel,
    #[serde(default)]
    pub note_styles: Vec<NoteStylePrompt>,
    #[serde(default)]
    pub selected_note_style_id: String,
    #[serde(default = "default_note_styles_revision")]
    pub note_styles_revision: u64,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            markdown_output_dir: None,
            local_compute_mode: LocalComputeMode::Auto,
            transcription_mode: TranscriptionMode::OnlineProfile,
            sensevoice_model: SenseVoiceModelId::Int8,
            sensevoice_languages: default_sensevoice_languages(),
            appearance: AppearancePreferences::default(),
            export: ExportPreferences::default(),
            log_level: LogLevel::Info,
            note_styles: builtin_note_style_defaults(),
            selected_note_style_id: "concise".into(),
            note_styles_revision: default_note_styles_revision(),
        }
    }
}

fn legacy_schema_version() -> u32 {
    1
}

fn default_note_styles_revision() -> u64 {
    1
}

/// PreferencesStore
pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    /// new
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// load
    pub fn load(&self) -> Result<AppPreferences, AppError> {
        if !self.path.exists() {
            return Ok(AppPreferences::default());
        }

        let primary = std::fs::read(&self.path).map_err(preferences_read_error)?;
        let mut preferences = match self.parse_and_migrate(&primary) {
            Ok(preferences) => preferences,
            Err(primary_error) if primary_error.code != "preferences_version_unsupported" => {
                let backup = self.backup_path();
                match std::fs::read(&backup)
                    .ok()
                    .and_then(|bytes| self.parse_and_migrate(&bytes).ok())
                {
                    Some(preferences) => preferences,
                    None => AppPreferences::default(),
                }
            }
            Err(error) => return Err(error),
        };
        normalize_preferences(&mut preferences)?;
        validate_custom_directory(preferences.markdown_output_dir.as_deref(), false)?;
        validate_sensevoice_languages(&preferences.sensevoice_languages)?;
        Ok(preferences)
    }

    fn parse_and_migrate(&self, bytes: &[u8]) -> Result<AppPreferences, AppError> {
        let mut value: Value = serde_json::from_slice(bytes).map_err(|_| preferences_corrupt())?;
        let schema_version = value
            .get("schemaVersion")
            .and_then(Value::as_u64)
            .unwrap_or(1) as u32;
        if schema_version > PREFERENCES_SCHEMA_VERSION {
            return Err(AppError::new(
                "preferences_version_unsupported",
                format!("不支持的偏好设置版本: {schema_version}"),
                "请使用支持该配置版本的应用打开。",
            ));
        }
        if let Some(object) = value.as_object_mut() {
            if object.get("noteStyles").is_some_and(|entry| !entry.is_array()) {
                object.remove("noteStyles");
            }
            if object
                .get("selectedNoteStyleId")
                .is_some_and(|entry| !entry.is_string())
            {
                object.remove("selectedNoteStyleId");
            }
            if object
                .get("noteStylesRevision")
                .is_some_and(|entry| !entry.is_u64())
            {
                object.remove("noteStylesRevision");
            }
        }
        let mut preferences: AppPreferences =
            serde_json::from_value(value).map_err(|_| preferences_corrupt())?;
        preferences.schema_version = PREFERENCES_SCHEMA_VERSION;
        normalize_preferences(&mut preferences)?;
        Ok(preferences)
    }

    /// save
    pub fn save(&self, preferences: &AppPreferences) -> Result<(), AppError> {
        if preferences.schema_version != PREFERENCES_SCHEMA_VERSION {
            return Err(AppError::new(
                "preferences_invalid",
                "偏好设置版本无效。",
                "请重置偏好设置后重试。",
            ));
        }
        let mut normalized = preferences.clone();
        normalize_preferences(&mut normalized)?;
        validate_custom_directory(normalized.markdown_output_dir.as_deref(), true)?;
        validate_sensevoice_languages(&normalized.sensevoice_languages)?;

        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(io_error)?;
        }
        let json = serde_json::to_vec_pretty(&normalized).map_err(|e| {
            AppError::new(
                "preferences_invalid",
                format!("无法序列化偏好设置: {e}"),
                "请重试。",
            )
        })?;
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        let mut temporary = tempfile::Builder::new()
            .prefix(".preferences-")
            .tempfile_in(parent)
            .map_err(io_error)?;
        temporary.write_all(&json).map_err(io_error)?;
        temporary.flush().map_err(io_error)?;
        temporary.as_file().sync_all().map_err(io_error)?;
        if self.path.exists() {
            let existing = std::fs::read(&self.path).map_err(io_error)?;
            if self.parse_and_migrate(&existing).is_ok() {
                std::fs::write(self.backup_path(), existing).map_err(io_error)?;
            }
        }
        temporary
            .persist(&self.path)
            .map_err(|error| io_error(error.error))?;
        Ok(())
    }

    pub fn note_styles_state(&self) -> Result<NoteStylesState, AppError> {
        let preferences = self.load()?;
        Ok(NoteStylesState {
            styles: preferences.note_styles,
            selected_note_style_id: preferences.selected_note_style_id,
            revision: preferences.note_styles_revision,
        })
    }

    fn backup_path(&self) -> PathBuf {
        let mut name = self.path.as_os_str().to_os_string();
        name.push(".bak");
        PathBuf::from(name)
    }
}

fn normalize_preferences(preferences: &mut AppPreferences) -> Result<(), AppError> {
    preferences.schema_version = PREFERENCES_SCHEMA_VERSION;
    preferences.note_styles_revision = preferences.note_styles_revision.max(1);

    let mut seen = HashSet::new();
    let mut migrated = Vec::new();
    for mut style in std::mem::take(&mut preferences.note_styles) {
        if style.kind == NoteStyleKind::Builtin {
            let Some(canonical) = normalize_builtin_id(&style.id) else {
                continue;
            };
            style.id = canonical.into();
        }
        style.name = style.name.trim().to_string();
        style.description = style.description.trim().to_string();
        style.prompt = style.prompt.trim().replace("\r\n", "\n");
        if seen.insert(style.id.clone()) {
            migrated.push(style);
        }
    }
    for default in builtin_note_style_defaults() {
        if seen.insert(default.id.clone()) {
            migrated.push(default);
        }
    }
    if !migrated.iter().any(|style| style.enabled) {
        if let Some(first) = migrated.iter_mut().min_by_key(|style| style.order) {
            first.enabled = true;
        }
    }
    sort_note_styles(&mut migrated);
    validate_note_styles(&migrated)?;

    let selected = normalize_builtin_id(&preferences.selected_note_style_id)
        .unwrap_or(preferences.selected_note_style_id.as_str())
        .to_string();
    preferences.selected_note_style_id = normalize_selection(&migrated, &selected)?;
    preferences.note_styles = migrated;
    Ok(())
}

fn preferences_read_error(_: std::io::Error) -> AppError {
    AppError::new(
        "preferences_corrupt",
        "无法读取偏好设置。",
        "请检查偏好设置文件权限。",
    )
}

fn preferences_corrupt() -> AppError {
    AppError::new(
        "preferences_corrupt",
        "偏好设置文件格式无效。",
        "应用将尝试从安全备份恢复。",
    )
}

fn validate_sensevoice_languages(languages: &[SenseVoiceLanguage]) -> Result<(), AppError> {
    if languages.is_empty() {
        return Err(AppError::new(
            "sensevoice_languages_empty",
            "SenseVoice 至少需要一种识别语言。",
            "请至少选择一种识别语言。",
        ));
    }
    Ok(())
}

/// Resolve the legacy Markdown output location during pre-portable discovery only.
pub fn resolve_legacy_markdown_output_dir(preferences: &AppPreferences) -> Result<PathBuf, AppError> {
    let directory = match preferences.markdown_output_dir.as_deref() {
        Some(path) => PathBuf::from(path.trim()),
        None => dirs::video_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("video-distiller"),
    };
    ensure_directory(&directory)?;
    Ok(directory)
}

/// create task work dir
pub fn create_task_work_dir(temporary_media_root: &Path, task_id: &str) -> Result<PathBuf, AppError> {
    if task_id.is_empty()
        || !task_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(AppError::new(
            "invalid_task_id",
            "任务 ID 格式无效。",
            "请重新开始任务。",
        ));
    }
    let directory = temporary_media_root.join(task_id);
    if directory.exists() {
        return Err(AppError::new(
            "task_workspace_exists",
            "任务工作目录已存在。",
            "请重新开始任务以生成新的任务 ID。",
        ));
    }
    ensure_directory(&directory)?;
    Ok(directory)
}

fn validate_custom_directory(path: Option<&str>, create: bool) -> Result<(), AppError> {
    let Some(path) = path else {
        return Ok(());
    };
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(invalid_output_directory("保存目录不能为空。"));
    }
    let directory = Path::new(trimmed);
    if directory.exists() && !directory.is_dir() {
        return Err(invalid_output_directory("保存位置不是文件夹。"));
    }
    if create {
        ensure_directory(directory)?;
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(path).map_err(|e| {
        AppError::new(
            "invalid_output_directory",
            format!("无法创建保存目录: {e}"),
            "请选择可写入的文件夹。",
        )
    })?;
    if !path.is_dir() {
        return Err(invalid_output_directory("保存位置不是文件夹。"));
    }
    Ok(())
}

fn invalid_output_directory(message: &str) -> AppError {
    AppError::new("invalid_output_directory", message, "请选择有效的文件夹。")
}

fn io_error(error: std::io::Error) -> AppError {
    AppError::new(
        "preferences_io_error",
        format!("偏好设置写入失败: {error}"),
        "请检查磁盘空间和文件夹权限。",
    )
}
