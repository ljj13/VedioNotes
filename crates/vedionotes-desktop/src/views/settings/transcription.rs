//! Transcription settings: CPU (SenseVoice), GPU (whisper.cpp + CUDA), and Online ASR profiles.

use rune::{El, col, row, text};
use vedionotes_core::artifact_download::ArtifactState;
use vedionotes_core::cuda_runtime::{CudaRuntimeState, LocalComputeMode};
use vedionotes_core::domain::{SecretInput, SenseVoiceLanguage, TranscriptionMode};
use vedionotes_core::profiles::{
    OnlineTranscriptionOptions, TranscriptionProfile, TranscriptionProviderKind,
};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;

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
        TranscriptionTab::Cpu => cpu_panel(s, t),
        TranscriptionTab::Gpu => gpu_panel(s, t),
        TranscriptionTab::Online => online_panel(s, t),
    };

    col()
        .w_full()
        .gap(t.s4())
        .child(row().w_full().items_center().child(sub_tabs))
        .child(panel)
}

fn cpu_panel(s: &AppState, t: Tokens) -> El {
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
                .child(theme::danger_btn(t, "sv-delete-btn", "删除当前模型", move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.delete_sensevoice(selected_model);
                    } else {
                        s.push_toast("演示模式下不删除本地文件", false);
                    }
                })),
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
                    .child(text(format!("{:?}", m.state)).font(t.caption()).color(t.text_muted).grow(1.0))
                    .child(theme::pill(
                        t,
                        if ready { "已就绪" } else { "待下载" },
                        if ready { t.ok } else { t.text_muted },
                        if ready { t.ok_soft } else { t.bg_active },
                    )),
            );
        }
    }

    card
}

fn gpu_panel(s: &AppState, t: Tokens) -> El {
    let cuda = s.settings.cuda_status.as_ref();
    let gpu_name = cuda
        .and_then(|c| c.gpu_name.as_deref())
        .unwrap_or("未检测到 NVIDIA CUDA 设备（自动回退 CPU）");
    let compute_mode = cuda.map(|c| c.compute_mode).unwrap_or(LocalComputeMode::Auto);
    let cuda_ready = cuda.map(|c| c.state == CudaRuntimeState::Ready).unwrap_or(false);
    let whisper_active = s.current_transcription_mode() == TranscriptionMode::WhisperLocal;

    let compute_labels = ["自动 (CUDA 优先)", "仅 CPU"];
    let compute_idx = match compute_mode {
        LocalComputeMode::Auto => 0,
        LocalComputeMode::Cpu => 1,
    };
    let compute_picker = theme::segmented_tabs(
        t,
        "gpu-compute-picker",
        &compute_labels,
        compute_idx,
        |s: &mut AppState, idx, _| {
            let mode = if idx == 1 {
                LocalComputeMode::Cpu
            } else {
                LocalComputeMode::Auto
            };
            if let Some(d) = s.dispatcher() {
                d.set_local_compute_mode(mode);
            }
        },
    );

    let mut cuda_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("CUDA 运行时（whisper.cpp v1.8.3）").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "whisper-enable-mode",
                    if whisper_active { "当前已启用" } else { "设为当前模式" },
                    !whisper_active,
                    whisper_active,
                    |s: &mut AppState, _| {
                        let langs = s.current_sensevoice_languages();
                        if let Some(d) = s.dispatcher() {
                            d.set_transcription_preferences(TranscriptionMode::WhisperLocal, langs);
                        }
                        s.push_toast("已切换为 Whisper 本地模式", false);
                    },
                )),
        )
        .child(theme::kv_row(t, "检测到的 GPU", gpu_name, false))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("计算策略").font(t.label()).color(t.text_secondary).w(116.0))
                .child(compute_picker),
        )
        .child(theme::kv_row(
            t,
            "组件校验",
            "SHA-256 固定清单校验 · 隔离安装不污染系统目录",
            false,
        ))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(theme::action_btn(
                    t,
                    "cuda-download-btn",
                    if cuda_ready { "重新校验 CUDA" } else { "下载 CUDA 运行时" },
                    !cuda_ready,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.download_cuda();
                        } else {
                            s.push_toast("演示模式下不执行 CUDA 下载", false);
                        }
                    },
                ))
                .child(theme::danger_btn(t, "cuda-delete-btn", "移除 CUDA", |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.delete_cuda();
                    }
                })),
        );

    if let Some((dl, total)) = s.settings.cuda_progress {
        let pct = if total > 0 { Some((dl as f32 / total as f32).clamp(0.0, 1.0)) } else { None };
        cuda_card = cuda_card.child(
            rune_kit::Progress::new(pct)
                .label("CUDA 运行时下载中…")
                .show_value()
                .build(t.kit),
        );
    }

    let mut models_card = theme::card(t)
        .w_full()
        .child(text("本地 whisper.cpp 模型管理").font(t.section_title()).color(t.text))
        .child(
            text("模型保存在应用数据目录 models/whisper.cpp 下，优先从 Hugging Face 获取，失败时自动尝试 ModelScope。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        );

    if s.settings.local_models.is_empty() {
        for (name, size) in [
            ("tiny", "75 MB"),
            ("base", "142 MB"),
            ("small", "466 MB"),
            ("medium", "1.50 GB"),
            ("large-v3-turbo", "1.62 GB"),
        ] {
            let model_id = name.to_string();
            models_card = models_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .child(text(name).font(t.mono()).color(t.text).w(140.0))
                    .child(text(size).font(t.caption()).color(t.text_muted).grow(1.0))
                    .child(theme::pill(t, "未下载", t.text_muted, t.bg_active))
                    .child(theme::action_btn(
                        t,
                        &format!("whisper-dl-{name}"),
                        "下载",
                        false,
                        false,
                        move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                d.download_local_model(model_id.clone());
                            } else {
                                s.push_toast(format!("演示模式下跳过下载 {model_id}"), false);
                            }
                        },
                    )),
            );
        }
    } else {
        for model in &s.settings.local_models {
            let mid = model.id.clone();
            let mid_del = model.id.clone();
            let ready = format!("{:?}", model.state).contains("Ready");
            let pct_str = s
                .settings
                .local_model_progress
                .get(&model.id)
                .map(|(d, total)| {
                    if *total > 0 {
                        format!("{:.0}%", *d as f64 / *total as f64 * 100.0)
                    } else {
                        "下载中".into()
                    }
                });
            let state_label = pct_str.unwrap_or_else(|| format!("{:?}", model.state));
            models_card = models_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .child(text(&model.id).font(t.mono()).color(t.text).w(150.0))
                    .child(
                        text(format!("{:.1} MB", model.total_bytes as f64 / 1024.0 / 1024.0))
                            .font(t.caption())
                            .color(t.text_muted)
                            .grow(1.0),
                    )
                    .child(theme::pill(
                        t,
                        &state_label,
                        if model.is_current { t.ok } else { t.text_secondary },
                        if model.is_current { t.ok_soft } else { t.bg_active },
                    ))
                    .child(if ready {
                        theme::danger_btn(t, &format!("whisper-del-{}", model.id), "删除", move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                d.delete_local_model(mid_del.clone());
                            }
                        })
                    } else {
                        theme::action_btn(t, &format!("whisper-dl-{}", model.id), "下载", false, false, move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                d.download_local_model(mid.clone());
                            }
                        })
                    }),
            );
        }
    }

    col().w_full().gap(t.s4()).child(cuda_card).child(models_card)
}

fn online_panel(s: &AppState, t: Tokens) -> El {
    let online_active = s.current_transcription_mode() == TranscriptionMode::OnlineProfile;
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
                        }
                        s.push_toast("已切换为在线转写模式", false);
                    },
                )),
        )
        .child(
            text("支持腾讯云 Flash ASR、MiMo ASR 与自定义 OpenAI 兼容转写；额度不足时自动切换备用转写档，凭据独立存储于系统凭据库。")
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
            for tp in &p.transcription_profiles {
                let is_active = p.active_transcription_profile_id.as_deref() == Some(&tp.id);
                let tid_act = tp.id.clone();
                let tid_test = tp.id.clone();
                let tid_del = tp.id.clone();
                profiles_card = profiles_card.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .radius(t.r_sm())
                        .fill(if is_active { t.accent_soft } else { t.bg_elevated })
                        .border(t.hair, if is_active { t.accent } else { t.border_subtle })
                        .items_center()
                        .gap(8.0)
                        .child(theme::status_dot(if is_active { t.ok } else { t.text_muted }, 6.0))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(text(&tp.name).font(t.body_medium()).color(t.text))
                                .child(text(format!("{} · {}", tp.model, tp.base_url)).font(t.mono()).color(t.text_muted).truncate()),
                        )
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
                                if let Some(d) = s.dispatcher() {
                                    d.delete_profile("transcription", tid_del.clone());
                                }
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
                        s.settings.asr_base_url_input.replace_text("https://api.xiaomimimo.com");
                    }
                    if s.settings.asr_model_input.text.is_empty() {
                        s.settings.asr_model_input.replace_text("mimo-v2.5-asr");
                    }
                }
                2 => {
                    if s.settings.asr_base_url_input.text.is_empty() {
                        s.settings.asr_base_url_input.replace_text("https://asr.cloud.tencent.com");
                    }
                    if s.settings.asr_model_input.text.is_empty() {
                        s.settings.asr_model_input.replace_text("16k_zh");
                    }
                }
                _ => {}
            }
        },
    );

    let mut editor = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("添加 / 更新在线转写配置档").font(t.section_title()).color(t.text).grow(1.0))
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
                    .placeholder("腾讯云 Secret Key（加密存入系统凭据库）")
                    .on_edit(|s: &mut AppState| &mut s.settings.asr_secret_key_input)
                    .build(t.kit),
            );
    } else {
        editor = editor.child(
            rune_kit::TextInput::new(&s.settings.asr_key_input)
                .width(None)
                .secure()
                .placeholder("API Key（安全写入系统凭据库）")
                .on_edit(|s: &mut AppState| &mut s.settings.asr_key_input)
                .build(t.kit),
        );
    }

    editor = editor.child(
        row().w_full().justify_end().child(theme::action_btn(
            t,
            "asr-save-btn",
            "保存配置档",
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
                let profile = TranscriptionProfile {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    provider,
                    base_url,
                    model,
                    online_options: OnlineTranscriptionOptions::default(),
                    enabled: true,
                    built_in: false,
                };
                if let Some(d) = s.dispatcher() {
                    d.save_transcription_profile(profile, cred);
                    s.settings.asr_key_input.clear();
                    s.settings.asr_secret_key_input.clear();
                } else {
                    s.push_toast("演示模式下跳过保存配置档", false);
                }
            },
        )),
    );

    col().w_full().gap(t.s4()).child(profiles_card).child(editor)
}
