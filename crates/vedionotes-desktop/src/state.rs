//! Application state clustered by domain (modeled on OpenCode v2.6.0 `app_state.rs`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

use rune::{ColorScheme, TextEdit};
use vedionotes_core::app_update::AppUpdateInfo;
use vedionotes_core::capability_store::CapabilitySettings;
use vedionotes_core::commands::{
    CapabilityStatus, DownloadCookieStatus, LocalAgentDetection,
};
use vedionotes_core::cuda_runtime::CudaRuntimeStatus;
use vedionotes_core::data_management::{
    AboutSnapshot, AppearanceTheme, CacheUsage, ExportFormat, LogDescriptor, LogTail,
};
use vedionotes_core::domain::{
    AppError, Distillation, DistillationResult, InputSource, NoteStyle, ProviderFallbackEvent,
    SenseVoiceLanguage, TaskOptions, TaskProgress, TranscriptionMode,
};
use vedionotes_core::history_store::{
    HistoryEntry, LibraryEntry, LibrarySnapshot, NoteChatTurn,
};
use vedionotes_core::local_models::LocalModelStatus;
use vedionotes_core::note_styles::NoteStylesState;
use vedionotes_core::preferences::AppPreferences;
use vedionotes_core::profiles::{AppProfiles, SummaryProfile, TranscriptionProfile};
use vedionotes_core::provider_catalog::SummaryProviderCatalogEntry;
use vedionotes_core::sensevoice_models::{SenseVoiceModelId, SenseVoiceStatus};
use vedionotes_core::services::download::{classify_platform_url, VideoPlatform};
use vedionotes_core::storage_layout::StorageLayoutSnapshot;
use vedionotes_core::storage_migration::{StorageMigrationPlan, StorageMigrationProgress};
use vedionotes_core::task_store::{HomeSnapshot, TaskRecord};
use vedionotes_core::BackendRuntime;

use crate::actions::Dispatcher;
use crate::events::CoreEvent;
use crate::theme::DensityMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Home,
    Create,
    Progress,
    Result,
    Library,
    Qa,
    Tasks,
    Error,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Transcription,
    Ai,
    Data,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TranscriptionTab {
    #[default]
    Cpu,
    Gpu,
    Online,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiSubTab {
    #[default]
    Llm,
    Vector,
    Rerank,
    WebSearch,
    Tts,
    Image,
    LocalAgent,
    Prompts,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub is_error: bool,
    pub created_at: f64,
}

pub struct RuntimeHandle {
    #[allow(dead_code)]
    pub backend: Arc<BackendRuntime>,
    #[allow(dead_code)]
    pub tokio: Arc<tokio::runtime::Runtime>,
    pub dispatcher: Dispatcher,
    pub rx: Receiver<CoreEvent>,
}

/// Navigation & shell chrome state.
pub struct NavState {
    pub route: Route,
    pub return_route: Route,
    pub settings_tab: SettingsTab,
    pub transcription_tab: TranscriptionTab,
    pub ai_sub_tab: AiSubTab,
    pub sidebar_collapsed: bool,
    pub appearance: ColorScheme,
    pub density: DensityMode,
    pub reduce_motion: bool,
    pub dark_override: Option<bool>,
}

impl Default for NavState {
    fn default() -> Self {
        Self {
            route: Route::Home,
            return_route: Route::Home,
            settings_tab: SettingsTab::Appearance,
            transcription_tab: TranscriptionTab::Cpu,
            ai_sub_tab: AiSubTab::Llm,
            sidebar_collapsed: false,
            appearance: ColorScheme::System,
            density: DensityMode::Comfortable,
            reduce_motion: false,
            dark_override: None,
        }
    }
}

/// Create & running distillation task state.
pub struct TaskFlowState {
    pub url_input: TextEdit,
    pub local_file: Option<PathBuf>,
    pub drop_hover: bool,
    pub selected_style_id: String,
    pub enable_screenshots: bool,
    pub active_task_id: Option<String>,
    pub active_source_label: String,
    pub active_transcription_label: String,
    pub active_summary_label: String,
    pub started_at: Option<Instant>,
    pub elapsed_secs: f64,
    pub progress: Option<TaskProgress>,
    pub fallback_notice: Option<ProviderFallbackEvent>,
    pub last_result: Option<DistillationResult>,
    pub last_result_source: String,
    pub last_result_style: String,
    pub last_result_template: String,
    pub last_error: Option<AppError>,
    pub running: bool,
}

impl Default for TaskFlowState {
    fn default() -> Self {
        Self {
            url_input: TextEdit::new(""),
            local_file: None,
            drop_hover: false,
            selected_style_id: "minimal".into(),
            enable_screenshots: false,
            active_task_id: None,
            active_source_label: String::new(),
            active_transcription_label: String::new(),
            active_summary_label: String::new(),
            started_at: None,
            elapsed_secs: 0.0,
            progress: None,
            fallback_notice: None,
            last_result: None,
            last_result_source: String::new(),
            last_result_style: "minimal".into(),
            last_result_template: "core_distillation".into(),
            last_error: None,
            running: false,
        }
    }
}

/// Library, History, and Search state.
pub struct LibraryState {
    pub search_input: TextEdit,
    pub favorite_only: bool,
    pub snapshot: Option<LibrarySnapshot>,
    pub entries: Vec<LibraryEntry>,
    pub history: Vec<HistoryEntry>,
    pub selected_id: Option<i64>,
    pub selected_markdown: Option<String>,
    pub selected_loading: bool,
    pub selected_error: Option<AppError>,
    pub rename_input: TextEdit,
    pub renaming: bool,
    pub pending_delete_id: Option<i64>,
    pub drawer_chat_open: bool,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            search_input: TextEdit::new(""),
            favorite_only: false,
            snapshot: None,
            entries: Vec::new(),
            history: Vec::new(),
            selected_id: None,
            selected_markdown: None,
            selected_loading: false,
            selected_error: None,
            rename_input: TextEdit::new(""),
            renaming: false,
            pending_delete_id: None,
            drawer_chat_open: false,
        }
    }
}

/// Single-note Q&A state.
pub struct QaState {
    pub note_id: Option<i64>,
    pub turns: Vec<NoteChatTurn>,
    pub question_input: TextEdit,
    pub web_search_enabled: bool,
    pub asking: bool,
    pub error: Option<AppError>,
}

impl Default for QaState {
    fn default() -> Self {
        Self {
            note_id: None,
            turns: Vec::new(),
            question_input: TextEdit::new(""),
            web_search_enabled: false,
            asking: false,
            error: None,
        }
    }
}

/// Settings, profiles, catalog, local runtimes, and data management state.
pub struct SettingsState {
    pub profiles: Option<AppProfiles>,
    pub preferences: Option<AppPreferences>,
    pub note_styles: Option<NoteStylesState>,
    pub catalog: Vec<SummaryProviderCatalogEntry>,
    pub catalog_search: TextEdit,
    pub selected_catalog_provider: Option<String>,
    pub selected_catalog_model: Option<String>,
    pub catalog_api_key: TextEdit,
    pub custom_model_input: TextEdit,
    pub profile_test_status: Option<String>,
    pub profile_test_ok: Option<bool>,
    pub discovered_models: Vec<String>,

    // Online ASR / custom profile editing
    pub asr_provider_kind: usize, // 0=OpenAI-compatible, 1=MiMo ASR, 2=Tencent Flash
    pub asr_name_input: TextEdit,
    pub asr_base_url_input: TextEdit,
    pub asr_model_input: TextEdit,
    pub asr_key_input: TextEdit,
    pub asr_secret_id_input: TextEdit,
    pub asr_secret_key_input: TextEdit,
    pub asr_app_id_input: TextEdit,

    // Local runtimes
    pub local_models: Vec<LocalModelStatus>,
    pub local_model_progress: BTreeMap<String, (u64, u64)>,
    pub cuda_status: Option<CudaRuntimeStatus>,
    pub cuda_progress: Option<(u64, u64)>,
    pub sensevoice_status: Option<SenseVoiceStatus>,
    pub sensevoice_progress_pct: Option<f32>,
    pub sensevoice_status_msg: Option<String>,

    // Extended AI capabilities
    pub capabilities: Option<CapabilitySettings>,
    pub capability_status: Option<CapabilityStatus>,
    pub detected_agents: Vec<LocalAgentDetection>,
    pub cap_enabled: bool,
    pub cap_url_input: TextEdit,
    pub cap_model_input: TextEdit,
    pub cap_key_input: TextEdit,
    pub cap_extra_input: TextEdit,
    pub cap_test_msg: BTreeMap<String, String>,

    // Prompt manager
    pub prompt_name_input: TextEdit,
    pub prompt_desc_input: TextEdit,
    pub prompt_body_input: TextEdit,
    #[allow(dead_code)]
    pub editing_prompt_id: Option<String>,

    // Data management
    pub cookie_status: Option<DownloadCookieStatus>,
    pub cookie_platform_idx: usize,
    pub cookie_input: TextEdit,
    pub cache_usage: Option<CacheUsage>,
    pub logs: Vec<LogDescriptor>,
    pub selected_log_id: Option<String>,
    pub log_tail: Option<LogTail>,
    pub export_dir_input: TextEdit,
    pub export_format: ExportFormat,
    pub export_include_screenshots: bool,
    pub export_include_subtitles: bool,
    pub export_include_metadata: bool,
    pub export_include_logs: bool,

    // About & Updates
    pub about: Option<AboutSnapshot>,
    pub update_info: Option<AppUpdateInfo>,
    pub checking_update: bool,
    pub update_error: Option<String>,

    // Storage layout & migration
    pub storage_layout: Option<StorageLayoutSnapshot>,
    pub migration_plan: Option<StorageMigrationPlan>,
    pub migration_progress: Option<StorageMigrationProgress>,
    pub storage_root_input: TextEdit,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            profiles: None,
            preferences: None,
            note_styles: None,
            catalog: Vec::new(),
            catalog_search: TextEdit::new(""),
            selected_catalog_provider: None,
            selected_catalog_model: None,
            catalog_api_key: TextEdit::new(""),
            custom_model_input: TextEdit::new(""),
            profile_test_status: None,
            profile_test_ok: None,
            discovered_models: Vec::new(),
            asr_provider_kind: 0,
            asr_name_input: TextEdit::new(""),
            asr_base_url_input: TextEdit::new(""),
            asr_model_input: TextEdit::new(""),
            asr_key_input: TextEdit::new(""),
            asr_secret_id_input: TextEdit::new(""),
            asr_secret_key_input: TextEdit::new(""),
            asr_app_id_input: TextEdit::new(""),
            local_models: Vec::new(),
            local_model_progress: BTreeMap::new(),
            cuda_status: None,
            cuda_progress: None,
            sensevoice_status: None,
            sensevoice_progress_pct: None,
            sensevoice_status_msg: None,
            capabilities: None,
            capability_status: None,
            detected_agents: Vec::new(),
            cap_enabled: false,
            cap_url_input: TextEdit::new(""),
            cap_model_input: TextEdit::new(""),
            cap_key_input: TextEdit::new(""),
            cap_extra_input: TextEdit::new(""),
            cap_test_msg: BTreeMap::new(),
            prompt_name_input: TextEdit::new(""),
            prompt_desc_input: TextEdit::new(""),
            prompt_body_input: TextEdit::new(""),
            editing_prompt_id: None,
            cookie_status: None,
            cookie_platform_idx: 0,
            cookie_input: TextEdit::new(""),
            cache_usage: None,
            logs: Vec::new(),
            selected_log_id: None,
            log_tail: None,
            export_dir_input: TextEdit::new(""),
            export_format: ExportFormat::Markdown,
            export_include_screenshots: true,
            export_include_subtitles: true,
            export_include_metadata: true,
            export_include_logs: false,
            about: None,
            update_info: None,
            checking_update: false,
            update_error: None,
            storage_layout: None,
            migration_plan: None,
            migration_progress: None,
            storage_root_input: TextEdit::new(""),
        }
    }
}

/// Root desktop state passed to Rune `view`, `poll`, and `scenes`.
pub struct AppState {
    pub nav: NavState,
    pub task: TaskFlowState,
    pub library: LibraryState,
    pub qa: QaState,
    pub settings: SettingsState,
    pub home: Option<HomeSnapshot>,
    pub tasks: Vec<TaskRecord>,
    pub task_filter_idx: usize,
    pub toasts: Vec<ToastItem>,
    pub next_toast_id: u64,
    pub now_secs: f64,
    pub is_headless_scene: bool,
    pub storage_setup_open: bool,
    pub runtime: Option<RuntimeHandle>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            nav: NavState::default(),
            task: TaskFlowState::default(),
            library: LibraryState::default(),
            qa: QaState::default(),
            settings: SettingsState::default(),
            home: None,
            tasks: Vec::new(),
            task_filter_idx: 0,
            toasts: Vec::new(),
            next_toast_id: 1,
            now_secs: 0.0,
            is_headless_scene: false,
            storage_setup_open: false,
            runtime: None,
        }
    }
}

impl AppState {
    pub fn dispatcher(&self) -> Option<Dispatcher> {
        self.runtime.as_ref().map(|r| r.dispatcher.clone())
    }

    pub fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            message: message.into(),
            is_error,
            created_at: self.now_secs,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        if let Some(d) = self.nav.dark_override {
            return d;
        }
        match self.nav.appearance {
            ColorScheme::System => system_dark,
            ColorScheme::Light => false,
            ColorScheme::Dark => true,
        }
    }

    pub fn active_transcription_profile(&self) -> Option<&TranscriptionProfile> {
        let profiles = self.settings.profiles.as_ref()?;
        let id = profiles.active_transcription_profile_id.as_deref()?;
        profiles.transcription_profiles.iter().find(|p| p.id == id)
    }

    pub fn active_summary_profile(&self) -> Option<&SummaryProfile> {
        let profiles = self.settings.profiles.as_ref()?;
        let id = profiles.active_summary_profile_id.as_deref()?;
        profiles.summary_profiles.iter().find(|p| p.id == id)
    }

    pub fn available_note_styles(&self) -> Vec<(String, String, String)> {
        if let Some(state) = &self.settings.note_styles {
            let items: Vec<_> = state
                .styles
                .iter()
                .filter(|s| s.enabled)
                .map(|s| (s.id.clone(), s.name.clone(), s.description.clone()))
                .collect();
            if !items.is_empty() {
                return items;
            }
        }
        vec![
            ("minimal".into(), "精简".into(), "聚焦核心结论与行动项".into()),
            ("detailed".into(), "详细".into(), "完整覆盖论据、细节与上下文".into()),
            ("tutorial".into(), "教程".into(), "按步骤拆解方法与操作".into()),
            ("academic".into(), "学术".into(), "概念、假设、依据与限制".into()),
            ("xiaohongshu".into(), "小红书".into(), "轻松醒目的要点整理".into()),
            ("life_journal".into(), "生活向".into(), "实用易懂的生活经验总结".into()),
            ("task_oriented".into(), "任务导向".into(), "提炼可执行清单与验收项".into()),
            ("business".into(), "商业风格".into(), "商业逻辑、风险与决策要点".into()),
            ("meeting_minutes".into(), "会议纪要".into(), "议题、决议、待办与责任".into()),
        ]
    }

    pub fn selected_style_name(&self) -> String {
        self.available_note_styles()
            .into_iter()
            .find(|(id, _, _)| id == &self.task.selected_style_id)
            .map(|(_, name, _)| name)
            .unwrap_or_else(|| "精简".into())
    }

    pub fn current_transcription_mode(&self) -> TranscriptionMode {
        self.settings
            .preferences
            .as_ref()
            .map(|p| p.transcription_mode)
            .unwrap_or(TranscriptionMode::OnlineProfile)
    }

    pub fn current_sensevoice_model(&self) -> SenseVoiceModelId {
        self.settings
            .sensevoice_status
            .as_ref()
            .map(|s| s.selected_model)
            .unwrap_or_default()
    }

    pub fn current_sensevoice_languages(&self) -> Vec<SenseVoiceLanguage> {
        self.settings
            .preferences
            .as_ref()
            .map(|p| p.sensevoice_languages.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| vec![SenseVoiceLanguage::Zh])
    }

    pub fn filtered_tasks(&self) -> Vec<&TaskRecord> {
        use vedionotes_core::task_store::TaskState as TS;
        self.tasks
            .iter()
            .filter(|rec| match self.task_filter_idx {
                1 => rec.state == TS::Running || rec.state == TS::Queued,
                2 => rec.state == TS::Succeeded,
                3 => rec.state == TS::Failed || rec.state == TS::Cancelled,
                _ => true,
            })
            .collect()
    }

    pub fn selected_library_entry(&self) -> Option<&LibraryEntry> {
        let id = self.library.selected_id?;
        self.library.entries.iter().find(|e| e.id == id)
    }

    pub fn resolve_input_source(&self) -> Result<Option<InputSource>, AppError> {
        if let Some(path) = &self.task.local_file {
            return Ok(Some(InputSource::File {
                path: path.to_string_lossy().into_owned(),
            }));
        }
        let url = self.task.url_input.text.trim();
        if url.is_empty() {
            return Ok(None);
        }
        match classify_platform_url(url)? {
            VideoPlatform::Bilibili => Ok(Some(InputSource::BilibiliUrl {
                url: url.to_string(),
            })),
            VideoPlatform::Douyin => Ok(Some(InputSource::DouyinUrl {
                url: url.to_string(),
            })),
            VideoPlatform::Youtube => Ok(Some(InputSource::YoutubeUrl {
                url: url.to_string(),
            })),
        }
    }

    pub fn has_input_source(&self) -> bool {
        self.task.local_file.is_some() || !self.task.url_input.text.trim().is_empty()
    }

    pub fn current_task_options(&self) -> TaskOptions {
        TaskOptions {
            note_template: "core_distillation".into(),
            include_screenshots: self.task.enable_screenshots,
            note_style: NoteStyle::from_stable_id(&self.task.selected_style_id)
                .unwrap_or_default(),
            note_style_id: Some(self.task.selected_style_id.clone()),
            prompt_snapshot: None,
            transcription_mode: Some(self.current_transcription_mode()),
            sensevoice_model: self.current_sensevoice_model(),
            sensevoice_languages: self.current_sensevoice_languages(),
        }
    }

    pub fn apply_appearance(&mut self, pref: &AppPreferences) {
        self.nav.appearance = match pref.appearance.theme {
            AppearanceTheme::Light => ColorScheme::Light,
            AppearanceTheme::Dark => ColorScheme::Dark,
            AppearanceTheme::System => ColorScheme::System,
        };
        self.nav.density = if pref.appearance.compact_density {
            DensityMode::Compact
        } else {
            DensityMode::Comfortable
        };
        self.nav.reduce_motion = pref.appearance.reduced_motion;
        self.task.selected_style_id = pref.selected_note_style_id.clone();
        self.settings.export_format = pref.export.format;
        self.settings.export_include_screenshots = pref.export.include_screenshots;
        self.settings.export_include_subtitles = pref.export.include_subtitles;
        self.settings.export_include_metadata = pref.export.include_source_metadata;
        self.settings.export_include_logs = pref.export.include_diagnostic_log;
        if let Some(dir) = &pref.markdown_output_dir {
            self.settings.export_dir_input.replace_text(dir);
        }
    }

    pub fn sync_capability_fields(&mut self, tab: AiSubTab) {
        let Some(caps) = &self.settings.capabilities else {
            return;
        };
        match tab {
            AiSubTab::Vector => {
                self.settings.cap_enabled = caps.vector.enabled;
                self.settings.cap_url_input.replace_text(&caps.vector.endpoint);
                self.settings.cap_model_input.replace_text(&caps.vector.model);
                self.settings.cap_extra_input.replace_text(&caps.vector.collection);
            }
            AiSubTab::Rerank => {
                self.settings.cap_enabled = caps.rerank.enabled;
                self.settings.cap_url_input.replace_text(&caps.rerank.endpoint);
                self.settings.cap_model_input.replace_text(&caps.rerank.model);
                self.settings.cap_extra_input.clear();
            }
            AiSubTab::WebSearch => {
                self.settings.cap_enabled = caps.web_search.enabled;
                self.settings.cap_url_input.replace_text(&caps.web_search.endpoint);
                self.settings.cap_model_input.clear();
                self.settings
                    .cap_extra_input
                    .replace_text(&caps.web_search.max_results.to_string());
            }
            AiSubTab::Tts => {
                self.settings.cap_enabled = caps.tts.enabled;
                self.settings.cap_url_input.replace_text(&caps.tts.endpoint);
                self.settings.cap_model_input.replace_text(&caps.tts.model);
                self.settings.cap_extra_input.replace_text(&caps.tts.voice);
            }
            AiSubTab::Image => {
                self.settings.cap_enabled = caps.image.enabled;
                self.settings.cap_url_input.replace_text(&caps.image.endpoint);
                self.settings.cap_model_input.replace_text(&caps.image.model);
                self.settings.cap_extra_input.replace_text(&caps.image.size);
            }
            AiSubTab::LocalAgent => {
                self.settings.cap_enabled = caps.local_agent.enabled;
                self.settings.cap_url_input.replace_text(&caps.local_agent.executable);
                self.settings
                    .cap_model_input
                    .replace_text(&caps.local_agent.arguments.join(" "));
                self.settings
                    .cap_extra_input
                    .replace_text(&caps.local_agent.timeout_seconds.to_string());
            }
            AiSubTab::Llm | AiSubTab::Prompts => {}
        }
        self.settings.cap_key_input.clear();
    }

    pub fn active_note_chat_target(&self) -> Option<i64> {
        self.qa.note_id.or(self.library.selected_id)
    }

    pub fn current_note_title(&self, id: i64) -> String {
        self.library
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.title.clone())
            .or_else(|| {
                self.library
                    .history
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.title.clone())
            })
            .unwrap_or_else(|| format!("笔记 #{id}"))
    }

    pub fn make_demo_distillation_result(
        task_id: &str,
        title: &str,
        markdown: &str,
        saved_path: &str,
    ) -> DistillationResult {
        DistillationResult {
            task_id: task_id.to_string(),
            distillation: Distillation {
                schema_version: 1,
                title: title.to_string(),
                markdown: markdown.to_string(),
                core_conclusion: "通过原生 Rust + Rune 架构，消除 WebView2 与 IPC 开销，实现 GPU 加速渲染与低内存常驻。".into(),
                key_evidence: Vec::new(),
                implications: vec![
                    "UI、核心业务与平台适配通过 trait 解耦".into(),
                    "内置 Markdown、虚拟列表、中文 IME 与无头测试".into(),
                ],
                transcript: Some("演示转写文本内容...".into()),
            },
            saved_path: saved_path.to_string(),
        }
    }
}

pub fn input_source_label(source: &InputSource) -> String {
    match source {
        InputSource::File { path } => path.clone(),
        InputSource::DouyinUrl { url }
        | InputSource::BilibiliUrl { url }
        | InputSource::YoutubeUrl { url } => url.clone(),
    }
}

pub fn current_export_prefs(s: &AppState) -> vedionotes_core::data_management::ExportPreferences {
    vedionotes_core::data_management::ExportPreferences {
        format: s.settings.export_format,
        include_screenshots: s.settings.export_include_screenshots,
        include_subtitles: s.settings.export_include_subtitles,
        include_source_metadata: s.settings.export_include_metadata,
        include_diagnostic_log: s.settings.export_include_logs,
    }
}
