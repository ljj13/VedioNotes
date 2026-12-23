//! SenseVoice offline CPU transcription settings panel.

use rune::{El, col, row, text};
use vedionotes_core::artifact_download::ArtifactState;
use vedionotes_core::domain::{SenseVoiceLanguage, TranscriptionMode};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let mode_active = s.current_transcription_mode() == TranscriptionMode::SensevoiceCpu;
    let status = s.settings.sensevoice_status.as_ref();
    let runtime_ok = status.map(|st| st.runtime_ready).unwrap_or(false);
    let tokens_ok = status.map(|st| st.tokens_ready).unwrap_or(false);
    let selected_model = s.current_sensevoice_model();
    let is_downloading = s.settings.sensevoice_progress_pct.is_some();

    let model_labels = ["Int8 (推荐)", "Float32 (高精度)"];
    let model_idx = match selected_model {
        SenseVoiceModelId::Int8 => 0,
        SenseVoiceModelId::Float32 => 1,
    };
    let model_picker = theme::segmented_tabs(
        t,
        "sv-model-picker",
        &model_labels,
        model_idx,
        |s: &mut AppState, idx, _| {
            let model = if idx == 1 {
                SenseVoiceModelId::Float32
            } else {
                SenseVoiceModelId::Int8
            };
            if let Some(d) = s.dispatcher() {
                d.set_sensevoice_model(model);
            } else {
                s.push_toast(format!("已切换 SenseVoice 模型为 {}", model.as_str()), false);
            }
        },
    );

    let lang_items = [
        (SenseVoiceLanguage::Zh, "中文"),
        (SenseVoiceLanguage::En, "英文"),
        (SenseVoiceLanguage::Ja, "日文"),
        (SenseVoiceLanguage::Ko, "韩文"),
        (SenseVoiceLanguage::Yue, "粤语"),
    ];
    let active_langs = s.current_sensevoice_languages();
    let mut lang_row = row().w_full().gap(6.0).flex_wrap().items_center();
    for (lang, label) in lang_items {
        let on = active_langs.contains(&lang);
        lang_row = lang_row.child(theme::action_btn(
            t,
            &format!("sv-lang-{}", lang.as_str()),
            label,
            on,
            false,
            move |s: &mut AppState, _| {
                let mut next = s.current_sensevoice_languages();
                if let Some(pos) = next.iter().position(|l| *l == lang) {
                    if next.len() > 1 {
                        next.remove(pos);
                    }
                } else {
                    next.push(lang);
                }
                if let Some(d) = s.dispatcher() {
                    d.set_transcription_preferences(s.current_transcription_mode(), next);
                } else {
                    s.push_toast("已更新识别语言偏好", false);
                }
            },
        ));
    }

    let mut card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("SenseVoice 离线 CPU 模式").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::pill(
                    t,
                    if runtime_ok && tokens_ok { "组件就绪" } else { "未安装" },
                    if runtime_ok && tokens_ok { t.ok } else { t.warn },
                    if runtime_ok && tokens_ok { t.ok_soft } else { t.warn_soft },
                ))
                .child(theme::action_btn(
                    t,
                    "sv-enable-mode",
                    if mode_active { "当前已启用" } else { "设为当前模式" },
                    !mode_active,
                    mode_active,
                    |s: &mut AppState, _| {
                        let langs = s.current_sensevoice_languages();
                        if let Some(d) = s.dispatcher() {
                            d.set_transcription_preferences(TranscriptionMode::SensevoiceCpu, langs);
                        }
                        s.push_toast("已切换为 SenseVoice CPU 模式", false);
                    },
                )),
        )
        .child(
            text("通过 sherpa-onnx 在本地 CPU 离线转写，音频绝不上传云端；模型校验 SHA-256 与文件大小，支持续传、取消与删除。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("模型量化版本").font(t.label()).color(t.text_secondary).w(116.0))
                .child(model_picker),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("识别语言偏好").font(t.label()).color(t.text_secondary).w(116.0))
                .child(lang_row),
        )
        .child(theme::kv_row(
            t,
            "运行时状态",
            if runtime_ok { "已校验" } else { "未安装" },
            false,
        ))
        .child(theme::kv_row(
            t,
            "tokens 词表",
            if tokens_ok { "已校验" } else { "未安装" },
            false,
        ))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(if is_downloading {
                    theme::danger_btn(t, "sv-cancel-btn", "取消下载", |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.cancel_sensevoice();
                        }
                    })
                } else {
                    theme::action_btn(
                        t,
                        "sv-download-btn",
                        "下载 / 校验组件",
                        true,
                        false,
                        move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                s.settings.sensevoice_progress_pct = Some(0.0);
                                s.settings.sensevoice_status_msg = Some("正在启动下载…".into());
                                d.download_sensevoice(selected_model);
                            } else {
                                s.push_toast("演示模式下不执行网络下载", false);
                            }
                        },
                    )
                })
                .child(theme::danger_btn(
                    t,
                    "sv-delete-btn",
                    "删除当前模型",
                    move |s: &mut AppState, _| {
                        s.request_confirm(ConfirmAction::DeleteSenseVoice {
                            model: selected_model,
                        });
                    },
                )),
        );

    if let Some(pct) = s.settings.sensevoice_progress_pct {
        card = card.child(
            rune_kit::Progress::new(Some(pct))
                .label(s.settings.sensevoice_status_msg.as_deref().unwrap_or("下载中…"))
                .show_value()
                .build(t.kit),
        );
    }

    if let Some(st) = status {
        for m in &st.models {
            let ready = m.state == ArtifactState::Ready;
            card = card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .child(text(m.id.as_str()).font(t.mono()).color(t.text).w(100.0))
                    .child(
                        text(theme::artifact_state_label(m.state))
                            .font(t.caption())
                            .color(t.text_muted)
                            .grow(1.0),
                    )
                    .child(theme::pill(
                        t,
                        if ready { "已就绪" } else { "待下载" },
                        if ready { t.ok } else { t.text_muted },
                        if ready { t.ok_soft } else { t.bg_active },
                    )),
            );
        }
    }

    col().w_full().gap(t.s4()).child(card)
}
