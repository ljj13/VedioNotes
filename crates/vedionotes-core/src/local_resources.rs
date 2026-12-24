//! Local Resource Reference & Management + Decoupled Transcription Engine Registry.
//!
//! Safety guarantees:
//! - External resources (`ExternalFile`, `ExternalEngine`, `ExternalHttp`) store ONLY paths/URLs
//!   and lightweight metadata in `<app_data_dir>/local_resources.json`.
//! - Referencing, dereferencing, relocating, or clearing app caches NEVER copies, moves,
//!   overwrites, modifies, or deletes user-owned external files.
//! - Scoped discovery (`scan_local_resources`) inspects ONLY `PATH`, common install dirs,
//!   Hugging Face cache, Whisper cache, and explicit user-specified directories. It performs
//!   NO full-disk scan and NEVER executes unknown binaries during detection.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::domain::AppError;

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Origin of a local resource or runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceOrigin {
    /// Downloaded and managed inside VedioNotes' own app data directory.
    Managed,
    /// User-referenced local model file or directory (read-only reference).
    ExternalFile,
    /// User-referenced local executable, Python environment, or CUDA runtime.
    ExternalEngine,
    /// Already-running local HTTP inference service (e.g. whisper.cpp server, Faster-Whisper server).
    ExternalHttp,
}

impl ResourceOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Managed => "应用托管",
            Self::ExternalFile => "引用本地文件",
            Self::ExternalEngine => "引用本地引擎",
            Self::ExternalHttp => "本地 HTTP 服务",
        }
    }
}

/// Kind of managed or referenced local resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    WhisperCppCli,
    WhisperCppModel,
    OpenAiWhisperPython,
    OpenAiWhisperModel,
    FasterWhisperPython,
    FasterWhisperModel,
    SenseVoiceRuntime,
    SenseVoiceModel,
    SenseVoiceTokens,
    Ffmpeg,
    YtDlp,
    CudaRuntime,
    LocalHttpService,
}

impl ResourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WhisperCppCli => "whisper.cpp 程序",
            Self::WhisperCppModel => "whisper.cpp GGML 模型",
            Self::OpenAiWhisperPython => "OpenAI Whisper Python 环境",
            Self::OpenAiWhisperModel => "OpenAI Whisper .pt 模型",
            Self::FasterWhisperPython => "faster-whisper Python 环境",
            Self::FasterWhisperModel => "faster-whisper CTranslate2 模型",
            Self::SenseVoiceRuntime => "SenseVoice 运行时 (sherpa-onnx)",
            Self::SenseVoiceModel => "SenseVoice ONNX 模型",
            Self::SenseVoiceTokens => "SenseVoice tokens.txt",
            Self::Ffmpeg => "FFmpeg 媒体工具",
            Self::YtDlp => "yt-dlp 下载工具",
            Self::CudaRuntime => "CUDA 运行环境",
            Self::LocalHttpService => "本地 HTTP 转写服务",
        }
    }

    pub fn sidecar_key(self) -> Option<&'static str> {
        match self {
            Self::Ffmpeg => Some("ffmpeg"),
            Self::YtDlp => Some("yt-dlp"),
            Self::WhisperCppCli => Some("whisper-cli"),
            _ => None,
        }
    }

    /// True if this resource is an executable tool that users can optionally place on `PATH`.
    /// Model weights, tokens, CUDA directories, and HTTP endpoints do NOT use `PATH`.
    pub fn is_executable_in_path(self) -> bool {
        matches!(
            self,
            Self::WhisperCppCli
                | Self::OpenAiWhisperPython
                | Self::FasterWhisperPython
                | Self::SenseVoiceRuntime
                | Self::Ffmpeg
                | Self::YtDlp
        )
    }

    /// Semantic label for verifying this component.
    pub fn verify_action_label(self) -> &'static str {
        match self {
            Self::WhisperCppCli
            | Self::WhisperCppModel
            | Self::OpenAiWhisperModel
            | Self::FasterWhisperModel
            | Self::SenseVoiceRuntime
            | Self::SenseVoiceModel
            | Self::LocalHttpService => "测试转写",
            _ => "测试可用性",
        }
    }

    /// Icon key used across settings UI components.
    pub fn icon_key(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::YtDlp => "yt-dlp",
            Self::OpenAiWhisperPython | Self::FasterWhisperPython => "python",
            Self::WhisperCppCli | Self::WhisperCppModel => "whisper_cpp",
            Self::OpenAiWhisperModel => "openai_whisper",
            Self::FasterWhisperModel => "faster_whisper",
            Self::SenseVoiceRuntime | Self::SenseVoiceModel | Self::SenseVoiceTokens => "sensevoice",
            Self::CudaRuntime => "cuda",
            Self::LocalHttpService => "http",
        }
    }
}

/// On-disk model or runtime format used for strict compatibility guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceFormat {
    Ggml,
    PyTorchPt,
    CTranslate2,
    Onnx,
    Tokens,
    Executable,
    PythonEnv,
    CudaLib,
    HttpEndpoint,
    Unknown,
}

impl ResourceFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ggml => "GGML (.bin)",
            Self::PyTorchPt => "PyTorch (.pt)",
            Self::CTranslate2 => "CTranslate2 目录",
            Self::Onnx => "ONNX (.onnx)",
            Self::Tokens => "Tokens (.txt)",
            Self::Executable => "可执行程序",
            Self::PythonEnv => "Python 环境",
            Self::CudaLib => "CUDA 动态库",
            Self::HttpEndpoint => "HTTP 服务",
            Self::Unknown => "未知格式",
        }
    }
}

/// Health status of a referenced resource.
///
/// File existence ONLY sets `Detected`; actual invocation/validation sets `Valid` ("已验证").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    /// File/dir exists and format matches, NOT yet verified by execution or header check.
    Detected,
    /// Passed real invocation or integrity verification.
    Valid,
    /// Referenced path no longer exists on disk.
    Missing,
    /// Incompatible format, WindowsApps stub, broken launcher, or verification failed.
    Invalid,
    /// HTTP endpoint or resource awaiting check.
    Unchecked,
}

impl ResourceStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Detected => "已检测",
            Self::Valid => "已验证",
            Self::Missing => "路径失效",
            Self::Invalid => "不可用",
            Self::Unchecked => "待验证",
        }
    }

    pub fn is_usable_candidate(self) -> bool {
        !matches!(self, Self::Missing | Self::Invalid)
    }
}

/// A persisted local resource reference (external paths are strictly read-only references).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalResourceEntry {
    pub id: String,
    pub name: String,
    pub kind: ResourceKind,
    pub origin: ResourceOrigin,
    pub format: ResourceFormat,
    /// Absolute filesystem path or HTTP endpoint URL (when `origin == ExternalHttp`).
    pub path: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub hardware_support: String,
    #[serde(default)]
    pub active: bool,
    pub status: ResourceStatus,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub added_at_epoch_secs: u64,
    #[serde(default)]
    pub last_checked_epoch_secs: u64,
    #[serde(default)]
    pub verified_at_epoch_secs: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub is_launcher_stub: bool,
}

/// A candidate resource discovered during scoped local scanning (not yet referenced).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredResourceCandidate {
    pub name: String,
    pub kind: ResourceKind,
    pub origin: ResourceOrigin,
    pub format: ResourceFormat,
    pub path: String,
    #[serde(default)]
    pub canonical_key: String,
    pub version: Option<String>,
    pub size_bytes: Option<u64>,
    pub hardware_support: String,
    pub compatible: bool,
    pub compatibility_note: String,
    pub source_label: String,
    #[serde(default)]
    pub is_launcher_stub: bool,
}

/// Persistent manifest (`<app_data_dir>/local_resources.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalResourceStore {
    pub schema_version: u32,
    #[serde(default)]
    pub resources: Vec<LocalResourceEntry>,
    #[serde(default)]
    pub custom_scan_dirs: Vec<String>,
}

impl Default for LocalResourceStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            resources: Vec::new(),
            custom_scan_dirs: Vec::new(),
        }
    }
}

impl LocalResourceStore {
    pub fn path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("local_resources.json")
    }

    pub fn load(app_data_dir: &Path) -> Self {
        Self::try_load(app_data_dir).unwrap_or_default()
    }

    /// Only a missing file means an empty store. Never overwrite unreadable data.
    pub fn try_load(app_data_dir: &Path) -> Result<Self, AppError> {
        let bytes = match std::fs::read(Self::path(app_data_dir)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(AppError::new(
                    "local_resources_io_error",
                    format!("无法读取本地资源清单：{e}"),
                    "请检查目录权限。",
                ))
            }
        };
        let mut store: Self = serde_json::from_slice(&bytes).map_err(|e| {
            AppError::new(
                "local_resources_parse_error",
                format!("本地资源清单格式错误：{e}"),
                "请从备份恢复 local_resources.json。",
            )
        })?;
        if store.schema_version != 1 {
            return Err(AppError::new(
                "local_resources_schema_error",
                "本地资源清单版本不受支持。",
                "请使用兼容的应用版本。",
            ));
        }
        // Legacy IDs used seconds and list length. Repair collisions consistently
        // across reloads until the next explicit save persists the new IDs.
        let mut seen = std::collections::BTreeSet::new();
        for entry in &mut store.resources {
            while !seen.insert(entry.id.clone()) {
                entry.id.push_str("-dup");
            }
        }
        Ok(store)
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), AppError> {
        let p = Self::path(app_data_dir);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::new(
                    "local_resources_io_error",
                    format!("无法创建配置目录：{e}"),
                    "请检查目录权限与磁盘空间。",
                )
            })?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| {
            AppError::new(
                "local_resources_io_error",
                format!("无法序列化本地资源清单：{e}"),
                "请重试。",
            )
        })?;
        let parent = p.parent().unwrap_or_else(|| Path::new("."));
        let mut tmp = tempfile::Builder::new()
            .prefix(".vn-local-res-")
            .tempfile_in(parent)
            .map_err(|e| {
                AppError::new(
                    "local_resources_io_error",
                    format!("无法写入临时资源清单：{e}"),
                    "请检查目录权限与磁盘空间。",
                )
            })?;
        tmp.write_all(&bytes).map_err(|e| {
            AppError::new(
                "local_resources_io_error",
                format!("写入本地资源清单失败：{e}"),
                "请检查磁盘空间。",
            )
        })?;
        tmp.flush().map_err(|e| {
            AppError::new(
                "local_resources_io_error",
                format!("刷新本地资源清单失败：{e}"),
                "请重试。",
            )
        })?;
        let _ = tmp.as_file().sync_all();
        tmp.persist(&p).map_err(|e| {
            AppError::new(
                "local_resources_io_error",
                format!("保存本地资源清单失败：{}", e.error),
                "请检查文件权限后重试。",
            )
        })?;
        self.sync_global_overrides();
        Ok(())
    }

    /// Check whether an equivalent resource (same kind + canonical path or file identity) is already referenced.
    pub fn contains_equivalent(&self, kind: ResourceKind, raw_path: &str) -> bool {
        self.equivalent_index(kind, raw_path).is_some()
    }

    fn equivalent_index(&self, kind: ResourceKind, raw_path: &str) -> Option<usize> {
        let is_http = kind == ResourceKind::LocalHttpService
            || raw_path.trim().starts_with("http://")
            || raw_path.trim().starts_with("https://");
        let target_key = canonical_resource_key(raw_path, is_http);
        let target_id = if is_http {
            None
        } else {
            file_identity(Path::new(raw_path.trim()))
        };
        self.resources.iter().position(|r| {
            if r.kind != kind {
                return false;
            }
            if canonical_resource_key(&r.path, r.origin == ResourceOrigin::ExternalHttp) == target_key {
                return true;
            }
            if let (Some(tid), Some(rid)) = (&target_id, file_identity(Path::new(&r.path))) {
                return tid == &rid;
            }
            false
        })
    }

    /// Add a reference to an external file, engine, or HTTP service (NEVER copies/moves/modifies it).
    /// Returns `(entry, changed)` so callers can skip redundant writes on duplicate adds.
    pub fn add_reference_dedup(
        &mut self,
        name: Option<String>,
        kind: ResourceKind,
        origin: ResourceOrigin,
        raw_path: &str,
        note: Option<String>,
        set_active: bool,
    ) -> Result<(LocalResourceEntry, bool), AppError> {
        let trimmed = raw_path.trim().trim_matches('"');
        if trimmed.is_empty() {
            return Err(AppError::new(
                "local_resource_empty_path",
                "路径或服务地址不能为空。",
                "请选择文件、目录或输入有效的 HTTP 地址。",
            ));
        }

        if matches!(kind, ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython)
            && is_windows_apps_python_stub(trimmed)
        {
            return Err(AppError::new(
                "local_resource_python_stub",
                "该路径是 Microsoft Store (WindowsApps) 的占位程序，并非真实 Python 环境。",
                "请选择实际安装的 python.exe、虚拟环境 (.venv/Scripts/python.exe) 或 uv 管理的 Python。",
            ));
        }

        let (format, status, size_bytes, hw) = inspect_resource_path(kind, origin, trimmed);
        if status == ResourceStatus::Invalid {
            return Err(AppError::new(
                "local_resource_invalid",
                format!("所选资源与「{}」不兼容。", kind.label_zh()),
                format!(
                    "预期格式：{}，当前识别：{}。",
                    expected_format_label(kind),
                    format.label_zh()
                ),
            ));
        }

        if let Some(pos) = self.equivalent_index(kind, trimmed) {
            let mut changed = false;
            let already_active = self.resources[pos].active;
            if set_active && !already_active {
                let id = self.resources[pos].id.clone();
                let k = self.resources[pos].kind;
                for r in &mut self.resources {
                    if r.kind == k {
                        r.active = r.id == id;
                    }
                }
                changed = true;
            }
            if let Some(n) = note {
                if self.resources[pos].note.as_deref() != Some(n.as_str()) {
                    self.resources[pos].note = Some(n);
                    changed = true;
                }
            }
            return Ok((self.resources[pos].clone(), changed));
        }

        let now = now_epoch_secs();
        let display_name = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| derive_display_name(kind, trimmed));
        let is_stub = kind == ResourceKind::YtDlp && is_suspicious_yt_dlp_launcher(Path::new(trimmed), size_bytes);
        let id = format!("res-{}-{}", kind_slug(kind), uuid::Uuid::new_v4());
        if set_active {
            for r in &mut self.resources {
                if r.kind == kind {
                    r.active = false;
                }
            }
        }
        let default_note = note.or_else(|| {
            if is_stub {
                Some("检测到小型 yt-dlp 启动器（可能是 uv/pip 包装脚本），请点击「测试可用性」验证可运行。".into())
            } else if matches!(kind, ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython) {
                Some(classify_python_env(Path::new(trimmed)).into())
            } else {
                None
            }
        });
        let entry = LocalResourceEntry {
            id,
            name: display_name,
            kind,
            origin,
            format,
            path: trimmed.to_string(),
            version: None,
            size_bytes,
            hardware_support: hw,
            active: set_active || !self.resources.iter().any(|r| r.kind == kind && r.active),
            status,
            note: default_note,
            added_at_epoch_secs: now,
            last_checked_epoch_secs: now,
            verified_at_epoch_secs: None,
            last_error: None,
            is_launcher_stub: is_stub,
        };
        self.resources.push(entry.clone());
        Ok((entry, true))
    }

    /// Add a reference to an external file, engine, or HTTP service (NEVER copies/moves/modifies it).
    pub fn add_reference(
        &mut self,
        name: Option<String>,
        kind: ResourceKind,
        origin: ResourceOrigin,
        raw_path: &str,
        note: Option<String>,
        set_active: bool,
    ) -> Result<LocalResourceEntry, AppError> {
        self.add_reference_dedup(name, kind, origin, raw_path, note, set_active)
            .map(|(entry, _)| entry)
    }

    /// Dereference a resource entry ONLY — NEVER deletes or touches the underlying file!
    pub fn remove_reference(&mut self, id: &str) -> Option<LocalResourceEntry> {
        let idx = self.resources.iter().position(|r| r.id == id)?;
        let removed = self.resources.remove(idx);
        if removed.active {
            if let Some(next) = self
                .resources
                .iter_mut()
                .find(|r| r.kind == removed.kind && r.status.is_usable_candidate())
            {
                next.active = true;
            }
        }
        Some(removed)
    }

    /// Mark a resource as the active selection for its `ResourceKind`.
    pub fn set_active(&mut self, id: &str) -> Result<(), AppError> {
        let target_kind = self
            .resources
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.kind)
            .ok_or_else(|| {
                AppError::new(
                    "local_resource_not_found",
                    "未找到指定的本地资源引用。",
                    "请刷新资源列表后重试。",
                )
            })?;
        for r in &mut self.resources {
            if r.kind == target_kind {
                r.active = r.id == id;
            }
        }
        Ok(())
    }

    /// Relocate a moved/broken reference to a new path without touching either file.
    pub fn relocate_reference(&mut self, id: &str, new_path: &str) -> Result<LocalResourceEntry, AppError> {
        let trimmed = new_path.trim().trim_matches('"');
        if trimmed.is_empty() {
            return Err(AppError::new(
                "local_resource_empty_path",
                "新路径不能为空。",
                "请选择或输入有效的新路径。",
            ));
        }
        let index = self.resources.iter().position(|r| r.id == id).ok_or_else(|| {
            AppError::new(
                "local_resource_not_found",
                "未找到需要修复的资源引用。",
                "请刷新列表。",
            )
        })?;
        let kind = self.resources[index].kind;
        if self
            .equivalent_index(kind, trimmed)
            .is_some_and(|other| other != index)
        {
            return Err(AppError::new(
                "local_resource_duplicate",
                "该路径已被同类资源引用。",
                "请直接使用已有引用或选择其他路径。",
            ));
        }
        let item = &mut self.resources[index];
        let (format, status, size_bytes, hw) = inspect_resource_path(item.kind, item.origin, trimmed);
        if status == ResourceStatus::Invalid {
            return Err(AppError::new(
                "local_resource_invalid",
                format!("新路径与「{}」不兼容。", item.kind.label_zh()),
                format!("预期格式：{}。", expected_format_label(item.kind)),
            ));
        }
        if item.name == derive_display_name(kind, &item.path) {
            item.name = derive_display_name(kind, trimmed);
        }
        item.version = None;
        item.path = trimmed.to_string();
        item.format = format;
        item.status = status;
        item.size_bytes = size_bytes;
        item.hardware_support = hw;
        item.verified_at_epoch_secs = None;
        item.last_error = None;
        item.is_launcher_stub =
            item.kind == ResourceKind::YtDlp && is_suspicious_yt_dlp_launcher(Path::new(trimmed), size_bytes);
        item.last_checked_epoch_secs = now_epoch_secs();
        Ok(item.clone())
    }

    /// Refresh filesystem existence & metadata of every registered resource (never executes binaries).
    /// Preserves `Valid` ("已验证") status only if the file still exists and its size hasn't changed.
    pub fn refresh_statuses(&mut self) -> usize {
        let now = now_epoch_secs();
        let mut broken = 0;
        for r in &mut self.resources {
            let (fmt, fs_st, sz, hw) = inspect_resource_path(r.kind, r.origin, &r.path);
            let keep_verified = r.status == ResourceStatus::Valid
                && r.verified_at_epoch_secs.is_some()
                && fs_st.is_usable_candidate()
                && r.size_bytes == sz;
            r.format = fmt;
            if !keep_verified {
                r.status = fs_st;
                r.verified_at_epoch_secs = None;
                r.version = None;
            }
            if sz.is_some() {
                r.size_bytes = sz;
            }
            if !hw.is_empty() {
                r.hardware_support = hw;
            }
            r.is_launcher_stub =
                r.kind == ResourceKind::YtDlp && is_suspicious_yt_dlp_launcher(Path::new(&r.path), r.size_bytes);
            r.last_checked_epoch_secs = now;
            if !r.status.is_usable_candidate() {
                broken += 1;
            }
        }
        broken
    }

    /// The UI can move or remove a reference while the probe is running.
    pub fn apply_probe_result(&mut self, path: &str, result: &ResourceVerifyResult) -> Result<(), AppError> {
        if !self.resources.iter().any(|r| r.id == result.id && r.path == path) {
            return Err(AppError::new(
                "local_resource_changed",
                "引用已更新或移除，已忽略旧路径的验证结果。",
                "请重新验证当前路径。",
            ));
        }
        let error = (!result.ok).then(|| result.message.clone());
        self.apply_verification(&result.id, result.ok, result.version.clone(), error);
        Ok(())
    }

    /// Apply a real verification outcome to an entry.
    pub fn apply_verification(&mut self, id: &str, ok: bool, version: Option<String>, error: Option<String>) {
        let now = now_epoch_secs();
        if let Some(r) = self.resources.iter_mut().find(|x| x.id == id) {
            r.last_checked_epoch_secs = now;
            if ok {
                r.status = ResourceStatus::Valid;
                r.verified_at_epoch_secs = Some(now);
                r.last_error = None;
                if version.is_some() {
                    r.version = version;
                }
            } else {
                r.status = if !Path::new(&r.path).exists() && r.origin != ResourceOrigin::ExternalHttp {
                    ResourceStatus::Missing
                } else {
                    ResourceStatus::Invalid
                };
                r.verified_at_epoch_secs = None;
                r.version = None;
                r.last_error = error;
            }
        }
    }

    /// Active valid or detected path for a given resource kind (prioritizes user's active override).
    pub fn active_path(&self, kind: ResourceKind) -> Option<PathBuf> {
        self.resources
            .iter()
            .find(|r| {
                r.kind == kind
                    && r.active
                    && r.status.is_usable_candidate()
                    && r.origin != ResourceOrigin::ExternalHttp
            })
            .map(|r| PathBuf::from(&r.path))
    }

    /// Sync active external sidecar binary overrides into the process-wide lookup table used by `resolve_sidecar_binary`.
    pub fn sync_global_overrides(&self) {
        let mut map = BTreeMap::new();
        for r in &self.resources {
            if !r.active || !r.status.is_usable_candidate() {
                continue;
            }
            if let Some(key) = r.kind.sidecar_key() {
                let p = PathBuf::from(&r.path);
                if p.is_file() {
                    map.insert(key.to_string(), p);
                }
            }
        }
        if let Ok(mut guard) = active_override_map().write() {
            *guard = map;
        }
    }
}

fn active_override_map() -> &'static RwLock<BTreeMap<String, PathBuf>> {
    static MAP: OnceLock<RwLock<BTreeMap<String, PathBuf>>> = OnceLock::new();
    MAP.get_or_init(|| RwLock::new(BTreeMap::new()))
}

/// Look up an active user-referenced sidecar override (`ffmpeg`, `yt-dlp`, `whisper-cli`).
pub fn resolve_active_sidecar_override(base_name: &str) -> Option<PathBuf> {
    let guard = active_override_map().read().ok()?;
    let p = guard.get(base_name)?;
    p.is_file().then(|| p.clone())
}

fn kind_slug(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::WhisperCppCli => "whisper-cli",
        ResourceKind::WhisperCppModel => "ggml",
        ResourceKind::OpenAiWhisperPython => "oai-py",
        ResourceKind::OpenAiWhisperModel => "oai-pt",
        ResourceKind::FasterWhisperPython => "fw-py",
        ResourceKind::FasterWhisperModel => "fw-ct2",
        ResourceKind::SenseVoiceRuntime => "sv-rt",
        ResourceKind::SenseVoiceModel => "sv-onnx",
        ResourceKind::SenseVoiceTokens => "sv-tok",
        ResourceKind::Ffmpeg => "ffmpeg",
        ResourceKind::YtDlp => "ytdlp",
        ResourceKind::CudaRuntime => "cuda",
        ResourceKind::LocalHttpService => "http",
    }
}

fn expected_format_label(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::WhisperCppModel => ".bin (GGML)",
        ResourceKind::OpenAiWhisperModel => ".pt (PyTorch)",
        ResourceKind::FasterWhisperModel => "包含 model.bin 与 config.json 的 CTranslate2 目录",
        ResourceKind::SenseVoiceModel => ".onnx (ONNX)",
        ResourceKind::SenseVoiceTokens => "tokens.txt",
        ResourceKind::WhisperCppCli
        | ResourceKind::SenseVoiceRuntime
        | ResourceKind::Ffmpeg
        | ResourceKind::YtDlp => "可执行程序",
        ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython => "Python 可执行文件",
        ResourceKind::CudaRuntime => "CUDA 库目录或动态库",
        ResourceKind::LocalHttpService => "http:// 或 https:// 本地推理端点",
    }
}

fn derive_display_name(kind: ResourceKind, path: &str) -> String {
    if kind == ResourceKind::LocalHttpService {
        return format!("本地 HTTP ({path})");
    }
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| kind.label_zh().to_string())
}

/// Canonical deduplication key handling Windows case-insensitivity, extended-length `\\?\` prefix,
/// symlinks, relative segments, and HTTP URL trailing slashes.
pub fn canonical_resource_key(raw: &str, is_http: bool) -> String {
    let trimmed = raw.trim().trim_matches('"');
    if is_http {
        return url::Url::parse(trimmed)
            .map(|mut url| {
                // Hosts are case-insensitive, paths and query values are not.
                if url.path().ends_with('/') {
                    let path = url.path().trim_end_matches('/').to_owned();
                    url.set_path(&path);
                }
                url.to_string()
            })
            .unwrap_or_else(|_| trimmed.to_owned());
    }
    let p = Path::new(trimmed);
    let resolved = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut s = resolved.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    // Normalize separators for consistent cross-alias dedup.
    if cfg!(windows) || s.contains('\\') {
        s = s.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    } else {
        s = s.trim_end_matches('/').to_string();
    }
    s
}

/// Platform file identity (Unix `dev:ino`), allowing detection of hardlinks/symlinks pointing to the same binary.
#[cfg(unix)]
pub fn file_identity(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(format!("{}:{}", meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
pub fn file_identity(_path: &Path) -> Option<String> {
    None
}

/// Detect Microsoft Store / WindowsApps zero-size or alias Python stub executables that open the Store instead of running Python.
pub fn is_windows_apps_python_stub(raw_path: &str) -> bool {
    let norm = raw_path.replace('/', "\\").to_ascii_lowercase();
    if !norm.contains("\\microsoft\\windowsapps\\") {
        return false;
    }
    let fname = norm.rsplit('\\').next().unwrap_or("");
    fname.starts_with("python")
}

/// Classify a Python executable's environment origin without executing it.
pub fn classify_python_env(path: &Path) -> &'static str {
    let norm = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if let Some(bin_dir) = path.parent() {
        if let Some(env_root) = bin_dir.parent() {
            if env_root.join("pyvenv.cfg").is_file() {
                if norm.contains("/uv/") || norm.contains("/.venv") {
                    return "uv / venv 虚拟环境";
                }
                return "Python 虚拟环境 (venv)";
            }
        }
    }
    if norm.contains("/uv/python") || norm.contains("/.local/share/uv/") || norm.contains("/appdata/roaming/uv/") {
        return "uv 托管 Python";
    }
    if norm.contains("conda") || norm.contains("miniconda") || norm.contains("anaconda") {
        return "Conda Python 环境";
    }
    "系统 Python 环境"
}

/// Flag small (`<= 100 KB`) `yt-dlp` files (such as legacy ~39 KB `uv` trampolines or broken pip shims).
/// File existence alone cannot prove they run; users must verify them with `测试可用性`.
pub fn is_suspicious_yt_dlp_launcher(path: &Path, size_bytes: Option<u64>) -> bool {
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !fname.contains("yt-dlp") {
        return false;
    }
    matches!(size_bytes, Some(sz) if sz <= 100_000)
}

/// Inspect a path/URL purely via filesystem metadata (NO binary execution!).
/// File existence returns `ResourceStatus::Detected` — ONLY explicit verification returns `ResourceStatus::Valid`.
pub fn inspect_resource_path(
    kind: ResourceKind,
    origin: ResourceOrigin,
    raw_path: &str,
) -> (ResourceFormat, ResourceStatus, Option<u64>, String) {
    if origin == ResourceOrigin::ExternalHttp || kind == ResourceKind::LocalHttpService {
        let ok = raw_path.starts_with("http://") || raw_path.starts_with("https://");
        return (
            ResourceFormat::HttpEndpoint,
            if ok {
                ResourceStatus::Unchecked
            } else {
                ResourceStatus::Invalid
            },
            None,
            "服务端决定".into(),
        );
    }

    let p = Path::new(raw_path);
    if !p.exists() {
        return (ResourceFormat::Unknown, ResourceStatus::Missing, None, "未知".into());
    }

    if matches!(kind, ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython)
        && is_windows_apps_python_stub(raw_path)
    {
        return (ResourceFormat::PythonEnv, ResourceStatus::Invalid, Some(0), "Store 占位程序".into());
    }

    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let fname = p
        .file_name()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let size_bytes = if p.is_file() {
        std::fs::metadata(p).ok().map(|m| m.len())
    } else if p.is_dir() {
        dir_size_shallow(p)
    } else {
        None
    };

    if p.is_file() && size_bytes == Some(0) {
        return (detect_format_from_path(p), ResourceStatus::Invalid, Some(0), "空文件".into());
    }

    match kind {
        ResourceKind::WhisperCppModel => {
            if p.is_file() && (ext == "bin" || ext == "gguf") {
                (ResourceFormat::Ggml, ResourceStatus::Detected, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::OpenAiWhisperModel => {
            if p.is_file() && ext == "pt" {
                (ResourceFormat::PyTorchPt, ResourceStatus::Detected, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::FasterWhisperModel => {
            if p.is_dir() && p.join("model.bin").is_file() && p.join("config.json").is_file() {
                (ResourceFormat::CTranslate2, ResourceStatus::Detected, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::SenseVoiceModel => {
            if p.is_file() && ext == "onnx" {
                (ResourceFormat::Onnx, ResourceStatus::Detected, size_bytes, "CPU".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::SenseVoiceTokens => {
            if p.is_file() && ext == "txt" {
                (ResourceFormat::Tokens, ResourceStatus::Detected, size_bytes, "CPU".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython => {
            if p.is_file() && (fname.contains("python") || ext == "exe") {
                (
                    ResourceFormat::PythonEnv,
                    ResourceStatus::Detected,
                    size_bytes,
                    classify_python_env(p).into(),
                )
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::CudaRuntime => {
            if p.is_dir() || ext == "dll" || ext == "so" || fname.contains("cudart") || fname.contains("cublas") {
                (ResourceFormat::CudaLib, ResourceStatus::Detected, size_bytes, "NVIDIA CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::WhisperCppCli
        | ResourceKind::SenseVoiceRuntime
        | ResourceKind::Ffmpeg
        | ResourceKind::YtDlp => {
            if p.is_file() {
                (ResourceFormat::Executable, ResourceStatus::Detected, size_bytes, "本机".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::LocalHttpService => (ResourceFormat::HttpEndpoint, ResourceStatus::Unchecked, None, "服务端决定".into()),
    }
}

fn detect_format_from_path(p: &Path) -> ResourceFormat {
    if p.is_dir() {
        if p.join("model.bin").is_file() && p.join("config.json").is_file() {
            return ResourceFormat::CTranslate2;
        }
        return ResourceFormat::Unknown;
    }
    match p.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("bin") | Some("gguf") => ResourceFormat::Ggml,
        Some("pt") => ResourceFormat::PyTorchPt,
        Some("onnx") => ResourceFormat::Onnx,
        Some("txt") => ResourceFormat::Tokens,
        Some("dll") | Some("so") => ResourceFormat::CudaLib,
        Some("exe") => ResourceFormat::Executable,
        _ => ResourceFormat::Unknown,
    }
}

fn dir_size_shallow(dir: &Path) -> Option<u64> {
    let mut total: u64 = 0;
    let rd = std::fs::read_dir(dir).ok()?;
    for entry in rd.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    Some(total)
}

/// Safe scoped discovery excluding any resource already referenced in `existing`.
pub fn scan_local_resources_filtered(
    user_dirs: &[PathBuf],
    existing: &LocalResourceStore,
) -> Vec<DiscoveredResourceCandidate> {
    scan_local_resources(user_dirs)
        .into_iter()
        .filter(|c| !existing.contains_equivalent(c.kind, &c.path))
        .collect()
}

/// Safe scoped discovery: scans ONLY `PATH`, common install dirs, uv/venv Python locations,
/// Hugging Face cache, Whisper cache, and explicit `user_dirs`.
/// - Deduplicates by canonical absolute path AND file identity while preserving distinct installs.
/// - Filters out Microsoft Store (WindowsApps) Python stubs and dangling symlinks.
/// - Flags small (`<= 100 KB`) `yt-dlp` launchers as unverified launchers.
/// - NEVER scans the full disk and NEVER executes unknown binaries during discovery.
pub fn scan_local_resources(user_dirs: &[PathBuf]) -> Vec<DiscoveredResourceCandidate> {
    let mut found = Vec::new();
    let mut seen_keys = std::collections::HashSet::new();
    let mut seen_ids = std::collections::HashSet::new();

    let mut push_unique = |mut cand: DiscoveredResourceCandidate| {
        let p = Path::new(&cand.path);
        if cand.origin != ResourceOrigin::ExternalHttp && !p.exists() {
            return;
        }
        if matches!(cand.kind, ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython)
            && is_windows_apps_python_stub(&cand.path)
        {
            return;
        }
        let canon = canonical_resource_key(&cand.path, cand.origin == ResourceOrigin::ExternalHttp);
        let dedup_key = format!("{:?}:{canon}", cand.kind);
        if !seen_keys.insert(dedup_key) {
            return;
        }
        if cand.origin != ResourceOrigin::ExternalHttp {
            if let Some(fid) = file_identity(p) {
                let id_key = format!("{:?}:{fid}", cand.kind);
                if !seen_ids.insert(id_key) {
                    return;
                }
            }
        }
        cand.canonical_key = canon;
        found.push(cand);
    };

    // 1. Scan PATH for known CLI binaries (zero execution!).
    if let Some(path_var) = std::env::var_os("PATH") {
        let targets: &[(&str, ResourceKind, ResourceFormat, &str)] = &[
            ("ffmpeg", ResourceKind::Ffmpeg, ResourceFormat::Executable, "本机 CPU/硬件"),
            ("ffmpeg.exe", ResourceKind::Ffmpeg, ResourceFormat::Executable, "本机 CPU/硬件"),
            ("yt-dlp", ResourceKind::YtDlp, ResourceFormat::Executable, "本机"),
            ("yt-dlp.exe", ResourceKind::YtDlp, ResourceFormat::Executable, "本机"),
            ("whisper-cli", ResourceKind::WhisperCppCli, ResourceFormat::Executable, "CPU / CUDA"),
            ("whisper-cli.exe", ResourceKind::WhisperCppCli, ResourceFormat::Executable, "CPU / CUDA"),
            ("sherpa-onnx-offline", ResourceKind::SenseVoiceRuntime, ResourceFormat::Executable, "CPU"),
            ("sherpa-onnx-offline.exe", ResourceKind::SenseVoiceRuntime, ResourceFormat::Executable, "CPU"),
            ("python3", ResourceKind::FasterWhisperPython, ResourceFormat::PythonEnv, "取决于已安装包"),
            ("python", ResourceKind::FasterWhisperPython, ResourceFormat::PythonEnv, "取决于已安装包"),
            ("python.exe", ResourceKind::FasterWhisperPython, ResourceFormat::PythonEnv, "取决于已安装包"),
        ];
        for dir in std::env::split_paths(&path_var) {
            if !dir.is_dir() {
                continue;
            }
            for (bin, kind, fmt, hw) in targets {
                let candidate = dir.join(bin);
                if !candidate.is_file() {
                    continue;
                }
                let size = std::fs::metadata(&candidate).ok().map(|m| m.len());
                if size == Some(0) {
                    continue;
                }
                let is_stub = *kind == ResourceKind::YtDlp && is_suspicious_yt_dlp_launcher(&candidate, size);
                let (note, hw_label) = if *kind == ResourceKind::FasterWhisperPython {
                    let env_kind = classify_python_env(&candidate);
                    (format!("来自 PATH · {env_kind}（需验证是否安装对应包）"), env_kind.to_string())
                } else if is_stub {
                    (
                        "检测到小型 yt-dlp 启动器（约 39 KB 常见为 uv/pip 包装器，请测试可用性确认）".into(),
                        (*hw).to_string(),
                    )
                } else {
                    ("来自 PATH（未执行验证，引用后可测试可用性）".into(), (*hw).to_string())
                };
                push_unique(DiscoveredResourceCandidate {
                    name: (*bin).to_string(),
                    kind: *kind,
                    origin: ResourceOrigin::ExternalEngine,
                    format: *fmt,
                    path: candidate.to_string_lossy().to_string(),
                    canonical_key: String::new(),
                    version: None,
                    size_bytes: size,
                    hardware_support: hw_label,
                    compatible: true,
                    compatibility_note: note,
                    source_label: "PATH".into(),
                    is_launcher_stub: is_stub,
                });
            }
        }
    }

    // 1b. Detect common uv-managed Python & local `.venv` installations without scanning full disk.
    let mut py_roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        py_roots.push((home.join(".local").join("share").join("uv").join("python"), "uv Python"));
        py_roots.push((home.join(".venv").join("bin"), "虚拟环境"));
        py_roots.push((home.join(".venv").join("Scripts"), "虚拟环境"));
    }
    if let Ok(venv) = std::env::var("VIRTUAL_ENV") {
        let vb = PathBuf::from(venv);
        py_roots.push((vb.join("bin"), "VIRTUAL_ENV"));
        py_roots.push((vb.join("Scripts"), "VIRTUAL_ENV"));
    }
    for (root, src_label) in py_roots {
        if !root.is_dir() {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in rd.flatten().take(40) {
            let p = entry.path();
            if p.is_file() {
                let fn_lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if fn_lower == "python" || fn_lower == "python3" || fn_lower == "python.exe" {
                    let env_label = classify_python_env(&p);
                    push_unique(DiscoveredResourceCandidate {
                        name: entry.file_name().to_string_lossy().to_string(),
                        kind: ResourceKind::FasterWhisperPython,
                        origin: ResourceOrigin::ExternalEngine,
                        format: ResourceFormat::PythonEnv,
                        path: p.to_string_lossy().to_string(),
                        canonical_key: String::new(),
                        version: None,
                        size_bytes: std::fs::metadata(&p).ok().map(|m| m.len()),
                        hardware_support: env_label.into(),
                        compatible: true,
                        compatibility_note: format!("{env_label}（需测试可用性验证依赖）"),
                        source_label: src_label.into(),
                        is_launcher_stub: false,
                    });
                }
            } else if p.is_dir() {
                for rel in ["bin/python3", "bin/python", "Scripts/python.exe"] {
                    let sub = p.join(rel);
                    if sub.is_file() {
                        let env_label = classify_python_env(&sub);
                        push_unique(DiscoveredResourceCandidate {
                            name: p
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("python")
                                .to_string(),
                            kind: ResourceKind::FasterWhisperPython,
                            origin: ResourceOrigin::ExternalEngine,
                            format: ResourceFormat::PythonEnv,
                            path: sub.to_string_lossy().to_string(),
                            canonical_key: String::new(),
                            version: None,
                            size_bytes: std::fs::metadata(&sub).ok().map(|m| m.len()),
                            hardware_support: env_label.into(),
                            compatible: true,
                            compatibility_note: format!("{env_label}（需测试可用性验证依赖）"),
                            source_label: src_label.into(),
                            is_launcher_stub: false,
                        });
                    }
                }
            }
        }
    }

    // 2. Scan common CUDA runtime directories (read-only metadata check).
    let mut cuda_dirs = Vec::new();
    if let Ok(cp) = std::env::var("CUDA_PATH") {
        cuda_dirs.push(PathBuf::from(cp));
    }
    #[cfg(unix)]
    {
        cuda_dirs.push(PathBuf::from("/usr/local/cuda"));
        cuda_dirs.push(PathBuf::from("/usr/lib/x86_64-linux-gnu"));
    }
    #[cfg(windows)]
    {
        if let Ok(pf) = std::env::var("ProgramFiles") {
            cuda_dirs.push(PathBuf::from(pf).join("NVIDIA GPU Computing Toolkit").join("CUDA"));
        }
    }
    for dir in cuda_dirs {
        if dir.is_dir() && dir_contains_cuda_lib(&dir) {
            push_unique(DiscoveredResourceCandidate {
                name: dir.file_name().and_then(|n| n.to_str()).unwrap_or("CUDA").to_string(),
                kind: ResourceKind::CudaRuntime,
                origin: ResourceOrigin::ExternalEngine,
                format: ResourceFormat::CudaLib,
                path: dir.to_string_lossy().to_string(),
                canonical_key: String::new(),
                version: None,
                size_bytes: None,
                hardware_support: "NVIDIA CUDA".into(),
                compatible: true,
                compatibility_note: "检测到 CUDA 运行库文件".into(),
                source_label: "常见安装目录".into(),
                is_launcher_stub: false,
            });
        }
    }

    // 3. Scan OpenAI Whisper cache (~/.cache/whisper or XDG_CACHE_HOME/whisper).
    let mut whisper_cache_dirs = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        whisper_cache_dirs.push(PathBuf::from(xdg).join("whisper"));
    }
    if let Some(home) = dirs::home_dir() {
        whisper_cache_dirs.push(home.join(".cache").join("whisper"));
    }
    for dir in whisper_cache_dirs {
        scan_model_dir(&dir, "Whisper 缓存", 2, &mut push_unique);
    }

    // 4. Scan Hugging Face hub cache (HF_HOME / HUGGINGFACE_HUB_CACHE / ~/.cache/huggingface/hub).
    let mut hf_dirs = Vec::new();
    if let Ok(v) = std::env::var("HUGGINGFACE_HUB_CACHE") {
        hf_dirs.push(PathBuf::from(v));
    }
    if let Ok(v) = std::env::var("HF_HOME") {
        hf_dirs.push(PathBuf::from(v).join("hub"));
    }
    if let Some(home) = dirs::home_dir() {
        hf_dirs.push(home.join(".cache").join("huggingface").join("hub"));
    }
    for dir in hf_dirs {
        scan_model_dir(&dir, "Hugging Face 缓存", 4, &mut push_unique);
    }

    // 5. Scan explicit user-specified directories only (depth-limited to 3).
    for dir in user_dirs {
        scan_model_dir(dir, "用户指定目录", 3, &mut push_unique);
    }

    found
}

fn dir_contains_cuda_lib(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten().take(200) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with("libcudart.so")
            || name.starts_with("cudart64_")
            || name.starts_with("cublas64_")
        {
            return true;
        }
        if name == "bin" || name == "lib64" {
            if let Ok(sub) = std::fs::read_dir(entry.path()) {
                for se in sub.flatten().take(120) {
                    let sn = se.file_name().to_string_lossy().to_ascii_lowercase();
                    if sn.starts_with("libcudart.so")
                        || sn.starts_with("cudart64_")
                        || sn.starts_with("cublas64_")
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn scan_model_dir(
    dir: &Path,
    source_label: &str,
    depth: usize,
    push: &mut impl FnMut(DiscoveredResourceCandidate),
) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    // Check if this directory itself is a CTranslate2 faster-whisper model directory.
    if dir.join("model.bin").is_file() && dir.join("config.json").is_file() {
        push(DiscoveredResourceCandidate {
            name: dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("faster-whisper")
                .to_string(),
            kind: ResourceKind::FasterWhisperModel,
            origin: ResourceOrigin::ExternalFile,
            format: ResourceFormat::CTranslate2,
            path: dir.to_string_lossy().to_string(),
            canonical_key: String::new(),
            version: None,
            size_bytes: dir_size_shallow(dir),
            hardware_support: "CPU / CUDA".into(),
            compatible: true,
            compatibility_note: "检测到 CTranslate2 模型目录（model.bin + config.json）".into(),
            source_label: source_label.to_string(),
            is_launcher_stub: false,
        });
        return;
    }

    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten().take(300) {
        let p = entry.path();
        if p.is_dir() {
            scan_model_dir(&p, source_label, depth - 1, push);
            continue;
        }
        if !p.is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        let lower = fname.to_ascii_lowercase();
        let size = std::fs::metadata(&p).ok().map(|m| m.len());

        if (lower.ends_with(".bin") || lower.ends_with(".gguf"))
            && (lower.contains("ggml") || lower.contains("whisper"))
        {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::WhisperCppModel,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::Ggml,
                path: p.to_string_lossy().to_string(),
                canonical_key: String::new(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU / CUDA".into(),
                compatible: true,
                compatibility_note: "兼容 whisper.cpp GGML 模型格式".into(),
                source_label: source_label.to_string(),
                is_launcher_stub: false,
            });
        } else if lower.ends_with(".pt") && size.unwrap_or(0) > 1_000_000 {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::OpenAiWhisperModel,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::PyTorchPt,
                path: p.to_string_lossy().to_string(),
                canonical_key: String::new(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU / CUDA".into(),
                compatible: true,
                compatibility_note: "兼容 OpenAI Whisper PyTorch 权重".into(),
                source_label: source_label.to_string(),
                is_launcher_stub: false,
            });
        } else if lower.ends_with(".onnx") && lower.contains("sense") {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::SenseVoiceModel,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::Onnx,
                path: p.to_string_lossy().to_string(),
                canonical_key: String::new(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU".into(),
                compatible: true,
                compatibility_note: "兼容 SenseVoice sherpa-onnx 模型".into(),
                source_label: source_label.to_string(),
                is_launcher_stub: false,
            });
        } else if lower == "tokens.txt" {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::SenseVoiceTokens,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::Tokens,
                path: p.to_string_lossy().to_string(),
                canonical_key: String::new(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU".into(),
                compatible: true,
                compatibility_note: "SenseVoice 词表文件".into(),
                source_label: source_label.to_string(),
                is_launcher_stub: false,
            });
        }
    }
}

// ===========================================================================
//  Decoupled Transcription Engine Capability Matrix & Real "测试转写"
// ===========================================================================

/// Decoupled transcription engine choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionEngineKind {
    WhisperCpp,
    OpenAiWhisper,
    FasterWhisper,
    SenseVoice,
    LocalHttp,
    OnlineProfile,
}

impl TranscriptionEngineKind {
    pub const ALL: [Self; 6] = [
        Self::SenseVoice,
        Self::WhisperCpp,
        Self::FasterWhisper,
        Self::OpenAiWhisper,
        Self::LocalHttp,
        Self::OnlineProfile,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WhisperCpp => "whisper.cpp",
            Self::OpenAiWhisper => "OpenAI Whisper (Python)",
            Self::FasterWhisper => "faster-whisper (Python)",
            Self::SenseVoice => "SenseVoice (sherpa-onnx)",
            Self::LocalHttp => "本地 HTTP 转写服务",
            Self::OnlineProfile => "在线云端转写",
        }
    }

    pub fn supported_devices(self) -> &'static [ComputeDevice] {
        match self {
            Self::WhisperCpp | Self::OpenAiWhisper | Self::FasterWhisper => {
                &[ComputeDevice::Auto, ComputeDevice::Cpu, ComputeDevice::Cuda]
            }
            Self::SenseVoice => &[ComputeDevice::Cpu],
            Self::LocalHttp | Self::OnlineProfile => &[ComputeDevice::Auto],
        }
    }

    pub fn required_model_format(self) -> ResourceFormat {
        match self {
            Self::WhisperCpp => ResourceFormat::Ggml,
            Self::OpenAiWhisper => ResourceFormat::PyTorchPt,
            Self::FasterWhisper => ResourceFormat::CTranslate2,
            Self::SenseVoice => ResourceFormat::Onnx,
            Self::LocalHttp => ResourceFormat::HttpEndpoint,
            Self::OnlineProfile => ResourceFormat::Unknown,
        }
    }
}

/// Compute device selector decoupled from engine and model variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ComputeDevice {
    #[default]
    Auto,
    Cpu,
    Cuda,
}

impl ComputeDevice {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Auto => "自动选择",
            Self::Cpu => "CPU",
            Self::Cuda => "CUDA (GPU)",
        }
    }
}

/// Strictly validate that a model format matches the chosen transcription engine.
/// Prevents passing incompatible models (e.g. `.pt` into `whisper.cpp` or `.onnx` into `faster-whisper`).
pub fn validate_engine_model_compat(
    engine: TranscriptionEngineKind,
    model_format: ResourceFormat,
) -> Result<(), AppError> {
    let expected = engine.required_model_format();
    if engine == TranscriptionEngineKind::OnlineProfile {
        return Ok(());
    }
    if model_format != expected {
        return Err(AppError::new(
            "transcription_model_incompatible",
            format!(
                "模型格式不兼容：{} 需要 {}，但当前提供的是 {}。",
                engine.label_zh(),
                expected.label_zh(),
                model_format.label_zh()
            ),
            "请选择与所选转写引擎匹配的模型文件。",
        ));
    }
    Ok(())
}

/// Result returned by a real "测试转写" execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestTranscribeResult {
    pub ok: bool,
    pub engine: TranscriptionEngineKind,
    pub device: ComputeDevice,
    pub elapsed_ms: u64,
    pub output_preview: String,
    pub error: Option<String>,
}

/// Generate a valid 16kHz mono 16-bit PCM WAV file for smoke-testing real transcription engines.
pub fn write_synthetic_test_wav(path: &Path, duration_ms: u32) -> Result<(), AppError> {
    let sample_rate: u32 = 16_000;
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let num_samples: u32 = sample_rate * duration_ms / 1000;
    let data_bytes: u32 = num_samples * u32::from(num_channels) * u32::from(bits_per_sample / 8);

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&num_channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * u32::from(num_channels) * u32::from(bits_per_sample / 8);
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    let block_align = num_channels * (bits_per_sample / 8);
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    // Gentle 440Hz low-amplitude tone so detectors see valid PCM energy (no NaN/zero-len errors).
    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = ((t * 440.0 * std::f32::consts::TAU).sin() * 400.0) as i16;
        buf.extend_from_slice(&sample.to_le_bytes());
    }

    std::fs::write(path, &buf).map_err(|e| {
        AppError::new(
            "test_wav_io_error",
            format!("无法生成测试音频文件：{e}"),
            "请检查临时目录权限。",
        )
    })
}

/// Request payload for executing a real "测试转写" check.
#[derive(Debug, Clone)]
pub struct TestTranscribeRequest {
    pub engine: TranscriptionEngineKind,
    pub device: ComputeDevice,
    pub runtime_path: Option<String>,
    pub model_path: String,
    pub tokens_path: Option<String>,
    pub audio_path: Option<String>,
    pub timeout_secs: u64,
}

/// Actually execute the chosen transcription engine on a short WAV audio file (never checks path existence alone).
pub async fn run_test_transcribe(req: TestTranscribeRequest) -> TestTranscribeResult {
    let start = Instant::now();
    let fail = |msg: String| TestTranscribeResult {
        ok: false,
        engine: req.engine,
        device: req.device,
        elapsed_ms: start.elapsed().as_millis() as u64,
        output_preview: String::new(),
        error: Some(msg),
    };

    if !req.engine.supported_devices().contains(&req.device) {
        return fail(format!(
            "当前引擎「{}」不支持 {} 设备。",
            req.engine.label_zh(),
            req.device.label_zh()
        ));
    }

    // Strict model format guard before invoking any runtime.
    let fmt = if req.engine == TranscriptionEngineKind::LocalHttp {
        if req.model_path.starts_with("http://") || req.model_path.starts_with("https://") {
            ResourceFormat::HttpEndpoint
        } else {
            ResourceFormat::Unknown
        }
    } else {
        detect_format_from_path(Path::new(&req.model_path))
    };
    if let Err(e) = validate_engine_model_compat(req.engine, fmt) {
        return fail(e.message);
    }

    let _tmp_dir;
    let wav_path = match req.audio_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let td = match tempfile::tempdir() {
                Ok(t) => t,
                Err(e) => return fail(format!("创建测试临时目录失败：{e}")),
            };
            let wp = td.path().join("vn_test_16k.wav");
            if let Err(e) = write_synthetic_test_wav(&wp, 1000) {
                return fail(e.message);
            }
            _tmp_dir = td;
            wp
        }
    };

    let timeout = std::time::Duration::from_secs(req.timeout_secs.clamp(5, 120));

    match req.engine {
        TranscriptionEngineKind::WhisperCpp => {
            let bin = req
                .runtime_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .or_else(|| crate::resolve_sidecar_binary("whisper-cli"))
                .unwrap_or_else(|| PathBuf::from("whisper-cli"));
            let mut cmd = std::process::Command::new(&bin);
            cmd.arg("-m").arg(&req.model_path).arg("-f").arg(&wav_path).arg("-nt");
            if req.device == ComputeDevice::Cpu {
                cmd.arg("-ng");
            }
            exec_and_capture(cmd, timeout, req.engine, req.device, start).await
        }
        TranscriptionEngineKind::SenseVoice => {
            let Some(bin) = req.runtime_path.as_deref().filter(|s| !s.trim().is_empty()) else {
                return fail("未指定 sherpa-onnx 运行时程序路径。".into());
            };
            let Some(tokens) = req.tokens_path.as_deref().filter(|s| !s.trim().is_empty()) else {
                return fail("未指定 SenseVoice tokens.txt 文件路径。".into());
            };
            let mut cmd = std::process::Command::new(bin);
            cmd.arg(format!("--sense-voice-model={}", req.model_path))
                .arg(format!("--tokens={tokens}"))
                .arg("--sense-voice-use-itn=1")
                .arg(&wav_path);
            exec_and_capture(cmd, timeout, req.engine, req.device, start).await
        }
        TranscriptionEngineKind::OpenAiWhisper => {
            let py = req.runtime_path.as_deref().unwrap_or("python3");
            let dev = match req.device {
                ComputeDevice::Cuda => "cuda",
                _ => "cpu",
            };
            let script = "import sys, whisper; m = whisper.load_model(sys.argv[1], device=sys.argv[2]); r = m.transcribe(sys.argv[3]); print(r.get('text','').strip())";
            let mut cmd = std::process::Command::new(py);
            cmd.arg("-c").arg(script).arg(&req.model_path).arg(dev).arg(&wav_path);
            exec_and_capture(cmd, timeout, req.engine, req.device, start).await
        }
        TranscriptionEngineKind::FasterWhisper => {
            let py = req.runtime_path.as_deref().unwrap_or("python3");
            let dev = match req.device {
                ComputeDevice::Cuda => "cuda",
                ComputeDevice::Cpu => "cpu",
                ComputeDevice::Auto => "auto",
            };
            let script = "import sys; from faster_whisper import WhisperModel; m = WhisperModel(sys.argv[1], device=sys.argv[2]); segs, _ = m.transcribe(sys.argv[3]); print(' '.join(s.text.strip() for s in segs))";
            let mut cmd = std::process::Command::new(py);
            cmd.arg("-c").arg(script).arg(&req.model_path).arg(dev).arg(&wav_path);
            exec_and_capture(cmd, timeout, req.engine, req.device, start).await
        }
        TranscriptionEngineKind::LocalHttp => {
            let endpoint = format!(
                "{}/audio/transcriptions",
                req.model_path.trim().trim_end_matches('/')
            );
            let bytes = match std::fs::read(&wav_path) {
                Ok(b) => b,
                Err(e) => return fail(format!("读取测试音频失败：{e}")),
            };
            let form = reqwest::multipart::Form::new()
                .text("model", "whisper-1")
                .part(
                    "file",
                    reqwest::multipart::Part::bytes(bytes)
                        .file_name("test.wav")
                        .mime_str("audio/wav")
                        .unwrap(),
                );
            let client = reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .unwrap_or_default();
            match client.post(&endpoint).multipart(form).send().await {
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    if status.is_success() {
                        TestTranscribeResult {
                            ok: true,
                            engine: req.engine,
                            device: req.device,
                            elapsed_ms: start.elapsed().as_millis() as u64,
                            output_preview: body.chars().take(240).collect(),
                            error: None,
                        }
                    } else {
                        fail(format!("HTTP {status}: {}", body.chars().take(200).collect::<String>()))
                    }
                }
                Err(e) => fail(format!("连接本地 HTTP 服务失败：{e}")),
            }
        }
        TranscriptionEngineKind::OnlineProfile => {
            fail("在线云端转写请使用「在线转写」页面的连接测试按钮。".into())
        }
    }
}

// Drain both pipes while the child is running. Waiting for exit first can
// deadlock verbose engines when either OS pipe fills up.
async fn capture_output(
    cmd: std::process::Command,
    timeout: std::time::Duration,
    operation: &str,
) -> Result<std::process::Output, String> {
    let mut cmd = tokio::process::Command::from(cmd);
    cmd.kill_on_drop(true).stdin(std::process::Stdio::null());
    tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| format!("{operation}超时（>{} 秒）", timeout.as_secs()))?
        .map_err(|e| format!("{operation}执行失败：{e}"))
}

async fn exec_and_capture(
    cmd: std::process::Command,
    timeout: std::time::Duration,
    engine: TranscriptionEngineKind,
    device: ComputeDevice,
    start: Instant,
) -> TestTranscribeResult {
    let output = capture_output(cmd, timeout, "测试转写").await;
    let elapsed_ms = start.elapsed().as_millis() as u64;
    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if out.status.success() {
                let preview = if !stdout.is_empty() {
                    stdout.chars().take(240).collect()
                } else {
                    "引擎执行成功（测试音频无语音文本输出）".into()
                };
                TestTranscribeResult {
                    ok: true,
                    engine,
                    device,
                    elapsed_ms,
                    output_preview: preview,
                    error: None,
                }
            } else {
                let err_detail = if !stderr.is_empty() { stderr } else { stdout };
                TestTranscribeResult {
                    ok: false,
                    engine,
                    device,
                    elapsed_ms,
                    output_preview: String::new(),
                    error: Some(format!(
                        "进程退出码 {:?}：{}",
                        out.status.code(),
                        err_detail.chars().take(320).collect::<String>()
                    )),
                }
            }
        }
        Err(msg) => TestTranscribeResult {
            ok: false,
            engine,
            device,
            elapsed_ms,
            output_preview: String::new(),
            error: Some(msg),
        },
    }
}

/// Outcome returned by a real "测试可用性" check (`verify_local_resource`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceVerifyResult {
    pub id: String,
    pub ok: bool,
    pub status: ResourceStatus,
    pub version: Option<String>,
    pub message: String,
    pub elapsed_ms: u64,
}

async fn exec_probe_cmd(
    cmd: std::process::Command,
    timeout: std::time::Duration,
) -> Result<(Option<i32>, bool, String, String), String> {
    let out = capture_output(cmd, timeout, "检测").await?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Ok((out.status.code(), out.status.success(), stdout, stderr))
}

fn first_nonempty_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.chars().take(120).collect())
}

/// Actually execute or validate a local resource entry (never relies on path existence alone).
pub async fn verify_local_resource(entry: LocalResourceEntry) -> ResourceVerifyResult {
    let start = Instant::now();
    let id = entry.id.clone();
    let elapsed = || start.elapsed().as_millis() as u64;
    let path = Path::new(&entry.path);

    if entry.origin != ResourceOrigin::ExternalHttp && !path.exists() {
        return ResourceVerifyResult {
            id,
            ok: false,
            status: ResourceStatus::Missing,
            version: None,
            message: "路径不存在或已被移动，请重新定位。".into(),
            elapsed_ms: elapsed(),
        };
    }

    if matches!(entry.kind, ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython)
        && is_windows_apps_python_stub(&entry.path)
    {
        return ResourceVerifyResult {
            id,
            ok: false,
            status: ResourceStatus::Invalid,
            version: None,
            message: "检测到 Microsoft Store (WindowsApps) Python 占位程序，无法运行。".into(),
            elapsed_ms: elapsed(),
        };
    }

    match entry.kind {
        ResourceKind::Ffmpeg => {
            let mut cmd = std::process::Command::new(path);
            cmd.arg("-version");
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(6)).await {
                Ok((_, true, stdout, stderr)) => {
                    let ver = first_nonempty_line(&stdout).or_else(|| first_nonempty_line(&stderr));
                    ResourceVerifyResult {
                        id,
                        ok: true,
                        status: ResourceStatus::Valid,
                        version: ver.clone(),
                        message: ver
                            .map(|v| format!("可用：{v}"))
                            .unwrap_or_else(|| "FFmpeg 运行正常".into()),
                        elapsed_ms: elapsed(),
                    }
                }
                Ok((code, false, stdout, stderr)) => {
                    let detail = if !stderr.is_empty() { stderr } else { stdout };
                    ResourceVerifyResult {
                        id,
                        ok: false,
                        status: ResourceStatus::Invalid,
                        version: None,
                        message: format!(
                            "FFmpeg 退出码 {:?}：{}",
                            code,
                            detail.chars().take(180).collect::<String>()
                        ),
                        elapsed_ms: elapsed(),
                    }
                }
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: e,
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::YtDlp => {
            let stub_hint = entry.is_launcher_stub
                || is_suspicious_yt_dlp_launcher(path, std::fs::metadata(path).ok().map(|m| m.len()));
            let mut cmd = std::process::Command::new(path);
            cmd.arg("--version");
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(8)).await {
                Ok((_, true, stdout, stderr)) => {
                    let ver = first_nonempty_line(&stdout).or_else(|| first_nonempty_line(&stderr));
                    if let Some(ref v) = ver {
                        let msg = if stub_hint {
                            format!("启动器可运行：{v}（建议必要时切换为独立可执行文件）")
                        } else {
                            format!("可用：yt-dlp {v}")
                        };
                        ResourceVerifyResult {
                            id,
                            ok: true,
                            status: ResourceStatus::Valid,
                            version: Some(v.clone()),
                            message: msg,
                            elapsed_ms: elapsed(),
                        }
                    } else {
                        ResourceVerifyResult {
                            id,
                            ok: false,
                            status: ResourceStatus::Invalid,
                            version: None,
                            message: "yt-dlp 未返回版本号，可能是无效启动器。".into(),
                            elapsed_ms: elapsed(),
                        }
                    }
                }
                Ok((code, false, stdout, stderr)) => {
                    let detail = if !stderr.is_empty() { stderr } else { stdout };
                    let suffix = if stub_hint {
                        "（检测到约 39 KB 小型启动器，可能指向已失效的 Python 环境，请更换独立版 yt-dlp）"
                    } else {
                        ""
                    };
                    ResourceVerifyResult {
                        id,
                        ok: false,
                        status: ResourceStatus::Invalid,
                        version: None,
                        message: format!(
                            "yt-dlp 无法正常运行（退出码 {:?}）：{}{}",
                            code,
                            detail.chars().take(140).collect::<String>(),
                            suffix
                        ),
                        elapsed_ms: elapsed(),
                    }
                }
                Err(e) => {
                    let suffix = if stub_hint {
                        "（检测到小型 yt-dlp 启动器，请更换独立可执行文件）"
                    } else {
                        ""
                    };
                    ResourceVerifyResult {
                        id,
                        ok: false,
                        status: ResourceStatus::Invalid,
                        version: None,
                        message: format!("{e}{suffix}"),
                        elapsed_ms: elapsed(),
                    }
                }
            }
        }
        ResourceKind::WhisperCppCli => {
            let mut cmd = std::process::Command::new(path);
            cmd.arg("--help");
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(6)).await {
                Ok((_, ok, stdout, stderr)) => {
                    let combined = format!("{stdout}\n{stderr}");
                    let looks_valid = ok
                        || combined.to_ascii_lowercase().contains("usage")
                        || combined.to_ascii_lowercase().contains("whisper");
                    if looks_valid {
                        ResourceVerifyResult {
                            id,
                            ok: true,
                            status: ResourceStatus::Valid,
                            version: first_nonempty_line(&stdout),
                            message: "whisper.cpp 程序可正常响应参数，可配合 GGML 模型执行「测试转写」。".into(),
                            elapsed_ms: elapsed(),
                        }
                    } else {
                        ResourceVerifyResult {
                            id,
                            ok: false,
                            status: ResourceStatus::Invalid,
                            version: None,
                            message: format!(
                                "程序响应异常：{}",
                                combined.trim().chars().take(160).collect::<String>()
                            ),
                            elapsed_ms: elapsed(),
                        }
                    }
                }
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: e,
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::SenseVoiceRuntime => {
            let mut cmd = std::process::Command::new(path);
            cmd.arg("--help");
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(6)).await {
                Ok((_, ok, stdout, stderr)) => {
                    let combined = format!("{stdout}\n{stderr}");
                    let lower = combined.to_ascii_lowercase();
                    let looks_valid = ok
                        || lower.contains("sense-voice")
                        || lower.contains("usage")
                        || lower.contains("tokens");
                    if looks_valid {
                        ResourceVerifyResult {
                            id,
                            ok: true,
                            status: ResourceStatus::Valid,
                            version: first_nonempty_line(&combined),
                            message: "sherpa-onnx 运行时可正常启动。".into(),
                            elapsed_ms: elapsed(),
                        }
                    } else {
                        ResourceVerifyResult {
                            id,
                            ok: false,
                            status: ResourceStatus::Invalid,
                            version: None,
                            message: format!(
                                "运行时响应异常：{}",
                                combined.trim().chars().take(160).collect::<String>()
                            ),
                            elapsed_ms: elapsed(),
                        }
                    }
                }
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: e,
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::OpenAiWhisperPython => {
            let mut cmd = std::process::Command::new(path);
            cmd.arg("-c").arg(
                "import sys, whisper; print(sys.version.split()[0] + ' · openai-whisper ' + getattr(whisper, '__version__', 'ok'))",
            );
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(12)).await {
                Ok((_, true, stdout, _)) => {
                    let ver = first_nonempty_line(&stdout);
                    ResourceVerifyResult {
                        id,
                        ok: true,
                        status: ResourceStatus::Valid,
                        version: ver.clone(),
                        message: ver
                            .map(|v| format!("可用：Python {v}"))
                            .unwrap_or_else(|| "已验证 openai-whisper 可导入".into()),
                        elapsed_ms: elapsed(),
                    }
                }
                Ok((_, false, stdout, stderr)) => {
                    let detail = if !stderr.is_empty() { stderr } else { stdout };
                    ResourceVerifyResult {
                        id,
                        ok: false,
                        status: ResourceStatus::Invalid,
                        version: None,
                        message: format!(
                            "未检测到 openai-whisper 包：{}",
                            detail.chars().take(160).collect::<String>()
                        ),
                        elapsed_ms: elapsed(),
                    }
                }
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: e,
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::FasterWhisperPython => {
            let mut cmd = std::process::Command::new(path);
            cmd.arg("-c").arg(
                "import sys, faster_whisper; print(sys.version.split()[0] + ' · faster-whisper ' + getattr(faster_whisper, '__version__', 'ok'))",
            );
            match exec_probe_cmd(cmd, std::time::Duration::from_secs(12)).await {
                Ok((_, true, stdout, _)) => {
                    let ver = first_nonempty_line(&stdout);
                    ResourceVerifyResult {
                        id,
                        ok: true,
                        status: ResourceStatus::Valid,
                        version: ver.clone(),
                        message: ver
                            .map(|v| format!("可用：Python {v}"))
                            .unwrap_or_else(|| "已验证 faster-whisper 可导入".into()),
                        elapsed_ms: elapsed(),
                    }
                }
                Ok((_, false, stdout, stderr)) => {
                    let detail = if !stderr.is_empty() { stderr } else { stdout };
                    ResourceVerifyResult {
                        id,
                        ok: false,
                        status: ResourceStatus::Invalid,
                        version: None,
                        message: format!(
                            "未检测到 faster-whisper 包：{}",
                            detail.chars().take(160).collect::<String>()
                        ),
                        elapsed_ms: elapsed(),
                    }
                }
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: e,
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::CudaRuntime => {
            let has_libs = if path.is_dir() {
                dir_contains_cuda_lib(path)
            } else {
                path.is_file()
                    && std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false)
            };
            if !has_libs {
                return ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: "目录中未找到 libcudart / cudart64 / cublas64 等 CUDA 动态库。".into(),
                    elapsed_ms: elapsed(),
                };
            }
            let mut gpu_note = None;
            let mut smi = std::process::Command::new("nvidia-smi");
            smi.args(["--query-gpu=name", "--format=csv,noheader"]);
            if let Ok((_, true, out, _)) = exec_probe_cmd(smi, std::time::Duration::from_secs(3)).await {
                gpu_note = first_nonempty_line(&out);
            }
            let msg = match &gpu_note {
                Some(gpu) => format!("CUDA 动态库就绪 · 检测到 GPU：{gpu}"),
                None => "CUDA 动态库就绪（未检测到 nvidia-smi 或无可用 GPU 驱动）".into(),
            };
            ResourceVerifyResult {
                id,
                ok: true,
                status: ResourceStatus::Valid,
                version: gpu_note,
                message: msg,
                elapsed_ms: elapsed(),
            }
        }
        ResourceKind::LocalHttpService => {
            let base = entry.path.trim().trim_end_matches('/');
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap_or_default();
            let models_url = format!("{base}/models");
            match client.get(&models_url).send().await {
                Ok(resp) if resp.status().is_success() => ResourceVerifyResult {
                    id,
                    ok: true,
                    status: ResourceStatus::Valid,
                    version: Some(format!("HTTP {}", resp.status().as_u16())),
                    message: "本地 HTTP 转写服务可访问（/models 正常响应）".into(),
                    elapsed_ms: elapsed(),
                },
                Ok(resp) if resp.status().as_u16() == 404 || resp.status().as_u16() == 405 => {
                    match client.get(base).send().await {
                        Ok(r2) if r2.status().is_success() => ResourceVerifyResult {
                            id,
                            ok: true,
                            status: ResourceStatus::Valid,
                            version: Some(format!("HTTP {}", r2.status().as_u16())),
                            message: "服务端口可访问（建议再执行「测试转写」确认接口路径）".into(),
                            elapsed_ms: elapsed(),
                        },
                        Ok(r2) => ResourceVerifyResult {
                            id,
                            ok: false,
                            status: ResourceStatus::Invalid,
                            version: None,
                            message: format!("HTTP {}：请确认服务地址包含 /v1", r2.status()),
                            elapsed_ms: elapsed(),
                        },
                        Err(e) => ResourceVerifyResult {
                            id,
                            ok: false,
                            status: ResourceStatus::Invalid,
                            version: None,
                            message: format!("无法连接本地 HTTP 服务：{e}"),
                            elapsed_ms: elapsed(),
                        },
                    }
                }
                Ok(resp) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: format!("服务返回 HTTP {}", resp.status()),
                    elapsed_ms: elapsed(),
                },
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: format!("无法连接本地 HTTP 服务：{e}"),
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::WhisperCppModel => verify_file_header(id, path, "GGML", elapsed(), |head, sz| {
            let magic = &head[..head.len().min(4)];
            let known_ggml = matches!(
                magic,
                b"lmgg" | b"ggml" | b"ggjt" | b"ggmf" | b"ggla" | b"GGUF"
            );
            if known_ggml {
                Ok(Some(format!("格式有效（{}，{}）", String::from_utf8_lossy(magic), format_bytes_short(sz))))
            } else if sz < 64 {
                Err("文件过小且缺少 GGML/GGUF 文件头标识。".into())
            } else {
                Ok(Some(format!("文件可读（{}），建议通过「测试转写」最终确认", format_bytes_short(sz))))
            }
        }),
        ResourceKind::FasterWhisperModel => {
            let cfg = path.join("config.json");
            let bin = path.join("model.bin");
            if !bin.is_file() || !cfg.is_file() {
                return ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: "CTranslate2 目录缺少 model.bin 或 config.json。".into(),
                    elapsed_ms: elapsed(),
                };
            }
            match std::fs::read(&cfg).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
                Some(_) => ResourceVerifyResult {
                    id,
                    ok: true,
                    status: ResourceStatus::Valid,
                    version: None,
                    message: "CTranslate2 目录结构与 config.json 校验通过。".into(),
                    elapsed_ms: elapsed(),
                },
                None => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: "config.json 不是有效的 JSON 文件。".into(),
                    elapsed_ms: elapsed(),
                },
            }
        }
        ResourceKind::OpenAiWhisperModel => verify_file_header(id, path, "PyTorch", elapsed(), |_head, sz| {
            if sz == 0 {
                Err("模型文件为空。".into())
            } else {
                Ok(Some(format!("文件可读（{}），请通过「测试转写」验证权重加载", format_bytes_short(sz))))
            }
        }),
        ResourceKind::SenseVoiceModel => verify_file_header(id, path, "ONNX", elapsed(), |_head, sz| {
            if sz == 0 {
                Err("ONNX 模型文件为空。".into())
            } else {
                Ok(Some(format!("ONNX 模型可读（{}）", format_bytes_short(sz))))
            }
        }),
        ResourceKind::SenseVoiceTokens => {
            match std::fs::read_to_string(path) {
                Ok(content) if !content.trim().is_empty() => {
                    let lines = content.lines().count();
                    ResourceVerifyResult {
                        id,
                        ok: true,
                        status: ResourceStatus::Valid,
                        version: Some(format!("{lines} tokens")),
                        message: format!("词表可读（约 {lines} 行）。"),
                        elapsed_ms: elapsed(),
                    }
                }
                Ok(_) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: "tokens.txt 内容为空。".into(),
                    elapsed_ms: elapsed(),
                },
                Err(e) => ResourceVerifyResult {
                    id,
                    ok: false,
                    status: ResourceStatus::Invalid,
                    version: None,
                    message: format!("无法读取 tokens.txt：{e}"),
                    elapsed_ms: elapsed(),
                },
            }
        }
    }
}

fn verify_file_header(
    id: String,
    path: &Path,
    _label: &str,
    elapsed_ms: u64,
    check: impl FnOnce(&[u8], u64) -> Result<Option<String>, String>,
) -> ResourceVerifyResult {
    use std::io::Read;
    let Ok(meta) = std::fs::metadata(path) else {
        return ResourceVerifyResult {
            id,
            ok: false,
            status: ResourceStatus::Missing,
            version: None,
            message: "无法读取文件元数据。".into(),
            elapsed_ms,
        };
    };
    let mut head = [0u8; 16];
    let n = match std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) {
        Ok(n) => n,
        Err(e) => {
            return ResourceVerifyResult {
                id,
                ok: false,
                status: ResourceStatus::Invalid,
                version: None,
                message: format!("无法读取文件：{e}"),
                elapsed_ms,
            }
        }
    };
    match check(&head[..n], meta.len()) {
        Ok(msg) => ResourceVerifyResult {
            id,
            ok: true,
            status: ResourceStatus::Valid,
            version: None,
            message: msg.unwrap_or_else(|| "文件校验通过".into()),
            elapsed_ms,
        },
        Err(err) => ResourceVerifyResult {
            id,
            ok: false,
            status: ResourceStatus::Invalid,
            version: None,
            message: err,
            elapsed_ms,
        },
    }
}

fn format_bytes_short(b: u64) -> String {
    if b >= 1_073_741_824 {
        format!("{:.2} GiB", b as f64 / 1_073_741_824.0)
    } else if b >= 1_048_576 {
        format!("{:.1} MiB", b as f64 / 1_048_576.0)
    } else if b >= 1024 {
        format!("{:.1} KiB", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_resource_dereference_never_modifies_or_deletes_original_file() {
        let app_dir = tempfile::tempdir().unwrap();
        let ext_dir = tempfile::tempdir().unwrap();
        let ext_model = ext_dir.path().join("ggml-tiny.bin");
        let original_bytes = b"GGML-DUMMY-USER-MODEL-BYTES-12345";
        std::fs::write(&ext_model, original_bytes).unwrap();

        let mut store = LocalResourceStore::default();
        let (entry, changed) = store
            .add_reference_dedup(
                Some("我的本地 GGML".into()),
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &ext_model.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert!(changed);
        // Pure file existence MUST only report Detected, never Valid.
        assert_eq!(entry.status, ResourceStatus::Detected);
        assert_eq!(entry.format, ResourceFormat::Ggml);
        store.save(app_dir.path()).unwrap();

        // Reload, duplicate add is a no-op, then dereference.
        let mut reloaded = LocalResourceStore::load(app_dir.path());
        assert_eq!(reloaded.resources.len(), 1);
        let (_, dup_changed) = reloaded
            .add_reference_dedup(
                Some("重复添加".into()),
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &ext_model.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert!(!dup_changed);
        assert_eq!(reloaded.resources.len(), 1);

        reloaded.remove_reference(&entry.id).unwrap();
        reloaded.save(app_dir.path()).unwrap();

        // External file MUST still exist and be byte-for-byte identical!
        assert!(ext_model.is_file());
        assert_eq!(std::fs::read(&ext_model).unwrap(), original_bytes);
    }

    #[test]
    fn resource_load_distinguishes_missing_corrupt_and_future_data() {
        let dir = tempfile::tempdir().unwrap();
        assert!(LocalResourceStore::try_load(dir.path())
            .unwrap()
            .resources
            .is_empty());
        let path = LocalResourceStore::path(dir.path());
        std::fs::write(&path, b"{").unwrap();
        assert!(LocalResourceStore::try_load(dir.path()).is_err());
        let mut store = LocalResourceStore::default();
        store.schema_version = 2;
        std::fs::write(&path, serde_json::to_vec(&store).unwrap()).unwrap();
        assert!(LocalResourceStore::try_load(dir.path()).is_err());
    }

    #[test]
    fn legacy_duplicate_ids_are_repaired_consistently() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = LocalResourceStore::default();
        for path in ["http://localhost/a", "http://localhost/b"] {
            store
                .add_reference(
                    None,
                    ResourceKind::LocalHttpService,
                    ResourceOrigin::ExternalHttp,
                    path,
                    None,
                    false,
                )
                .unwrap();
        }
        store.resources[1].id = store.resources[0].id.clone();
        std::fs::write(
            LocalResourceStore::path(dir.path()),
            serde_json::to_vec(&store).unwrap(),
        )
        .unwrap();
        let first = LocalResourceStore::try_load(dir.path()).unwrap();
        let second = LocalResourceStore::try_load(dir.path()).unwrap();
        assert_ne!(first.resources[0].id, first.resources[1].id);
        assert_eq!(first.resources[1].id, second.resources[1].id);
    }

    #[test]
    fn http_references_preserve_path_case_and_verified_state() {
        let mut store = LocalResourceStore::default();
        let kind = ResourceKind::LocalHttpService;
        let entry = store
            .add_reference(
                None,
                kind,
                ResourceOrigin::ExternalHttp,
                "http://localhost/Model",
                None,
                true,
            )
            .unwrap();
        assert!(store.contains_equivalent(kind, "http://LOCALHOST/Model/"));
        assert!(!store.contains_equivalent(kind, "http://localhost/model"));
        store.apply_verification(&entry.id, true, None, None);
        store.refresh_statuses();
        assert_eq!(store.resources[0].status, ResourceStatus::Valid);
    }

    #[test]
    fn broken_path_detection_and_relocate_recovery_work() {
        let ext_dir = tempfile::tempdir().unwrap();
        let p1 = ext_dir.path().join("sensevoice.onnx");
        let p2 = ext_dir.path().join("sensevoice-moved.onnx");
        std::fs::write(&p1, b"onnx-v1").unwrap();

        let mut store = LocalResourceStore::default();
        let entry = store
            .add_reference(
                None,
                ResourceKind::SenseVoiceModel,
                ResourceOrigin::ExternalFile,
                &p1.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert_eq!(entry.status, ResourceStatus::Detected);

        // Apply verification -> becomes Valid.
        store.apply_verification(&entry.id, true, Some("v1".into()), None);
        assert_eq!(store.resources[0].status, ResourceStatus::Valid);

        // Simulate user moving the file.
        std::fs::rename(&p1, &p2).unwrap();
        assert_eq!(store.refresh_statuses(), 1);
        assert_eq!(store.resources[0].status, ResourceStatus::Missing);

        // Relocate repairs the reference back to Detected (awaiting re-verify).
        let repaired = store
            .relocate_reference(&entry.id, &p2.to_string_lossy())
            .unwrap();
        assert_eq!(repaired.status, ResourceStatus::Detected);
        assert_eq!(repaired.path, p2.to_string_lossy());
        assert!(repaired.verified_at_epoch_secs.is_none());
        assert!(repaired.version.is_none());
        let stale = ResourceVerifyResult {
            id: entry.id.clone(),
            ok: true,
            status: ResourceStatus::Valid,
            version: Some("old".into()),
            message: String::new(),
            elapsed_ms: 100,
        };
        assert!(store.apply_probe_result(&entry.path, &stale).is_err());
        assert_eq!(store.resources[0].status, ResourceStatus::Detected);

        std::fs::write(&p1, b"another").unwrap();
        let other = store
            .add_reference(None, entry.kind, entry.origin, &p1.to_string_lossy(), None, false)
            .unwrap();
        assert!(store
            .relocate_reference(&other.id, &p2.to_string_lossy())
            .is_err());
        assert_eq!(store.resources[1].path, p1.to_string_lossy());
        store.remove_reference(&entry.id);
        let added = store
            .add_reference(None, entry.kind, entry.origin, &p2.to_string_lossy(), None, true)
            .unwrap();
        assert_ne!(other.id, added.id);
        assert!(!store.resources[0].active);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probes_drain_both_pipes_and_enforce_timeout() {
        use std::time::Duration;
        let mut verbose = std::process::Command::new("sh");
        verbose.args(["-c", "head -c 1048576 /dev/zero >&2 && head -c 1048576 /dev/zero"]);
        let (_, ok, stdout, stderr) = exec_probe_cmd(verbose, Duration::from_secs(5)).await.unwrap();
        assert!(ok);
        assert_eq!((stdout.len(), stderr.len()), (1048576, 1048576));

        let mut slow = std::process::Command::new("sleep");
        slow.arg("5");
        let err = exec_probe_cmd(slow, Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(err.contains("超时"));
    }

    #[test]
    fn format_mismatch_is_strictly_rejected() {
        assert!(validate_engine_model_compat(TranscriptionEngineKind::WhisperCpp, ResourceFormat::PyTorchPt).is_err());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::FasterWhisper, ResourceFormat::Onnx).is_err());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::OpenAiWhisper, ResourceFormat::Ggml).is_err());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::SenseVoice, ResourceFormat::CTranslate2).is_err());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::WhisperCpp, ResourceFormat::Ggml).is_ok());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::FasterWhisper, ResourceFormat::CTranslate2).is_ok());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::SenseVoice, ResourceFormat::Onnx).is_ok());
        assert!(validate_engine_model_compat(TranscriptionEngineKind::OpenAiWhisper, ResourceFormat::PyTorchPt).is_ok());
    }

    #[test]
    fn scoped_scanner_finds_models_and_filters_referenced_resources() {
        let dir = tempfile::tempdir().unwrap();
        let ggml = dir.path().join("ggml-base.bin");
        std::fs::write(&ggml, b"ggml-bytes").unwrap();
        let ct2 = dir.path().join("faster-whisper-small");
        std::fs::create_dir_all(&ct2).unwrap();
        std::fs::write(ct2.join("model.bin"), b"ct2").unwrap();
        std::fs::write(ct2.join("config.json"), b"{}").unwrap();
        let sv = dir.path().join("sense-voice-int8.onnx");
        std::fs::write(&sv, b"onnx").unwrap();

        let mut store = LocalResourceStore::default();
        let cands = scan_local_resources_filtered(&[dir.path().to_path_buf()], &store);
        assert!(cands.iter().any(|c| c.kind == ResourceKind::WhisperCppModel));
        assert!(cands.iter().any(|c| c.kind == ResourceKind::FasterWhisperModel));
        assert!(cands.iter().any(|c| c.kind == ResourceKind::SenseVoiceModel));

        // Reference GGML -> must disappear from filtered candidates immediately.
        let entry = store
            .add_reference(
                None,
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &ggml.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        let after_add = scan_local_resources_filtered(&[dir.path().to_path_buf()], &store);
        assert!(!after_add.iter().any(|c| c.kind == ResourceKind::WhisperCppModel));

        // Dereference -> must be allowed back into candidates!
        store.remove_reference(&entry.id).unwrap();
        let after_rm = scan_local_resources_filtered(&[dir.path().to_path_buf()], &store);
        assert!(after_rm.iter().any(|c| c.kind == ResourceKind::WhisperCppModel));
    }

    #[test]
    fn windows_apps_python_stubs_rejected_and_envs_classified() {
        assert!(is_windows_apps_python_stub(
            r"C:\Users\alice\AppData\Local\Microsoft\WindowsApps\python.exe"
        ));
        assert!(is_windows_apps_python_stub(
            r"C:/Users/alice/AppData/Local/Microsoft/WindowsApps/python3.12.exe"
        ));
        assert!(!is_windows_apps_python_stub(r"C:\Python312\python.exe"));

        let mut store = LocalResourceStore::default();
        let err = store.add_reference(
            None,
            ResourceKind::FasterWhisperPython,
            ResourceOrigin::ExternalEngine,
            r"C:\Users\alice\AppData\Local\Microsoft\WindowsApps\python.exe",
            None,
            true,
        );
        assert!(err.is_err());

        let td = tempfile::tempdir().unwrap();
        let venv = td.path().join(".venv");
        std::fs::create_dir_all(venv.join("bin")).unwrap();
        std::fs::write(venv.join("pyvenv.cfg"), b"home = /usr/bin\n").unwrap();
        let py = venv.join("bin").join("python3");
        assert!(classify_python_env(&py).contains("venv"));

        let uv_py = Path::new("/home/u/.local/share/uv/python/cpython-3.12/bin/python3");
        assert!(classify_python_env(uv_py).contains("uv"));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_and_alias_dedup_keeps_distinct_versions() {
        let dir = tempfile::tempdir().unwrap();
        let m1 = dir.path().join("ggml-tiny.bin");
        let m2 = dir.path().join("ggml-base.bin");
        std::fs::write(&m1, b"tiny-bytes").unwrap();
        std::fs::write(&m2, b"base-bytes").unwrap();
        let sym = dir.path().join("ggml-tiny-alias.bin");
        std::os::unix::fs::symlink(&m1, &sym).unwrap();

        let mut store = LocalResourceStore::default();
        let (_, c1) = store
            .add_reference_dedup(
                None,
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &m1.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert!(c1);
        // Symlink pointing to identical file MUST dedup.
        let (_, c_sym) = store
            .add_reference_dedup(
                None,
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &sym.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert!(!c_sym);
        assert_eq!(store.resources.len(), 1);

        // Distinct version MUST be kept.
        let (_, c2) = store
            .add_reference_dedup(
                None,
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &m2.to_string_lossy(),
                None,
                false,
            )
            .unwrap();
        assert!(c2);
        assert_eq!(store.resources.len(), 2);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn ytdlp_39kb_launcher_is_flagged_and_verified_by_real_execution() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();

        // Broken ~39 KB launcher stub
        let broken = dir.path().join("yt-dlp");
        let mut content = "#!/bin/sh\necho 'missing python venv' >&2\nexit 127\n".to_string();
        content.push_str(&"#".repeat(39_000));
        std::fs::write(&broken, content).unwrap();
        let mut perms = std::fs::metadata(&broken).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&broken, perms).unwrap();

        let mut store = LocalResourceStore::default();
        let entry = store
            .add_reference(
                None,
                ResourceKind::YtDlp,
                ResourceOrigin::ExternalEngine,
                &broken.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert!(entry.is_launcher_stub);
        assert_eq!(entry.status, ResourceStatus::Detected);

        let res = verify_local_resource(entry.clone()).await;
        assert!(!res.ok);
        assert_eq!(res.status, ResourceStatus::Invalid);
        assert!(res.message.contains("39 KB") || res.message.contains("启动器"));

        // Working mock yt-dlp
        let good = dir.path().join("yt-dlp-ok");
        std::fs::write(&good, "#!/bin/sh\necho '2026.12.01'\n").unwrap();
        let mut perms2 = std::fs::metadata(&good).unwrap().permissions();
        perms2.set_mode(0o755);
        std::fs::set_permissions(&good, perms2).unwrap();
        let good_entry = store
            .add_reference(
                None,
                ResourceKind::YtDlp,
                ResourceOrigin::ExternalEngine,
                &good.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        let good_res = verify_local_resource(good_entry).await;
        assert!(good_res.ok, "unexpected err: {}", good_res.message);
        assert_eq!(good_res.status, ResourceStatus::Valid);
        assert_eq!(good_res.version.as_deref(), Some("2026.12.01"));
    }

    #[test]
    fn synthetic_test_wav_has_valid_riff_header() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("test.wav");
        write_synthetic_test_wav(&wav, 500).unwrap();
        let bytes = std::fs::read(&wav).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(bytes.len(), 44 + 16_000);
    }

    #[tokio::test]
    async fn real_test_transcribe_runs_mock_cli_and_reports_format_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let wrong_model = dir.path().join("model.pt");
        std::fs::write(&wrong_model, b"pt").unwrap();

        // Format mismatch MUST fail cleanly before spawning any process.
        let mismatch = run_test_transcribe(TestTranscribeRequest {
            engine: TranscriptionEngineKind::WhisperCpp,
            device: ComputeDevice::Cpu,
            runtime_path: None,
            model_path: wrong_model.to_string_lossy().to_string(),
            tokens_path: None,
            audio_path: None,
            timeout_secs: 10,
        })
        .await;
        assert!(!mismatch.ok);
        assert!(mismatch.error.unwrap_or_default().contains("格式不兼容"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = dir.path().join("mock-whisper-cli.sh");
            std::fs::write(&script, "#!/bin/sh\necho '测试转写输出成功'\n").unwrap();
            let mut perms = std::fs::metadata(&script).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&script, perms).unwrap();
            let ggml = dir.path().join("ggml-tiny.bin");
            std::fs::write(&ggml, b"ggml").unwrap();

            let res = run_test_transcribe(TestTranscribeRequest {
                engine: TranscriptionEngineKind::WhisperCpp,
                device: ComputeDevice::Cpu,
                runtime_path: Some(script.to_string_lossy().to_string()),
                model_path: ggml.to_string_lossy().to_string(),
                tokens_path: None,
                audio_path: None,
                timeout_secs: 10,
            })
            .await;
            assert!(res.ok, "unexpected err: {:?}", res.error);
            assert!(res.output_preview.contains("测试转写输出成功"));
        }
    }
}
