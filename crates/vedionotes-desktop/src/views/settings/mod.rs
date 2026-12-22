//! 5-tab Settings shell (外观 / 语音转文字 / AI 接入 / 数据管理 / 关于).

pub mod about;
pub mod ai;
pub mod appearance;
pub mod data;
pub mod transcription;

use rune::{El, ScrollSpec, col, row};

use crate::state::{AppState, SettingsTab};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let tab_labels = ["外观", "语音转文字", "AI 接入", "数据管理", "关于"];
    let selected = match s.nav.settings_tab {
        SettingsTab::Appearance => 0,
        SettingsTab::Transcription => 1,
        SettingsTab::Ai => 2,
        SettingsTab::Data => 3,
        SettingsTab::About => 4,
    };

    let tabs = theme::segmented_tabs(
        t,
        "settings-tabs",
        &tab_labels,
        selected,
        |s: &mut AppState, idx, _| {
            s.nav.settings_tab = match idx {
                0 => SettingsTab::Appearance,
                1 => SettingsTab::Transcription,
                2 => SettingsTab::Ai,
                3 => SettingsTab::Data,
                _ => SettingsTab::About,
            };
        },
    );

    let body = match s.nav.settings_tab {
        SettingsTab::Appearance => appearance::view(s, t),
        SettingsTab::Transcription => transcription::view(s, t),
        SettingsTab::Ai => ai::view(s, t),
        SettingsTab::Data => data::view(s, t),
        SettingsTab::About => about::view(s, t),
    };

    col()
        .key("view-settings")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(t.s6())
        .gap(t.s4())
        .child(theme::page_header(
            t,
            "设置",
            "外观、语音识别引擎、AI 接入、存储与诊断管理",
            Some(
                row()
                    .gap(8.0)
                    .child(tabs)
                    .child(theme::action_btn(
                        t,
                        "settings-back-btn",
                        "返回",
                        false,
                        false,
                        |s: &mut AppState, _| {
                            s.nav.route = s.nav.return_route;
                        },
                    )),
            ),
        ))
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .gap(t.s4())
                .child(body),
        )
}
