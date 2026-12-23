//! Navigation and shell chrome state.

use rune::ColorScheme;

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
