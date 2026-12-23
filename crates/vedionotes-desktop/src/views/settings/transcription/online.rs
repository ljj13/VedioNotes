//! Online ASR transcription profiles panel with fallback profile selector,
//! profile editing, `OnlineTranscriptionOptions` (language/timeout/concurrency),
//! and confirm-modal deletion.

use rune::{El, col, row, text};
use vedionotes_core::domain::{SecretInput, TranscriptionMode};
use vedionotes_core::profiles::{
    OnlineTranscriptionLanguage, OnlineTranscriptionOptions, TranscriptionProfile,
    TranscriptionProviderKind,
};

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let online_active = s.current_transcription_mode() == TranscriptionMode::OnlineProfile;
    let fallback_id = s
        .settings
        .profiles
        .as_ref()
        .and_then(|p| p.fallback_transcription_profile_id.as_deref());

    let mut profiles_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("在线转写配置档").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "online-enable-mode",
                    if online_active { "当前已启用" } else { "启用在线模式" },
                    !online_active,
                    online_active,
                    |s: &mut AppState, _| {
                        let langs = s.current_sensevoice_languages();
                        if let Some(d) = s.dispatcher() {
                            d.set_transcription_preferences(TranscriptionMode::OnlineProfile, langs);
                        } else {
                            s.push_toast("演示模式：已切换为在线转写模式", false);
                        }
                    },
                )),
        )
        .child(
            text("支持腾讯云 Flash ASR、MiMo ASR 与自定义 OpenAI 兼容转写；额度不足或失败时自动切换备用转写档。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        );

    if let Some(p) = &s.settings.profiles {
        if p.transcription_profiles.is_empty() {
            profiles_card = profiles_card.child(
                text("尚未配置在线转写配置档。").font(t.caption()).color(t.text_muted),
            );
        } else {
            // Fallback selector summary row
            let fallback_label = fallback_id
                .and_then(|fid| p.transcription_profiles.iter().find(|x| x.id == fid))
                .map(|x| x.name.as_str())
                .unwrap_or("未设置（不自动回退）");
            let mut fb_row = row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(t.bg_input)
                .border(t.hair, t.border_subtle)
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("备用转写档：").font(t.label()).color(t.text_secondary))
                .child(theme::pill(
                    t,
                    fallback_label,
                    if fallback_id.is_some() { t.info } else { t.text_muted },
                    if fallback_id.is_some() { t.info_soft } else { t.bg_elevated },
                ))
                .child(rune::el().grow(1.0));
            if fallback_id.is_some() {
                fb_row = fb_row.child(theme::action_btn(
                    t,
                    "asr-fallback-clear",
                    "清除备用",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.set_fallback_transcription_profile(None);
                        } else if let Some(prof) = &mut s.settings.profiles {
                            prof.fallback_transcription_profile_id = None;
                            s.push_toast("已清除备用转写配置档", false);
                        }
                    },
                ));
            }
            profiles_card = profiles_card.child(fb_row);

            for tp in &p.transcription_profiles {
                let is_active = p.active_transcription_profile_id.as_deref() == Some(&tp.id);
                let is_fallback = fallback_id == Some(tp.id.as_str());
                let tid_act = tp.id.clone();
                let tid_fb = tp.id.clone();
                let tid_test = tp.id.clone();
                let tid_del = tp.id.clone();
                let tname_del = tp.name.clone();
                let tp_edit = tp.clone();
                let opt_badge = format!(
                    "{} · {}s · ×{}",
                    tp.online_options.language.as_str(),
                    tp.online_options.timeout_ms / 1000,
                    tp.online_options.max_concurrency
                );

                profiles_card = profiles_card.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .radius(t.r_sm())
                        .fill(if is_active { t.accent_soft } else { t.bg_elevated })
                        .border(t.hair, if is_active { t.accent } else { t.border_subtle })
                        .items_center()
                        .gap(6.0)
                        .flex_wrap()
                        .child(crate::brand_icons::engine_badge(
                            t,
                            if tp.id.contains("groq") || tp.base_url.contains("groq") {
                                "groq"
                            } else if tp.provider == vedionotes_core::profiles::TranscriptionProviderKind::TencentFlash {
                                "tencent"
                            } else if tp.provider == vedionotes_core::profiles::TranscriptionProviderKind::MimoAsr {
                                "mimo"
                            } else {
                                "whisper"
                            },
                            28.0,
                            16.0,
                        ))
                        .child(theme::status_dot(
                            if is_active {
                                t.ok
                            } else if is_fallback {
                                t.info
                            } else {
                                t.text_muted
                            },
                            6.0,
                        ))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(160.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(6.0)
                                        .child(text(&tp.name).font(t.body_medium()).color(t.text))
                                        .child(theme::pill(
                                            t,
                                            &opt_badge,
                                            t.text_muted,
                                            t.bg_active,
                                        )),
                                )
                                .child(
                                    text(format!("{} · {}", tp.model, tp.base_url))
                                        .font(t.mono())
                                        .color(t.text_muted)
                                        .truncate(),
                                ),
                        )
                        .child(theme::action_btn(
                            t,
                            &format!("asr-edit-{}", tp.id),
                            "编辑",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                s.settings.editing_asr_id = Some(tp_edit.id.clone());
                                s.settings.asr_provider_kind = match tp_edit.provider {
                                    TranscriptionProviderKind::MimoAsr => 1,
                                    TranscriptionProviderKind::TencentFlash => 2,
                                    TranscriptionProviderKind::OpenAiCompatible
                                    | TranscriptionProviderKind::LocalWhisperCpp => 0,
                                };
                                s.settings.asr_name_input.replace_text(&tp_edit.name);
                                s.settings.asr_base_url_input.replace_text(&tp_edit.base_url);
                                s.settings.asr_model_input.replace_text(&tp_edit.model);
                                s.settings.asr_lang_idx = match tp_edit.online_options.language {
                                    OnlineTranscriptionLanguage::Auto => 0,
                                    OnlineTranscriptionLanguage::Zh => 1,
                                    OnlineTranscriptionLanguage::En => 2,
                                    OnlineTranscriptionLanguage::Ja => 3,
                                    OnlineTranscriptionLanguage::Ko => 4,
                                    OnlineTranscriptionLanguage::Yue => 5,
                                };
                                s.settings
                                    .asr_timeout_input
                                    .replace_text(&tp_edit.online_options.timeout_ms.to_string());
                                s.settings.asr_concurrency_input.replace_text(
                                    &tp_edit.online_options.max_concurrency.to_string(),
                                );
                                s.settings.asr_key_input.clear();
                                s.settings.asr_secret_key_input.clear();
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("asr-test-{}", tp.id),
                            "测试",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.test_profile("transcription", tid_test.clone());
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("asr-fallback-{}", tp.id),
                            if is_fallback { "已设为备用" } else { "设为备用" },
                            is_fallback,
                            is_active || is_fallback,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.set_fallback_transcription_profile(Some(tid_fb.clone()));
                                } else if let Some(prof) = &mut s.settings.profiles {
                                    prof.fallback_transcription_profile_id = Some(tid_fb.clone());
                                    s.push_toast("已设置备用转写配置档", false);
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("asr-use-{}", tp.id),
                            if is_active { "使用中" } else { "启用" },
                            is_active,
                            is_active,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.set_active_profile("transcription", tid_act.clone());
                                }
                            },
                        ))
                        .child(theme::danger_btn(
                            t,
                            &format!("asr-del-{}", tp.id),
                            "删除",
                            move |s: &mut AppState, _| {
                                s.request_confirm(ConfirmAction::DeleteProfile {
                                    profile_type: "transcription",
                                    profile_id: tid_del.clone(),
                                    name: tname_del.clone(),
                                });
                            },
                        )),
                );
            }
        }
    }

    if let Some(msg) = &s.settings.profile_test_status {
        let ok = s.settings.profile_test_ok.unwrap_or(false);
        profiles_card = profiles_card.child(
            text(msg)
                .font(t.caption())
                .color(if ok { t.ok } else { t.err })
                .wrap(),
        );
    }

    let kind_labels = ["OpenAI 兼容", "MiMo ASR", "腾讯云 Flash"];
    let kind_picker = theme::segmented_tabs(
        t,
        "asr-kind-picker",
        &kind_labels,
        s.settings.asr_provider_kind,
        |s: &mut AppState, idx, _| {
            s.settings.asr_provider_kind = idx;
            match idx {
                1 => {
                    if s.settings.asr_base_url_input.text.is_empty() {
                        s.settings
                            .asr_base_url_input
                            .replace_text("https://api.xiaomimimo.com");
                    }
                    if s.settings.asr_model_input.text.is_empty() {
                        s.settings.asr_model_input.replace_text("mimo-v2.5-asr");
                    }
                }
                2 => {
                    if s.settings.asr_base_url_input.text.is_empty() {
                        s.settings
                            .asr_base_url_input
                            .replace_text("https://asr.cloud.tencent.com");
                    }
                    if s.settings.asr_model_input.text.is_empty() {
                        s.settings.asr_model_input.replace_text("16k_zh");
                    }
                }
                _ => {}
            }
        },
    );

    let lang_labels = ["自动", "中文", "英文", "日文", "韩文", "粤语"];
    let lang_picker = theme::segmented_tabs(
        t,
        "asr-lang-picker",
        &lang_labels,
        s.settings.asr_lang_idx.min(5),
        |s: &mut AppState, idx, _| s.settings.asr_lang_idx = idx,
    );

    let editing_existing = s.settings.editing_asr_id.is_some();
    let mut editor = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text(if editing_existing {
                        "编辑在线转写配置档"
                    } else {
                        "新增在线转写配置档"
                    })
                    .font(t.section_title())
                    .color(t.text)
                    .grow(1.0),
                )
                .child(kind_picker),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.asr_name_input)
                .width(None)
                .placeholder("配置档名称")
                .on_edit(|s: &mut AppState| &mut s.settings.asr_name_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.asr_base_url_input)
                .width(None)
                .placeholder("基础地址，如 https://api.xiaomimimo.com")
                .on_edit(|s: &mut AppState| &mut s.settings.asr_base_url_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.asr_model_input)
                .width(None)
                .placeholder("模型 ID，如 mimo-v2.5-asr / 16k_zh")
                .on_edit(|s: &mut AppState| &mut s.settings.asr_model_input)
                .build(t.kit),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("识别语言").font(t.label()).color(t.text_secondary).w(68.0))
                .child(lang_picker),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).gap(4.0).child(text("超时 (ms, 5000–300000)").font(t.caption()).color(t.text_muted)).child(
                        rune_kit::TextInput::new(&s.settings.asr_timeout_input)
                            .width(None)
                            .placeholder("60000")
                            .on_edit(|s: &mut AppState| &mut s.settings.asr_timeout_input)
                            .build(t.kit),
                    ),
                )
                .child(
                    col().grow(1.0).min_w(0.0).gap(4.0).child(text("最大并发分片 (1–10)").font(t.caption()).color(t.text_muted)).child(
                        rune_kit::TextInput::new(&s.settings.asr_concurrency_input)
                            .width(None)
                            .placeholder("2")
                            .on_edit(|s: &mut AppState| &mut s.settings.asr_concurrency_input)
                            .build(t.kit),
                    ),
                ),
        );

    if s.settings.asr_provider_kind == 2 {
        editor = editor
            .child(
                rune_kit::TextInput::new(&s.settings.asr_app_id_input)
                    .width(None)
                    .placeholder("腾讯云 App ID")
                    .on_edit(|s: &mut AppState| &mut s.settings.asr_app_id_input)
                    .build(t.kit),
            )
            .child(
                rune_kit::TextInput::new(&s.settings.asr_secret_id_input)
                    .width(None)
                    .placeholder("腾讯云 Secret ID")
                    .on_edit(|s: &mut AppState| &mut s.settings.asr_secret_id_input)
                    .build(t.kit),
            )
            .child(
                rune_kit::TextInput::new(&s.settings.asr_secret_key_input)
                    .width(None)
                    .secure()
                    .placeholder("腾讯云 Secret Key（留空则保持原凭据不变）")
                    .on_edit(|s: &mut AppState| &mut s.settings.asr_secret_key_input)
                    .build(t.kit),
            );
    } else {
        editor = editor.child(
            rune_kit::TextInput::new(&s.settings.asr_key_input)
                .width(None)
                .secure()
                .placeholder("API Key（留空则保持原凭据不变）")
                .on_edit(|s: &mut AppState| &mut s.settings.asr_key_input)
                .build(t.kit),
        );
    }

    let mut btn_row = row().w_full().justify_end().gap(8.0);
    if editing_existing {
        btn_row = btn_row.child(theme::action_btn(
            t,
            "asr-cancel-edit",
            "取消编辑",
            false,
            false,
            |s: &mut AppState, _| s.settings.clear_asr_editor(),
        ));
    }
    btn_row = btn_row.child(theme::action_btn(
        t,
        "asr-save-btn",
        if editing_existing { "保存修改" } else { "保存配置档" },
        true,
        false,
        |s: &mut AppState, _| {
            let name = s.settings.asr_name_input.text.trim().to_string();
            let base_url = s.settings.asr_base_url_input.text.trim().to_string();
            let model = s.settings.asr_model_input.text.trim().to_string();
            if name.is_empty() || base_url.is_empty() || model.is_empty() {
                s.push_toast("请完整填写名称、基础地址与模型 ID", true);
                return;
            }
            let provider = match s.settings.asr_provider_kind {
                1 => TranscriptionProviderKind::MimoAsr,
                2 => TranscriptionProviderKind::TencentFlash,
                _ => TranscriptionProviderKind::OpenAiCompatible,
            };
            let language = match s.settings.asr_lang_idx {
                1 => OnlineTranscriptionLanguage::Zh,
                2 => OnlineTranscriptionLanguage::En,
                3 => OnlineTranscriptionLanguage::Ja,
                4 => OnlineTranscriptionLanguage::Ko,
                5 => OnlineTranscriptionLanguage::Yue,
                _ => OnlineTranscriptionLanguage::Auto,
            };
            let timeout_ms = s
                .settings
                .asr_timeout_input
                .text
                .trim()
                .parse::<u64>()
                .unwrap_or(60_000)
                .clamp(5_000, 300_000);
            let max_concurrency = s
                .settings
                .asr_concurrency_input
                .text
                .trim()
                .parse::<u8>()
                .unwrap_or(2)
                .clamp(1, 10);
            let cred = if s.settings.asr_provider_kind == 2 {
                let app_id = s.settings.asr_app_id_input.text.trim().to_string();
                let secret_id = s.settings.asr_secret_id_input.text.trim().to_string();
                let secret_key = s.settings.asr_secret_key_input.text.trim().to_string();
                (!app_id.is_empty() && !secret_id.is_empty() && !secret_key.is_empty())
                    .then_some(SecretInput::Tencent {
                        app_id,
                        secret_id,
                        secret_key,
                    })
            } else {
                let api_key = s.settings.asr_key_input.text.trim().to_string();
                (!api_key.is_empty()).then_some(SecretInput::Bearer { api_key })
            };
            let id = s
                .settings
                .editing_asr_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            let profile = TranscriptionProfile {
                id,
                name,
                provider,
                base_url,
                model,
                online_options: OnlineTranscriptionOptions {
                    language,
                    timeout_ms,
                    max_concurrency,
                },
                enabled: true,
                built_in: false,
            };
            if let Some(d) = s.dispatcher() {
                d.save_transcription_profile(profile, cred);
                s.settings.clear_asr_editor();
            } else {
                s.push_toast("演示模式下跳过保存配置档", false);
            }
        },
    ));

    editor = editor.child(btn_row);

    // Integrated Local HTTP transcription services (whisper.cpp server / faster-whisper server / etc.)
    let http_entries: Vec<&vedionotes_core::local_resources::LocalResourceEntry> = s
        .settings
        .local_resources
        .resources
        .iter()
        .filter(|r| r.kind == vedionotes_core::local_resources::ResourceKind::LocalHttpService)
        .collect();
    let mut http_card = theme::card(t)
        .key("online-local-http-card")
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(crate::brand_icons::engine_badge(t, "http", 24.0, 14.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text("本地 HTTP 转写服务").font(t.section_title()).color(t.text))
                        .child(
                            text("连接已运行的本地 OpenAI 兼容 /audio/transcriptions 服务（如 whisper-server、faster-whisper-server）")
                                .font(t.caption())
                                .color(t.text_muted)
                                .wrap(),
                        ),
                ),
        );

    for entry in http_entries {
        http_card = http_card.child(super::super::resource_widgets::resource_entry_row(s, t, entry));
    }

    http_card = http_card.child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .flex_wrap()
            .child(
                col().w(160.0).min_w(120.0).child(
                    rune_kit::TextInput::new(&s.settings.http_name_input)
                        .width(None)
                        .placeholder("服务名称（可选）")
                        .on_edit(|s: &mut AppState| &mut s.settings.http_name_input)
                        .build(t.kit),
                ),
            )
            .child(
                col().grow(1.0).min_w(200.0).child(
                    rune_kit::TextInput::new(&s.settings.http_url_input)
                        .width(None)
                        .placeholder("http://127.0.0.1:8080/v1")
                        .on_edit(|s: &mut AppState| &mut s.settings.http_url_input)
                        .build(t.kit),
                ),
            )
            .child(theme::action_btn(
                t,
                "online-http-add",
                "添加服务",
                true,
                false,
                |s: &mut AppState, _| {
                    let url = s.settings.http_url_input.text.trim().to_string();
                    let name = s.settings.http_name_input.text.trim().to_string();
                    if url.is_empty() {
                        s.push_toast("请填写本地 HTTP 服务地址", true);
                        return;
                    }
                    let name_opt = (!name.is_empty()).then_some(name);
                    if let Some(d) = s.dispatcher() {
                        d.add_local_resource(
                            name_opt,
                            vedionotes_core::local_resources::ResourceKind::LocalHttpService,
                            vedionotes_core::local_resources::ResourceOrigin::ExternalHttp,
                            url,
                            None,
                            true,
                            None,
                        );
                        s.settings.http_name_input.clear();
                    } else {
                        match s.settings.local_resources.add_reference_dedup(
                            name_opt,
                            vedionotes_core::local_resources::ResourceKind::LocalHttpService,
                            vedionotes_core::local_resources::ResourceOrigin::ExternalHttp,
                            &url,
                            None,
                            true,
                        ) {
                            Ok((_, changed)) if changed => {
                                s.settings.http_name_input.clear();
                                s.push_toast("已添加本地 HTTP 服务引用", false);
                            }
                            Ok(_) => {}
                            Err(e) => s.push_toast(e.message, true),
                        }
                    }
                },
            )),
    );

    let mut root = col()
        .w_full()
        .gap(t.s4())
        .child(profiles_card)
        .child(editor)
        .child(http_card);
    if let Some(banner) = super::super::resource_widgets::inline_test_transcribe_banner(
        s,
        t,
        &[vedionotes_core::local_resources::TranscriptionEngineKind::LocalHttp],
    ) {
        root = root.child(banner);
    }
    root
}
