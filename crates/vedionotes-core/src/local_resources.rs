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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    Valid,
    Missing,
    Invalid,
    Unchecked,
}

impl ResourceStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Valid => "可用",
            Self::Missing => "路径失效",
            Self::Invalid => "格式不兼容",
            Self::Unchecked => "待检测",
        }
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
    pub version: Option<String>,
    pub size_bytes: Option<u64>,
    pub hardware_support: String,
    pub compatible: bool,
    pub compatibility_note: String,
    pub source_label: String,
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
        let p = Self::path(app_data_dir);
        let Ok(bytes) = std::fs::read(&p) else {
            return Self::default();
        };
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|s| s.schema_version == 1)
            .unwrap_or_default()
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
        let trimmed = raw_path.trim().trim_matches('"');
        if trimmed.is_empty() {
            return Err(AppError::new(
                "local_resource_empty_path",
                "路径或服务地址不能为空。",
                "请选择文件、目录或输入有效的 HTTP 地址。",
            ));
        }

        let (format, status, size_bytes, hw) = inspect_resource_path(kind, origin, trimmed);
        if status == ResourceStatus::Invalid {
            return Err(AppError::new(
                "local_resource_invalid",
                format!("所选资源与「{}」不兼容。", kind.label_zh()),
                format!("预期格式：{}，当前识别：{}。", expected_format_label(kind), format.label_zh()),
            ));
        }

        if let Some(existing) = self
            .resources
            .iter_mut()
            .find(|r| r.kind == kind && r.path == trimmed)
        {
            existing.status = status;
            existing.size_bytes = size_bytes;
            existing.format = format;
            existing.last_checked_epoch_secs = now_epoch_secs();
            if let Some(n) = note {
                existing.note = Some(n);
            }
            if set_active {
                let id = existing.id.clone();
                let k = existing.kind;
                let out = existing.clone();
                for r in &mut self.resources {
                    if r.kind == k {
                        r.active = r.id == id;
                    }
                }
                return Ok(out);
            }
            return Ok(existing.clone());
        }

        let now = now_epoch_secs();
        let display_name = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| derive_display_name(kind, trimmed));
        let id = format!("res-{}-{now}-{}", kind_slug(kind), self.resources.len() + 1);
        if set_active {
            for r in &mut self.resources {
                if r.kind == kind {
                    r.active = false;
                }
            }
        }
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
            note,
            added_at_epoch_secs: now,
            last_checked_epoch_secs: now,
        };
        self.resources.push(entry.clone());
        Ok(entry)
    }

    /// Dereference a resource entry ONLY — NEVER deletes or touches the underlying file!
    pub fn remove_reference(&mut self, id: &str) -> Option<LocalResourceEntry> {
        let idx = self.resources.iter().position(|r| r.id == id)?;
        let removed = self.resources.remove(idx);
        if removed.active {
            if let Some(next) = self
                .resources
                .iter_mut()
                .find(|r| r.kind == removed.kind && r.status == ResourceStatus::Valid)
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
        let item = self.resources.iter_mut().find(|r| r.id == id).ok_or_else(|| {
            AppError::new(
                "local_resource_not_found",
                "未找到需要修复的资源引用。",
                "请刷新列表。",
            )
        })?;
        let (format, status, size_bytes, hw) = inspect_resource_path(item.kind, item.origin, trimmed);
        if status == ResourceStatus::Invalid {
            return Err(AppError::new(
                "local_resource_invalid",
                format!("新路径与「{}」不兼容。", item.kind.label_zh()),
                format!("预期格式：{}。", expected_format_label(item.kind)),
            ));
        }
        item.path = trimmed.to_string();
        item.format = format;
        item.status = status;
        item.size_bytes = size_bytes;
        item.hardware_support = hw;
        item.last_checked_epoch_secs = now_epoch_secs();
        Ok(item.clone())
    }

    /// Refresh health status of every registered resource (never executes binaries, never modifies files).
    pub fn refresh_statuses(&mut self) -> usize {
        let now = now_epoch_secs();
        let mut broken = 0;
        for r in &mut self.resources {
            let (fmt, st, sz, hw) = inspect_resource_path(r.kind, r.origin, &r.path);
            r.format = fmt;
            r.status = st;
            if sz.is_some() {
                r.size_bytes = sz;
            }
            if !hw.is_empty() {
                r.hardware_support = hw;
            }
            r.last_checked_epoch_secs = now;
            if st != ResourceStatus::Valid {
                broken += 1;
            }
        }
        broken
    }

    /// Active valid path for a given resource kind (if any).
    pub fn active_path(&self, kind: ResourceKind) -> Option<PathBuf> {
        self.resources
            .iter()
            .find(|r| r.kind == kind && r.active && r.status == ResourceStatus::Valid && r.origin != ResourceOrigin::ExternalHttp)
            .map(|r| PathBuf::from(&r.path))
    }

    /// Sync active external sidecar binary overrides into the process-wide lookup table used by `resolve_sidecar_binary`.
    pub fn sync_global_overrides(&self) {
        let mut map = BTreeMap::new();
        for r in &self.resources {
            if !r.active || r.status != ResourceStatus::Valid {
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

/// Inspect a path/URL purely via filesystem metadata (NO binary execution!).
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

    match kind {
        ResourceKind::WhisperCppModel => {
            if p.is_file() && (ext == "bin" || ext == "gguf") {
                (ResourceFormat::Ggml, ResourceStatus::Valid, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::OpenAiWhisperModel => {
            if p.is_file() && ext == "pt" {
                (ResourceFormat::PyTorchPt, ResourceStatus::Valid, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::FasterWhisperModel => {
            if p.is_dir() && p.join("model.bin").is_file() && p.join("config.json").is_file() {
                (ResourceFormat::CTranslate2, ResourceStatus::Valid, size_bytes, "CPU / CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::SenseVoiceModel => {
            if p.is_file() && ext == "onnx" {
                (ResourceFormat::Onnx, ResourceStatus::Valid, size_bytes, "CPU".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::SenseVoiceTokens => {
            if p.is_file() && ext == "txt" {
                (ResourceFormat::Tokens, ResourceStatus::Valid, size_bytes, "CPU".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::OpenAiWhisperPython | ResourceKind::FasterWhisperPython => {
            if p.is_file() && (fname.contains("python") || ext == "exe") {
                (ResourceFormat::PythonEnv, ResourceStatus::Valid, size_bytes, "取决于 PyTorch/CT2".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::CudaRuntime => {
            if p.is_dir() || ext == "dll" || ext == "so" || fname.contains("cudart") || fname.contains("cublas") {
                (ResourceFormat::CudaLib, ResourceStatus::Valid, size_bytes, "NVIDIA CUDA".into())
            } else {
                (detect_format_from_path(p), ResourceStatus::Invalid, size_bytes, "不兼容".into())
            }
        }
        ResourceKind::WhisperCppCli
        | ResourceKind::SenseVoiceRuntime
        | ResourceKind::Ffmpeg
        | ResourceKind::YtDlp => {
            if p.is_file() {
                (ResourceFormat::Executable, ResourceStatus::Valid, size_bytes, "本机".into())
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

/// Safe scoped discovery: scans ONLY `PATH`, common install dirs, Hugging Face cache,
/// Whisper cache, and explicit `user_dirs`. NEVER scans the full disk and NEVER executes unknown binaries.
pub fn scan_local_resources(user_dirs: &[PathBuf]) -> Vec<DiscoveredResourceCandidate> {
    let mut found = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    let mut push_unique = |cand: DiscoveredResourceCandidate| {
        if seen_paths.insert(cand.path.clone()) {
            found.push(cand);
        }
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
                if candidate.is_file() {
                    let size = std::fs::metadata(&candidate).ok().map(|m| m.len());
                    push_unique(DiscoveredResourceCandidate {
                        name: (*bin).to_string(),
                        kind: *kind,
                        origin: ResourceOrigin::ExternalEngine,
                        format: *fmt,
                        path: candidate.to_string_lossy().to_string(),
                        version: None,
                        size_bytes: size,
                        hardware_support: (*hw).to_string(),
                        compatible: true,
                        compatibility_note: "来自 PATH 环境变量（未执行程序）".into(),
                        source_label: "PATH".into(),
                    });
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
                version: None,
                size_bytes: None,
                hardware_support: "NVIDIA CUDA".into(),
                compatible: true,
                compatibility_note: "检测到 CUDA 运行库文件".into(),
                source_label: "常见安装目录".into(),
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
            version: None,
            size_bytes: dir_size_shallow(dir),
            hardware_support: "CPU / CUDA".into(),
            compatible: true,
            compatibility_note: "检测到 CTranslate2 模型目录（model.bin + config.json）".into(),
            source_label: source_label.to_string(),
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
                version: None,
                size_bytes: size,
                hardware_support: "CPU / CUDA".into(),
                compatible: true,
                compatibility_note: "兼容 whisper.cpp GGML 模型格式".into(),
                source_label: source_label.to_string(),
            });
        } else if lower.ends_with(".pt") && size.unwrap_or(0) > 1_000_000 {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::OpenAiWhisperModel,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::PyTorchPt,
                path: p.to_string_lossy().to_string(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU / CUDA".into(),
                compatible: true,
                compatibility_note: "兼容 OpenAI Whisper PyTorch 权重".into(),
                source_label: source_label.to_string(),
            });
        } else if lower.ends_with(".onnx") && lower.contains("sense") {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::SenseVoiceModel,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::Onnx,
                path: p.to_string_lossy().to_string(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU".into(),
                compatible: true,
                compatibility_note: "兼容 SenseVoice sherpa-onnx 模型".into(),
                source_label: source_label.to_string(),
            });
        } else if lower == "tokens.txt" {
            push(DiscoveredResourceCandidate {
                name: fname,
                kind: ResourceKind::SenseVoiceTokens,
                origin: ResourceOrigin::ExternalFile,
                format: ResourceFormat::Tokens,
                path: p.to_string_lossy().to_string(),
                version: None,
                size_bytes: size,
                hardware_support: "CPU".into(),
                compatible: true,
                compatibility_note: "SenseVoice 词表文件".into(),
                source_label: source_label.to_string(),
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

async fn exec_and_capture(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
    engine: TranscriptionEngineKind,
    device: ComputeDevice,
    start: Instant,
) -> TestTranscribeResult {
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let join = tokio::task::spawn_blocking(move || {
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return Err(format!("无法启动引擎程序：{e}")),
        };
        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    return child
                        .wait_with_output()
                        .map_err(|e| format!("读取进程输出失败：{e}"));
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(format!("测试转写超时（>{} 秒）", timeout.as_secs()));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                Err(e) => return Err(format!("等待进程失败：{e}")),
            }
        }
    })
    .await;

    let elapsed_ms = start.elapsed().as_millis() as u64;
    match join {
        Ok(Ok(out)) => {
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
        Ok(Err(msg)) => TestTranscribeResult {
            ok: false,
            engine,
            device,
            elapsed_ms,
            output_preview: String::new(),
            error: Some(msg),
        },
        Err(e) => TestTranscribeResult {
            ok: false,
            engine,
            device,
            elapsed_ms,
            output_preview: String::new(),
            error: Some(format!("后台任务异常：{e}")),
        },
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
        let entry = store
            .add_reference(
                Some("我的本地 GGML".into()),
                ResourceKind::WhisperCppModel,
                ResourceOrigin::ExternalFile,
                &ext_model.to_string_lossy(),
                None,
                true,
            )
            .unwrap();
        assert_eq!(entry.status, ResourceStatus::Valid);
        assert_eq!(entry.format, ResourceFormat::Ggml);
        store.save(app_dir.path()).unwrap();

        // Reload & dereference
        let mut reloaded = LocalResourceStore::load(app_dir.path());
        assert_eq!(reloaded.resources.len(), 1);
        reloaded.remove_reference(&entry.id).unwrap();
        reloaded.save(app_dir.path()).unwrap();

        // External file MUST still exist and be byte-for-byte identical!
        assert!(ext_model.is_file());
        assert_eq!(std::fs::read(&ext_model).unwrap(), original_bytes);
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
        assert_eq!(entry.status, ResourceStatus::Valid);

        // Simulate user moving the file.
        std::fs::rename(&p1, &p2).unwrap();
        assert_eq!(store.refresh_statuses(), 1);
        assert_eq!(store.resources[0].status, ResourceStatus::Missing);

        // Relocate repairs the reference.
        let repaired = store
            .relocate_reference(&entry.id, &p2.to_string_lossy())
            .unwrap();
        assert_eq!(repaired.status, ResourceStatus::Valid);
        assert_eq!(repaired.path, p2.to_string_lossy());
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
    fn scoped_scanner_finds_models_in_user_dirs_without_executing_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let ggml = dir.path().join("ggml-base.bin");
        std::fs::write(&ggml, b"ggml-bytes").unwrap();
        let ct2 = dir.path().join("faster-whisper-small");
        std::fs::create_dir_all(&ct2).unwrap();
        std::fs::write(ct2.join("model.bin"), b"ct2").unwrap();
        std::fs::write(ct2.join("config.json"), b"{}").unwrap();
        let sv = dir.path().join("sense-voice-int8.onnx");
        std::fs::write(&sv, b"onnx").unwrap();

        let candidates = scan_local_resources(&[dir.path().to_path_buf()]);
        assert!(candidates.iter().any(|c| c.kind == ResourceKind::WhisperCppModel));
        assert!(candidates.iter().any(|c| c.kind == ResourceKind::FasterWhisperModel));
        assert!(candidates.iter().any(|c| c.kind == ResourceKind::SenseVoiceModel));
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
