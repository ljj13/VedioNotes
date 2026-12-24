//! Application state clustered by domain (modeled on OpenCode v2.6.0 `app_state.rs`).

pub mod library;
pub mod nav;
pub mod settings;
pub mod task;

use std::sync::mpsc::Receiver;
use std::sync::Arc;

use rune::{ColorScheme, TextEdit};
use vedionotes_core::data_management::AppearanceTheme;
use vedionotes_core::domain::{
    AppError, InputSource, NoteStyle, SenseVoiceLanguage, TaskOptions, TranscriptionMode,
};
use vedionotes_core::history_store::LibraryEntry;
use vedionotes_core::preferences::AppPreferences;
use vedionotes_core::profiles::{SummaryProfile, TranscriptionProfile};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;
use vedionotes_core::services::download::{classify_platform_url, VideoPlatform};
use vedionotes_core::task_store::{HomeSnapshot, TaskRecord};
use vedionotes_core::BackendRuntime;

use crate::actions::Dispatcher;
use crate::events::CoreEvent;
use crate::theme::DensityMode;

pub use library::{LibraryState, QaState};
pub use nav::{AiSubTab, NavState, Route, SettingsTab, TranscriptionTab};
pub use settings::SettingsState;
pub use task::{current_export_prefs, input_source_label, TaskFlowState};

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub is_error: bool,
    pub created_at: f64,
    pub count: u32,
}

/// Pending destructive operation guarded by the global confirmation modal.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteNote {
        id: i64,
        title: String,
    },
    DeleteProfile {
        profile_type: &'static str,
        profile_id: String,
        name: String,
    },
    DeleteLocalModel {
        model_id: String,
    },
    DeleteCuda,
    DeleteSenseVoice {
        model: SenseVoiceModelId,
    },
    DeleteCustomStyle {
        id: String,
        name: String,
        revision: u64,
    },
    DeleteCookie {
        platform: String,
        label: String,
    },
    ClearAllCache,
    ClearLogs,
    QuitWithRunningTask,
}

impl ConfirmAction {
    pub fn title(&self) -> &'static str {
        match self {
            Self::DeleteNote { .. } => "确认删除笔记？",
            Self::DeleteProfile { .. } => "确认删除配置档？",
            Self::DeleteLocalModel { .. } => "确认删除本地模型？",
            Self::DeleteCuda => "确认移除 CUDA 运行时？",
            Self::DeleteSenseVoice { .. } => "确认删除 SenseVoice 模型？",
            Self::DeleteCustomStyle { .. } => "确认删除自定义风格？",
            Self::DeleteCookie { .. } => "确认删除平台 Cookie？",
            Self::ClearAllCache => "确认清理全部缓存？",
            Self::ClearLogs => "确认清空全部诊断日志？",
            Self::QuitWithRunningTask => "后台仍有任务正在运行",
        }
    }

    pub fn description(&self) -> String {
        match self {
            Self::DeleteNote { title, .. } => {
                format!("即将删除笔记「{title}」及其历史记录，此操作不可撤销。")
            }
            Self::DeleteProfile {
                profile_type, name, ..
            } => {
                let kind = match *profile_type {
                    "transcription" => "在线转写",
                    "summary" => "总结模型",
                    other => other,
                };
                format!("即将删除{kind}配置档「{name}」及其关联凭据。")
            }
            Self::DeleteLocalModel { model_id } => {
                format!("即将从本地模型目录删除 whisper.cpp 模型 {model_id}。")
            }
            Self::DeleteCuda => "移除后本地 whisper.cpp 将自动回退至 CPU 推理模式。".into(),
            Self::DeleteSenseVoice { model } => {
                format!("即将删除本地 SenseVoice 模型 {}。", model.as_str())
            }
            Self::DeleteCustomStyle { name, .. } => {
                format!("即将删除自定义笔记风格「{name}」，已生成的历史笔记不受影响。")
            }
            Self::DeleteCookie { label, .. } => {
                format!("即将从系统凭据库删除 {label} 平台的手动 Cookie。")
            }
            Self::ClearAllCache => {
                "将清理临时媒体、截图缓存、转写中间文件与 AI 索引，不会删除历史数据库、模型或运行时。".into()
            }
            Self::ClearLogs => "将清空所有已保存的脱敏 JSONL 诊断日志文件。".into(),
            Self::QuitWithRunningTask => {
                "当前有提炼任务正在进行中。现在退出将中止任务并丢弃尚未完成的进度，确定仍要退出吗？".into()
            }
        }
    }
}

pub struct RuntimeHandle {
    #[allow(dead_code)]
    pub backend: Arc<BackendRuntime>,
    #[allow(dead_code)]
    pub tokio: Arc<tokio::runtime::Runtime>,
    pub dispatcher: Dispatcher,
    pub rx: Receiver<CoreEvent>,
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
    pub task_search_input: TextEdit,
    pub confirm_modal: Option<ConfirmAction>,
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
            task_search_input: TextEdit::new(""),
            confirm_modal: None,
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
        let msg = message.into();
        if let Some(pos) = self
            .toasts
            .iter()
            .position(|t| t.is_error == is_error && t.message == msg)
        {
            let mut existing = self.toasts.remove(pos);
            existing.count = existing.count.saturating_add(1);
            existing.created_at = self.now_secs;
            self.toasts.push(existing);
            return;
        }
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            message: msg,
            is_error,
            created_at: self.now_secs,
            count: 1,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn request_confirm(&mut self, action: ConfirmAction) {
        self.confirm_modal = Some(action);
    }

    pub fn clear_transient_secrets(&mut self) {
        self.settings.clear_revealed_secret();
        self.settings.catalog_api_key.clear();
        self.settings.new_provider_key.clear();
        self.settings.summary_api_key_input.clear();
        self.settings.asr_key_input.clear();
        self.settings.asr_secret_key_input.clear();
        self.settings.cap_key_input.clear();
        self.settings.cookie_input.clear();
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
            .sensevoice_preferred_model
            .or_else(|| {
                self.settings
                    .sensevoice_status
                    .as_ref()
                    .map(|st| st.selected_model)
            })
            .or_else(|| self.settings.preferences.as_ref().map(|p| p.sensevoice_model))
            .unwrap_or_default()
    }

    pub fn sensevoice_ready(&self) -> bool {
        !self.settings.sensevoice_saving
            && self.settings.sensevoice_status.as_ref().is_some_and(|st| {
                st.runtime_ready
                    && st.tokens_ready
                    && st.models.iter().any(|m| {
                        m.id == self.current_sensevoice_model()
                            && m.state == vedionotes_core::artifact_download::ArtifactState::Ready
                    })
            })
    }

    pub fn select_sensevoice_model(&mut self, model: SenseVoiceModelId) {
        if self.settings.sensevoice_downloading_model.is_some() {
            self.push_toast("请先完成或取消当前下载", true);
            return;
        }
        self.settings.sensevoice_preferred_model = Some(model);
        self.settings.sensevoice_error = None;
        // Keep only the latest click while a previous save is in flight.
        if !self.settings.sensevoice_saving {
            if let Some(d) = self.dispatcher() {
                self.settings.sensevoice_saving = true;
                d.set_sensevoice_model(model);
            }
        }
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
        let needle = self.task_search_input.text.trim().to_lowercase();
        self.tasks
            .iter()
            .filter(|rec| {
                let state_ok = match self.task_filter_idx {
                    1 => rec.state == TS::Running || rec.state == TS::Queued,
                    2 => rec.state == TS::Succeeded,
                    3 => rec.state == TS::Failed || rec.state == TS::Cancelled,
                    _ => true,
                };
                if !state_ok {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                rec.title.to_lowercase().contains(&needle)
                    || rec.source_label.to_lowercase().contains(&needle)
                    || rec.transcription_model.to_lowercase().contains(&needle)
                    || rec.summary_model.to_lowercase().contains(&needle)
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

    pub fn persist_appearance(&self) {
        if let Some(d) = self.dispatcher() {
            let dark_opt = match self.nav.appearance {
                ColorScheme::System => None,
                ColorScheme::Light => Some(false),
                ColorScheme::Dark => Some(true),
            };
            d.save_appearance(
                dark_opt,
                self.nav.density,
                self.nav.reduce_motion,
                self.nav.sidebar_collapsed,
                self.nav.sidebar_width,
            );
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.nav.sidebar_collapsed = !self.nav.sidebar_collapsed;
        self.persist_appearance();
    }

    pub fn cycle_appearance(&mut self, tx: &mut rune::Tx) {
        let next = match self.nav.appearance {
            ColorScheme::System => ColorScheme::Light,
            ColorScheme::Light => ColorScheme::Dark,
            ColorScheme::Dark => ColorScheme::System,
        };
        self.nav.appearance = next;
        self.nav.dark_override = None;
        tx.set_color_scheme(next);
        self.persist_appearance();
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
        self.nav.sidebar_collapsed = pref.appearance.sidebar_collapsed;
        if pref.appearance.sidebar_width > 0 {
            self.nav.sidebar_width = (pref.appearance.sidebar_width as f32).clamp(
                nav::SIDEBAR_WIDTH_MIN,
                nav::SIDEBAR_WIDTH_MAX,
            );
        }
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

    pub fn refresh_library_now(&self) {
        if let Some(d) = self.dispatcher() {
            d.refresh_library(
                self.library.search_input.text.clone(),
                self.library.favorite_only,
                self.library.tag_filter.clone(),
                self.library.sort,
            );
        }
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
}
