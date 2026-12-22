//! Platform- and UI-agnostic event sink replacing Tauri's IPC emitter.

use std::path::Path;
use std::sync::Mutex;

use crate::cuda_runtime::CudaRuntimeDownloadProgress;
use crate::domain::{AppError, DistillationResult, ProviderFallbackEvent, TaskProgress};
use crate::local_models::LocalModelDownloadProgress;
use crate::note_styles::NoteStylesState;
use crate::sensevoice_models::SenseVoiceDownloadProgress;
use crate::storage_migration::StorageMigrationProgress;

/// Typed event channel emitted by background tasks in `vedionotes-core`.
pub trait EventSink: Send + Sync {
    fn task_progress(&self, _task_id: &str, _progress: &TaskProgress) {}
    fn task_complete(&self, _task_id: &str, _result: &DistillationResult) {}
    fn task_error(&self, _task_id: &str, _error: &AppError) {}
    fn provider_fallback(&self, _task_id: &str, _event: &ProviderFallbackEvent) {}
    fn local_model_download(&self, _progress: &LocalModelDownloadProgress) {}
    fn cuda_runtime_download(&self, _progress: &CudaRuntimeDownloadProgress) {}
    fn sensevoice_download(&self, _progress: &SenseVoiceDownloadProgress) {}
    fn storage_migration_progress(&self, _progress: &StorageMigrationProgress) {}
    fn notes_changed(&self, _reason: &str, _note_id: Option<i64>) {}
    fn note_styles_changed(&self, _state: &NoteStylesState) {}
    fn open_path(&self, _path: &Path) -> Result<(), AppError> {
        Err(AppError::new(
            "open_path_unsupported",
            "当前运行环境未绑定系统文件打开器。",
            "请手动在文件管理器中打开目标路径。",
        ))
    }
}

/// No-op sink for headless/CLI/unit-test runs.
pub struct NoopEventSink;

impl EventSink for NoopEventSink {}

/// Recording sink used in tests.
#[derive(Default)]
pub struct RecordingEventSink {
    pub fallback_events: Mutex<Vec<(String, ProviderFallbackEvent)>>,
    pub progress_events: Mutex<Vec<(String, TaskProgress)>>,
    pub notes_changed_reasons: Mutex<Vec<(String, Option<i64>)>>,
}

impl RecordingEventSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EventSink for RecordingEventSink {
    fn task_progress(&self, task_id: &str, progress: &TaskProgress) {
        if let Ok(mut guard) = self.progress_events.lock() {
            guard.push((task_id.to_string(), progress.clone()));
        }
    }

    fn provider_fallback(&self, task_id: &str, event: &ProviderFallbackEvent) {
        if let Ok(mut guard) = self.fallback_events.lock() {
            guard.push((task_id.to_string(), event.clone()));
        }
    }

    fn notes_changed(&self, reason: &str, note_id: Option<i64>) {
        if let Ok(mut guard) = self.notes_changed_reasons.lock() {
            guard.push((reason.to_string(), note_id));
        }
    }
}
