//! Navigation, window chrome, sidebar geometry, and settings category state.

use rune::ColorScheme;

use crate::theme::DensityMode;

pub const SIDEBAR_WIDTH_DEFAULT: f32 = 216.0;
pub const SIDEBAR_WIDTH_MIN: f32 = 176.0;
pub const SIDEBAR_WIDTH_MAX: f32 = 320.0;
pub const SIDEBAR_WIDTH_COLLAPSED: f32 = 52.0;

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

impl Route {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "概览",
            Self::Create => "新建提炼",
            Self::Progress => "提炼进度",
            Self::Result => "提炼结果",
            Self::Library => "笔记库",
            Self::Qa => "同篇问答",
            Self::Tasks => "任务记录",
            Self::Error => "任务出错",
            Self::Settings => "设置",
        }
    }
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

/// Navigation & shell chrome state.
pub struct NavState {
    pub route: Route,
    pub return_route: Route,
    pub settings_tab: SettingsTab,
    pub transcription_tab: TranscriptionTab,
    pub ai_sub_tab: AiSubTab,
    pub sidebar_collapsed: bool,
    pub sidebar_width: f32,
    pub sidebar_resizing: bool,
    pub reader_more_menu_open: bool,
    pub appearance: ColorScheme,
    pub density: DensityMode,
    pub reduce_motion: bool,
    pub glass_quality: crate::glass::GlassQuality,
    pub reduce_transparency: bool,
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
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
            sidebar_resizing: false,
            reader_more_menu_open: false,
            appearance: ColorScheme::System,
            density: DensityMode::Comfortable,
            reduce_motion: false,
            glass_quality: crate::glass::GlassQuality::Auto,
            reduce_transparency: false,
            dark_override: None,
        }
    }
}

impl NavState {
    pub fn effective_sidebar_width(&self) -> f32 {
        if self.sidebar_collapsed {
            SIDEBAR_WIDTH_COLLAPSED
        } else {
            self.sidebar_width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
        }
    }

    pub fn settings_breadcrumb(&self) -> &'static str {
        match self.settings_tab {
            SettingsTab::Appearance => "外观",
            SettingsTab::Transcription => match self.transcription_tab {
                TranscriptionTab::Cpu => "语音转文字 · 本地 CPU",
                TranscriptionTab::Gpu => "语音转文字 · GPU / CUDA",
                TranscriptionTab::Online => "语音转文字 · 在线转写",
            },
            SettingsTab::Ai => match self.ai_sub_tab {
                AiSubTab::Llm => "AI 接入 · 模型服务",
                AiSubTab::Vector => "AI 接入 · 向量检索",
                AiSubTab::Rerank => "AI 接入 · 重排模型",
                AiSubTab::WebSearch => "AI 接入 · 联网检索",
                AiSubTab::Tts => "AI 接入 · 语音合成",
                AiSubTab::Image => "AI 接入 · 配图生成",
                AiSubTab::LocalAgent => "AI 接入 · 本地智能体",
                AiSubTab::Prompts => "AI 接入 · 提示词管理",
            },
            SettingsTab::Data => "数据与存储",
            SettingsTab::About => "关于",
        }
    }
}
