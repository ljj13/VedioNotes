//! SenseVoice offline CPU transcription settings panel.
//!
//! Decouples three independent states:
//! 1. Preview / selected model (`s.settings.sensevoice_preview_model`) — freely switchable even when uninstalled.
//! 2. Installed & verified state per variant (`Int8` and `Float32` can coexist independently).
//! 3. Active / enabled model (`status.selected_model` / `preferences.sensevoice_model`) — validated before activation.

use rune::{El, col, row, text};
use vedionotes_core::artifact_download::ArtifactState;
use vedionotes_core::domain::{SenseVoiceLanguage, TranscriptionMode};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

fn format_bytes_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

fn default_model_size(id: SenseVoiceModelId) -> u64 {
    match id {
        SenseVoiceModelId::Int8 => 239_233_841,
        SenseVoiceModelId::Float32 => 937_617_178,
    }
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let mode_active = s.current_transcription_mode() == TranscriptionMode::SensevoiceCpu;
    let status = s.settings.sensevoice_status.as_ref();
    let runtime_ok = status.map(|st| st.runtime_ready).unwrap_or(false);
    let tokens_ok = status.map(|st| st.tokens_ready).unwrap_or(false);
    let active_model = status
        .map(|st| st.selected_model)
        .unwrap_or_else(|| s.current_sensevoice_model());
    let preview_model = s.settings.sensevoice_preview_model.unwrap_or(active_model);
    let downloading_model = s.settings.sensevoice_downloading_model;
    let is_downloading = s.settings.sensevoice_progress_pct.is_some();

    let model_info = |id: SenseVoiceModelId| {
        status
            .and_then(|st| st.models.iter().find(|m| m.id == id))
            .map(|m| (m.state, m.downloaded_bytes, m.total_bytes))
            .unwrap_or((ArtifactState::Missing, 0, default_model_size(id)))
    };

    let (prev_state, prev_dl, prev_total) = model_info(preview_model);
    let prev_ready = prev_state == ArtifactState::Ready;
    let prev_is_active = preview_model == active_model;
    let prev_full_ready = prev_ready && runtime_ok && tokens_ok;
    let prev_size_label = format_bytes_mb(prev_total.max(default_model_size(preview_model)));
    let prev_verify_label = match prev_state {
        ArtifactState::Ready => "SHA-256 校验通过",
        ArtifactState::Corrupt => "SHA-256 校验失败，请重新下载",
        ArtifactState::Partial => "下载未完成，支持断点续传",
        ArtifactState::Failed => "下载失败，可点击重试",
        ArtifactState::Missing => "尚未下载",
    };

    let model_labels = ["Int8 (推荐 · 228 MB)", "Float32 (高精度 · 894 MB)"];
    let model_idx = match preview_model {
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
            // Always allow switching the inspected/pending variant, even if not yet installed.
            s.settings.sensevoice_preview_model = Some(model);
            s.settings.sensevoice_error = None;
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
                .child(crate::brand_icons::engine_badge(t, "sensevoice", 26.0, 15.0))
                .child(
                    text("SenseVoice 离线 CPU 模式")
                        .font(t.section_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(theme::pill(
                    t,
                    if runtime_ok && tokens_ok {
                        "运行时就绪"
                    } else {
                        "运行时未安装"
                    },
                    if runtime_ok && tokens_ok { t.ok } else { t.warn },
                    if runtime_ok && tokens_ok {
                        t.ok_soft
                    } else {
                        t.warn_soft
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "sv-enable-mode",
                    if mode_active {
                        "当前已启用"
                    } else {
                        "设为当前模式"
                    },
                    !mode_active,
                    mode_active,
                    |s: &mut AppState, _| {
                        let langs = s.current_sensevoice_languages();
                        if let Some(d) = s.dispatcher() {
                            d.set_transcription_preferences(TranscriptionMode::SensevoiceCpu, langs);
                        } else {
                            s.push_toast("演示模式：已切换为 SenseVoice CPU 模式", false);
                        }
                    },
                )),
        )
        .child(
            text("通过 sherpa-onnx 在本地 CPU 离线转写；Int8 与 Float32 可同时安装、独立校验、下载、删除与切换，仅在启用或执行推理时要求对应模型完整可用。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("查看 / 管理版本").font(t.label()).color(t.text_secondary).w(116.0))
                .child(model_picker),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("识别语言偏好").font(t.label()).color(t.text_secondary).w(116.0))
                .child(lang_row),
        );

    if let Some(err) = &s.settings.sensevoice_error {
        card = card.child(
            row()
                .key("sv-error-banner")
                .w_full()
                .px(10.0)
                .py(8.0)
                .radius(t.r_sm())
                .fill(t.err_soft)
                .border(t.hair, t.err.alpha(0.4))
                .gap(8.0)
                .items_center()
                .child(theme::status_dot(t.err, 6.0))
                .child(text(err).font(t.caption()).color(t.err).wrap()),
        );
    }

    // Selected variant detail box (works for both installed and uninstalled variants)
    let mut detail_actions = row().w_full().justify_end().gap(8.0).flex_wrap();
    if is_downloading && downloading_model == Some(preview_model) {
        detail_actions = detail_actions.child(theme::danger_btn(
            t,
            "sv-cancel-btn",
            "取消下载",
            |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.cancel_sensevoice();
                } else {
                    s.settings.sensevoice_progress_pct = None;
                    s.settings.sensevoice_downloading_model = None;
                    s.push_toast("已取消下载", false);
                }
            },
        ));
    } else {
        if !prev_full_ready {
            detail_actions = detail_actions.child(theme::action_btn(
                t,
                "sv-download-btn",
                &format!("下载 {} ({prev_size_label})", preview_model.as_str()),
                true,
                is_downloading,
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        s.settings.sensevoice_error = None;
                        s.settings.sensevoice_downloading_model = Some(preview_model);
                        s.settings.sensevoice_progress_pct = Some(0.0);
                        s.settings.sensevoice_status_msg =
                            Some(format!("正在启动 {} 下载…", preview_model.as_str()));
                        d.download_sensevoice(preview_model);
                    } else {
                        s.push_toast(
                            format!("演示模式下不执行 {} 网络下载", preview_model.as_str()),
                            false,
                        );
                    }
                },
            ));
        }
        if prev_ready && !prev_is_active {
            detail_actions = detail_actions.child(theme::action_btn(
                t,
                "sv-activate-btn",
                &format!("设为启用版本 ({})", preview_model.as_str()),
                true,
                is_downloading || !runtime_ok || !tokens_ok,
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.set_sensevoice_model(preview_model);
                    } else {
                        s.push_toast(
                            format!("演示模式：已启用 {}", preview_model.as_str()),
                            false,
                        );
                    }
                },
            ));
        }
        if prev_state != ArtifactState::Missing {
            detail_actions = detail_actions
                .child(theme::action_btn(
                    t,
                    "sv-verify-btn",
                    "校验文件",
                    false,
                    is_downloading,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.verify_sensevoice();
                        } else {
                            s.push_toast("演示模式：校验完成", false);
                        }
                    },
                ))
                .child(theme::danger_btn(
                    t,
                    "sv-delete-btn",
                    &format!("删除 {}", preview_model.as_str()),
                    move |s: &mut AppState, _| {
                        s.request_confirm(ConfirmAction::DeleteSenseVoice {
                            model: preview_model,
                        });
                    },
                ));
        }
    }

    let detail_box = col()
        .key(format!("sv-detail-{}", preview_model.as_str()))
        .w_full()
        .padding(12.0)
        .radius(t.r_md())
        .fill(t.bg_elevated)
        .border(t.hair, t.border_subtle)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text(match preview_model {
                        SenseVoiceModelId::Int8 => "SenseVoice Int8（量化 · 推荐日常使用）",
                        SenseVoiceModelId::Float32 => "SenseVoice Float32（全精度 · 占用更高）",
                    })
                    .font(t.body_medium())
                    .color(t.text)
                    .grow(1.0),
                )
                .child(theme::pill(
                    t,
                    if prev_is_active && prev_full_ready {
                        "当前启用"
                    } else if prev_is_active {
                        "当前默认（待安装）"
                    } else if prev_ready {
                        "已安装未启用"
                    } else {
                        "未安装"
                    },
                    if prev_full_ready && prev_is_active {
                        t.ok
                    } else if prev_ready {
                        t.info
                    } else {
                        t.warn
                    },
                    if prev_full_ready && prev_is_active {
                        t.ok_soft
                    } else if prev_ready {
                        t.info_soft
                    } else {
                        t.warn_soft
                    },
                )),
        )
        .child(theme::kv_row(
            t,
            "模型体积",
            &if prev_dl > 0 && prev_dl < prev_total {
                format!("{} / {}", format_bytes_mb(prev_dl), prev_size_label)
            } else {
                format!("{prev_size_label}（另需共享运行时约 21 MB + 词表）")
            },
            false,
        ))
        .child(theme::kv_row(t, "安装状态", theme::artifact_state_label(prev_state), false))
        .child(theme::kv_row(t, "校验状态", prev_verify_label, false))
        .child(theme::kv_row(
            t,
            "共享组件",
            &format!(
                "运行时 {} · tokens 词表 {}",
                if runtime_ok { "已校验" } else { "未安装" },
                if tokens_ok { "已校验" } else { "未安装" }
            ),
            false,
        ))
        .child(detail_actions);

    card = card.child(detail_box);

    if let Some(pct) = s.settings.sensevoice_progress_pct {
        card = card.child(
            rune_kit::Progress::new(Some(pct))
                .label(
                    s.settings
                        .sensevoice_status_msg
                        .as_deref()
                        .unwrap_or("下载中…"),
                )
                .show_value()
                .build(t.kit),
        );
    }

    // Independent dual-variant overview list (both Int8 & Float32 can coexist)
    let mut overview = col().w_full().gap(6.0);
    for id in [SenseVoiceModelId::Int8, SenseVoiceModelId::Float32] {
        let (st_val, dl_b, tot_b) = model_info(id);
        let ready = st_val == ArtifactState::Ready;
        let is_act = id == active_model;
        let is_prev = id == preview_model;
        let size_str = format_bytes_mb(tot_b.max(default_model_size(id)));
        overview = overview.child(
            row()
                .key(format!("sv-row-{}", id.as_str()))
                .role("button")
                .label(format!("选择查看 {}", id.as_str()))
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(if is_prev { t.accent_soft } else { t.bg_input })
                .border(
                    t.hair,
                    if is_prev {
                        t.accent.alpha(0.55)
                    } else {
                        t.border_subtle
                    },
                )
                .hover_fill(if is_prev { t.accent_soft } else { t.bg_hover })
                .focusable(true)
                .on_press(move |s: &mut AppState| {
                    s.settings.sensevoice_preview_model = Some(id);
                    s.settings.sensevoice_error = None;
                })
                .items_center()
                .gap(8.0)
                .child(text(id.as_str()).font(t.mono()).color(t.text).w(80.0))
                .child(
                    text(if dl_b > 0 && dl_b < tot_b {
                        format!("{} / {}", format_bytes_mb(dl_b), size_str)
                    } else {
                        size_str
                    })
                    .font(t.caption())
                    .color(t.text_muted)
                    .w(110.0),
                )
                .child(
                    text(theme::artifact_state_label(st_val))
                        .font(t.caption())
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(if is_act {
                    theme::pill(t, "当前启用", t.ok, t.ok_soft)
                } else if ready {
                    theme::pill(t, "已安装", t.info, t.info_soft)
                } else {
                    theme::pill(t, "待下载", t.text_muted, t.bg_active)
                }),
        );
    }
    card = card.child(overview);

    const CPU_KINDS: &[vedionotes_core::local_resources::ResourceKind] = &[
        vedionotes_core::local_resources::ResourceKind::SenseVoiceRuntime,
        vedionotes_core::local_resources::ResourceKind::SenseVoiceModel,
        vedionotes_core::local_resources::ResourceKind::SenseVoiceTokens,
        vedionotes_core::local_resources::ResourceKind::FasterWhisperPython,
        vedionotes_core::local_resources::ResourceKind::FasterWhisperModel,
        vedionotes_core::local_resources::ResourceKind::OpenAiWhisperPython,
        vedionotes_core::local_resources::ResourceKind::OpenAiWhisperModel,
    ];
    let cpu_resources = super::super::resource_widgets::scoped_resource_section(
        s,
        t,
        "cpu-resources",
        "引用本地 CPU 引擎与模型（只读引用）",
        "复用已有 SenseVoice、faster-whisper、OpenAI Whisper 模型与 Python/venv/uv 环境，绝不复制或删除原文件。",
        CPU_KINDS,
        s.settings.cpu_manual_kind,
        &s.settings.cpu_manual_path_input,
        |st, k| st.settings.cpu_manual_kind = k,
        |st| &mut st.settings.cpu_manual_path_input,
    );

    let mut root = col().w_full().gap(t.s4()).child(card).child(cpu_resources);
    if let Some(banner) = super::super::resource_widgets::inline_test_transcribe_banner(
        s,
        t,
        &[
            vedionotes_core::local_resources::TranscriptionEngineKind::SenseVoice,
            vedionotes_core::local_resources::TranscriptionEngineKind::FasterWhisper,
            vedionotes_core::local_resources::TranscriptionEngineKind::OpenAiWhisper,
        ],
    ) {
        root = root.child(banner);
    }
    root
}
