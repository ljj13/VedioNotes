//! Transcription settings shell (CPU SenseVoice / GPU whisper.cpp + CUDA / Online ASR).

pub mod cpu;
pub mod gpu;
pub mod online;

use rune::{El, col, row};

use crate::state::{AppState, TranscriptionTab};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let sub_labels = ["CPU (SenseVoice)", "GPU (Whisper + CUDA)", "在线 ASR 配置档"];
    let sub_idx = match s.nav.transcription_tab {
        TranscriptionTab::Cpu => 0,
        TranscriptionTab::Gpu => 1,
        TranscriptionTab::Online => 2,
    };

    let sub_tabs = theme::segmented_tabs(
        t,
        "transcription-subtabs",
        &sub_labels,
        sub_idx,
        |s: &mut AppState, idx, _| {
            s.nav.transcription_tab = match idx {
                0 => TranscriptionTab::Cpu,
                1 => TranscriptionTab::Gpu,
                _ => TranscriptionTab::Online,
            };
        },
    );

    let panel = match s.nav.transcription_tab {
        TranscriptionTab::Cpu => cpu::view(s, t),
        TranscriptionTab::Gpu => gpu::view(s, t),
        TranscriptionTab::Online => online::view(s, t),
    };

    col()
        .w_full()
        .gap(t.s4())
        .child(row().w_full().items_center().child(sub_tabs))
        .child(panel)
}
