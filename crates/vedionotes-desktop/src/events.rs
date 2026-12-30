//! Cross-thread EventSink and cross-platform CredentialBackend adapters bridging
//! `vedionotes-core` and Rune's UI thread / OS shell.

use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use rune::Waker;
use vedionotes_core::ai_capabilities::{LocalAgentResult, SearchHit, WebSearchResult};
use vedionotes_core::app_update::AppUpdateInfo;
use vedionotes_core::capability_store::CapabilitySettings;
use vedionotes_core::commands::{
    CapabilityStatus, CapabilityTestResult, DownloadCookieStatus, LocalAgentDetection,
};
use vedionotes_core::credential_store::{CredentialBackend, CredentialBackendError};
use vedionotes_core::cuda_runtime::{CudaRuntimeDownloadProgress, CudaRuntimeStatus};
use vedionotes_core::data_management::{
    AboutSnapshot, CacheUsage, ExportPreferences, LogDescriptor, LogTail,
};
use vedionotes_core::domain::{
    AppError, DistillationResult, ProfileTestResult, ProviderFallbackEvent, TaskProgress,
};
use vedionotes_core::events::EventSink;
use vedionotes_core::history_store::{HistoryEntry, LibraryEntry, LibrarySnapshot, NoteChatTurn};
use vedionotes_core::local_models::{LocalModelDownloadProgress, LocalModelStatus};
use vedionotes_core::note_styles::{NoteStylePrompt, NoteStylesState};
use vedionotes_core::preferences::AppPreferences;
use vedionotes_core::profiles::AppProfiles;
use vedionotes_core::provider_catalog::SummaryProviderCatalogEntry;
use vedionotes_core::sensevoice_models::{SenseVoiceDownloadProgress, SenseVoiceModelId, SenseVoiceStatus};
use vedionotes_core::storage_layout::StorageLayoutSnapshot;
use vedionotes_core::storage_migration::{StorageMigrationPlan, StorageMigrationProgress};
use vedionotes_core::task_store::{HomeSnapshot, TaskRecord, TaskRetryRequest};

/// Messages sent from background Tokio/blocking tasks to Rune's UI `poll`.
pub enum CoreEvent {
    SnapshotLoaded {
        home: Result<HomeSnapshot, AppError>,
        history: Result<Vec<HistoryEntry>, AppError>,
        tasks: Result<Vec<TaskRecord>, AppError>,
        profiles: Result<AppProfiles, AppError>,
        preferences: Result<AppPreferences, AppError>,
        note_styles: Result<NoteStylesState, AppError>,
        storage: StorageLayoutSnapshot,
    },
    HomeAndTasksRefreshed {
        home: Result<HomeSnapshot, AppError>,
        tasks: Result<Vec<TaskRecord>, AppError>,
    },
    TasksRefreshed(Result<Vec<TaskRecord>, AppError>),
    LibraryRefreshed(Result<LibrarySnapshot, AppError>),
    HistoryMarkdownLoaded {
        id: i64,
        result: Result<String, AppError>,
    },
    HistoryDetailLoaded(Result<HistoryEntry, AppError>),
    NoteOpened {
        id: i64,
        result: Result<LibraryEntry, AppError>,
    },
    NoteChatLoaded {
        history_id: i64,
        result: Result<Vec<NoteChatTurn>, AppError>,
    },
    NoteChatCompleted {
        history_id: i64,
        result: Result<Vec<NoteChatTurn>, AppError>,
    },
    NoteActionDone {
        toast: String,
        error: Option<AppError>,
    },
    TaskRetryReady(Result<TaskRetryRequest, AppError>),
    TaskProgress {
        task_id: String,
        progress: TaskProgress,
    },
    TaskComplete {
        task_id: String,
        result: DistillationResult,
    },
    TaskError {
        task_id: String,
        error: AppError,
    },
    ProviderFallback {
        task_id: String,
        event: ProviderFallbackEvent,
    },
    ProfilesLoaded(Result<AppProfiles, AppError>),
    CatalogLoaded(Result<Vec<SummaryProviderCatalogEntry>, AppError>),
    ModelServicesLoaded(Result<vedionotes_core::commands::ModelServicesSnapshot, AppError>),
    ProviderModelsFetched(vedionotes_core::commands::CachedDiscoveryResult),
    ProviderCacheUpdated(Result<vedionotes_core::model_services::ModelCacheStore, AppError>),
    ProviderCredSaved {
        provider_id: String,
        result: Result<bool, AppError>,
    },
    ConnectionTestDone { request_id: u64, result: ProfileTestResult },
    ProfileTestDone(Result<ProfileTestResult, AppError>),
    #[allow(dead_code)]
    ModelsDiscovered(Result<Vec<String>, AppError>),
    CredentialPresence { check: u64, summary: Option<bool>, asr: Option<bool> },
    TtsCredentialPresence(Option<bool>),
    SetupSaved(crate::state::SetupTarget),
    CredentialRevealed {
        label: String,
        result: Result<String, AppError>,
    },
    PreferencesLoaded(Result<AppPreferences, AppError>),
    ExportPreferencesRestored(Result<ExportPreferences, AppError>),
    NoteStylesLoaded(Result<NoteStylesState, AppError>),
    BuiltinNoteStyleDefaultLoaded {
        id: String,
        result: Result<NoteStylePrompt, AppError>,
    },
    LocalModelsLoaded(Result<Vec<LocalModelStatus>, AppError>),
    LocalModelProgress(LocalModelDownloadProgress),
    LocalModelActionDone(Result<(), AppError>, String),
    CudaStatusLoaded(Result<CudaRuntimeStatus, AppError>),
    CudaProgress(CudaRuntimeDownloadProgress),
    CudaActionDone(Result<(), AppError>, String),
    SenseVoiceStatusLoaded(Result<SenseVoiceStatus, AppError>),
    SenseVoiceSelectionSaved(SenseVoiceModelId, Result<SenseVoiceStatus, AppError>),
    SenseVoiceProgress(SenseVoiceDownloadProgress),
    SenseVoiceActionDone(Result<(), AppError>, String),
    LocalResourcesLoaded(Result<vedionotes_core::local_resources::LocalResourceStore, AppError>),
    LocalResourcesScanned {
        candidates: Vec<vedionotes_core::local_resources::DiscoveredResourceCandidate>,
        silent: bool,
    },
    LocalResourceActionDone {
        store: Result<vedionotes_core::local_resources::LocalResourceStore, AppError>,
        toast: String,
        busy_key: Option<String>,
        rescan_silent: bool,
    },
    LocalResourceVerified {
        result: vedionotes_core::local_resources::ResourceVerifyResult,
        store: Result<vedionotes_core::local_resources::LocalResourceStore, AppError>,
    },
    TestTranscribeDone(vedionotes_core::local_resources::TestTranscribeResult),
    ProviderProfileDeleted(Result<AppProfiles, AppError>),
    CapabilitiesLoaded {
        settings: Result<CapabilitySettings, AppError>,
        status: Result<CapabilityStatus, AppError>,
        agents: Vec<LocalAgentDetection>,
    },
    CapabilityTestDone(String, Result<CapabilityTestResult, AppError>),
    NoteIndexed(Result<(), AppError>),
    SemanticSearchDoneTracked {
        request_id: u64,
        query: String,
        result: Result<Vec<SearchHit>, AppError>,
    },
    WebSearchDone(Result<Vec<WebSearchResult>, AppError>),
    AttachmentReady {
        task_id: String,
        kind: crate::state::library::AttachmentKind,
        request_id: u64,
        result: Result<String, AppError>,
    },
    LocalAgentRunDone(Result<LocalAgentResult, AppError>),
    CookieStatusLoaded(Option<DownloadCookieStatus>),
    CacheUsageLoaded(Result<CacheUsage, AppError>),
    LogsLoaded(Result<Vec<LogDescriptor>, AppError>),
    LogTailLoaded(Result<LogTail, AppError>),
    AboutLoaded(Result<AboutSnapshot, AppError>),
    UpdateChecked(Result<AppUpdateInfo, AppError>),
    StorageLayoutLoaded(StorageLayoutSnapshot),
    LegacyStorageMigrationLoaded(Result<Option<StorageMigrationPlan>, AppError>),
    StorageMigrationPlan(Result<Option<StorageMigrationPlan>, AppError>),
    StorageMigrationProgress(StorageMigrationProgress),
    StorageMigrationFinished(Result<(), AppError>),
    StorageMigrationCancelled(Result<(), AppError>),
    LegacyCredentialMigrationChecked(bool),
    #[allow(dead_code)]
    NotesChanged(String, Option<i64>),
    NoteStylesChanged(NoteStylesState),
    Toast {
        message: String,
        is_error: bool,
    },
    ExportDone(Result<String, AppError>),
    CopyDone(Result<String, AppError>),
}

/// Forwards `vedionotes-core` events straight into Rune's frame waker queue.
pub struct RuneEventSink {
    tx: Sender<CoreEvent>,
    waker: Waker,
}

impl RuneEventSink {
    pub fn new(tx: Sender<CoreEvent>, waker: Waker) -> Arc<Self> {
        Arc::new(Self { tx, waker })
    }

    fn send(&self, event: CoreEvent) {
        if self.tx.send(event).is_ok() {
            (self.waker)();
        }
    }
}

impl EventSink for RuneEventSink {
    fn task_progress(&self, task_id: &str, progress: &TaskProgress) {
        self.send(CoreEvent::TaskProgress {
            task_id: task_id.to_string(),
            progress: progress.clone(),
        });
    }

    fn task_complete(&self, task_id: &str, result: &DistillationResult) {
        self.send(CoreEvent::TaskComplete {
            task_id: task_id.to_string(),
            result: result.clone(),
        });
    }

    fn task_error(&self, task_id: &str, error: &AppError) {
        self.send(CoreEvent::TaskError {
            task_id: task_id.to_string(),
            error: error.clone(),
        });
    }

    fn provider_fallback(&self, task_id: &str, event: &ProviderFallbackEvent) {
        self.send(CoreEvent::ProviderFallback {
            task_id: task_id.to_string(),
            event: event.clone(),
        });
    }

    fn local_model_download(&self, progress: &LocalModelDownloadProgress) {
        self.send(CoreEvent::LocalModelProgress(progress.clone()));
    }

    fn cuda_runtime_download(&self, progress: &CudaRuntimeDownloadProgress) {
        self.send(CoreEvent::CudaProgress(progress.clone()));
    }

    fn sensevoice_download(&self, progress: &SenseVoiceDownloadProgress) {
        self.send(CoreEvent::SenseVoiceProgress(progress.clone()));
    }

    fn storage_migration_progress(&self, progress: &StorageMigrationProgress) {
        self.send(CoreEvent::StorageMigrationProgress(progress.clone()));
    }

    fn notes_changed(&self, reason: &str, note_id: Option<i64>) {
        self.send(CoreEvent::NotesChanged(reason.to_string(), note_id));
    }

    fn note_styles_changed(&self, state: &NoteStylesState) {
        self.send(CoreEvent::NoteStylesChanged(state.clone()));
    }

    fn open_path(&self, path: &Path) -> Result<(), AppError> {
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("explorer").arg(path).spawn();
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(path).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let status = std::process::Command::new("xdg-open").arg(path).spawn();

        status.map(|_| ()).map_err(|error| {
            AppError::new(
                "open_path_failed",
                format!("无法打开指定位置: {error}"),
                "请在文件管理器中手动打开该路径。",
            )
        })
    }
}

/// Reveal a file or directory in the OS file manager WITHOUT executing the target file.
/// - Windows: `explorer /select,<file>` (or `explorer <dir>` for directories)
/// - macOS: `open -R <file>` (or `open <dir>` for directories)
/// - Linux: `xdg-open <parent_dir>` (or `xdg-open <dir>` for directories)
pub fn reveal_in_folder(path: &Path) -> Result<(), AppError> {
    let target_dir = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    #[cfg(target_os = "windows")]
    let status = {
        let mut cmd = std::process::Command::new("explorer");
        if path.is_file() {
            cmd.arg(format!("/select,{}", path.display()));
        } else {
            cmd.arg(target_dir);
        }
        cmd.spawn()
    };
    #[cfg(target_os = "macos")]
    let status = {
        let mut cmd = std::process::Command::new("open");
        if path.is_file() {
            cmd.arg("-R").arg(path);
        } else {
            cmd.arg(target_dir);
        }
        cmd.spawn()
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = std::process::Command::new("xdg-open").arg(target_dir).spawn();

    status.map(|_| ()).map_err(|error| {
        AppError::new(
            "reveal_folder_failed",
            format!("无法打开所在目录：{error}"),
            "请手动复制路径并在文件管理器中打开。",
        )
    })
}

/// Cross-platform credential store backed by `rune::credentials::Credentials::system()`.
/// Automatically switches to an isolated in-memory store during headless runs / tests.
pub struct RuneCredentialBackend {
    creds: rune::credentials::Credentials,
    is_memory: bool,
}

impl RuneCredentialBackend {
    #[cfg(not(windows))]
    pub fn system() -> Self {
        Self {
            creds: rune::credentials::Credentials::system(),
            is_memory: false,
        }
    }

    #[allow(dead_code)]
    pub fn memory() -> Self {
        Self {
            creds: rune::credentials::Credentials::memory(),
            is_memory: true,
        }
    }
}

impl CredentialBackend for RuneCredentialBackend {
    fn set_password(
        &self,
        service: &str,
        account: &str,
        password: &str,
    ) -> Result<(), CredentialBackendError> {
        self.creds
            .write_account(service, account, password.as_bytes())
            .map_err(|_| CredentialBackendError::Other("credential store write failed".into()))
    }

    fn get_password(&self, service: &str, account: &str) -> Result<String, CredentialBackendError> {
        match self.creds.read_account(service, account) {
            Ok(Some(found)) => String::from_utf8(found.secret().to_vec())
                .map_err(|_| CredentialBackendError::Other("invalid utf8 credential".into())),
            Ok(None) => Err(CredentialBackendError::NotFound),
            Err(_) => Err(CredentialBackendError::Other(
                "credential store read failed".into(),
            )),
        }
    }

    fn delete_password(&self, service: &str, account: &str) -> Result<(), CredentialBackendError> {
        match self.creds.delete_account(service, account) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CredentialBackendError::NotFound),
            Err(_) => Err(CredentialBackendError::Other(
                "credential store delete failed".into(),
            )),
        }
    }

    fn make_clone_box(&self) -> Box<dyn CredentialBackend> {
        if self.is_memory {
            Box::new(Self::memory())
        } else {
            Box::new(Self {
                creds: rune::credentials::Credentials::system(),
                is_memory: false,
            })
        }
    }
}
