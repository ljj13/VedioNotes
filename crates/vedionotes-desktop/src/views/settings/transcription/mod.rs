//! Transcription settings panel router (sub-navigation moved to vertical rail in `settings/mod.rs`).

pub mod cpu;
pub mod gpu;
pub mod online;

use rune::El;

use crate::state::{AppState, TranscriptionTab};
use crate::theme::Tokens;

pub fn view(s: &AppState, t: Tokens) -> El {
    match s.nav.transcription_tab {
        TranscriptionTab::Cpu => cpu::view(s, t),
        TranscriptionTab::Gpu => gpu::view(s, t),
        TranscriptionTab::Online => online::view(s, t),
        TranscriptionTab::Resources => super::resources::view(s, t),
    }
}
