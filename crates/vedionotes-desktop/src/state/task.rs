//! Create, running distillation task, and export preference state.

use std::path::PathBuf;
use std::time::Instant;

use rune::TextEdit;
use vedionotes_core::domain::{
    AppError, Distillation, DistillationResult, InputSource, ProviderFallbackEvent, TaskProgress,
};

use super::AppState;

/// Create & running distillation task state.
pub struct TaskFlowState {
    pub url_input: TextEdit,
    pub local_file: Option<PathBuf>,
    pub drop_hover: bool,
    pub selected_style_id: String,
    pub enable_screenshots: bool,
    pub active_task_id: Option<String>,
    pub active_style_id: String,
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
            active_style_id: String::new(),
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

impl TaskFlowState {
    /// History records may contain the older enum spelling of a builtin ID.
    pub fn style_matches(&self, id: &str) -> bool {
        use vedionotes_core::note_styles::normalize_builtin_id;
        normalize_builtin_id(id).unwrap_or(id)
            == normalize_builtin_id(&self.selected_style_id).unwrap_or(&self.selected_style_id)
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

impl AppState {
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
