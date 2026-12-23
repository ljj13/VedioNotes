//! Settings -> 本地资源管理 & Decoupled Transcription Engine Test Workbench.
//!
//! Strictly read-only reference semantics: external files/engines/HTTP services are NEVER
//! copied, moved, overwritten, modified, or deleted when referenced, dereferenced, or relocated.

use std::path::PathBuf;

use rune::{El, TextEdit, col, el, row, text};
use vedionotes_core::local_resources::{
    ComputeDevice, ResourceKind, ResourceOrigin, ResourceStatus, TestTranscribeRequest,
    TranscriptionEngineKind,
};

use crate::brand_icons;
use crate::icons;
use crate::state::AppState;
use crate::theme::{self, Tokens};

const MANUAL_KINDS: &[ResourceKind] = &[
    ResourceKind::WhisperCppModel,
    ResourceKind::WhisperCppCli,
    ResourceKind::FasterWhisperModel,
    ResourceKind::FasterWhisperPython,
    ResourceKind::OpenAiWhisperModel,
    ResourceKind::OpenAiWhisperPython,
    ResourceKind::SenseVoiceModel,
    ResourceKind::SenseVoiceTokens,
    ResourceKind::SenseVoiceRuntime,
    ResourceKind::Ffmpeg,
    ResourceKind::YtDlp,
    ResourceKind::CudaRuntime,
    ResourceKind::LocalHttpService,
];

fn fmt_size(bytes: Option<u64>) -> String {
    match bytes {
        Some(b) if b >= 1_073_741_824 => format!("{:.2} GB", b as f64 / 1_073_741_824.0),
        Some(b) if b >= 1_048_576 => format!("{:.1} MB", b as f64 / 1_048_576.0),
        Some(b) if b >= 1024 => format!("{:.0} KB", b as f64 / 1024.0),
        Some(b) => format!("{b} B"),
        None => "—".into(),
    }
}

fn kind_engine_icon_key(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::WhisperCppCli | ResourceKind::WhisperCppModel => "whisper_cpp",
        ResourceKind::OpenAiWhisperPython | ResourceKind::OpenAiWhisperModel => "openai_whisper",
        ResourceKind::FasterWhisperPython | ResourceKind::FasterWhisperModel => "faster_whisper",
        ResourceKind::SenseVoiceRuntime
        | ResourceKind::SenseVoiceModel
        | ResourceKind::SenseVoiceTokens => "sensevoice",
        ResourceKind::CudaRuntime => "cuda",
        _ => "mic",
    }
}

fn engine_icon_key(engine: TranscriptionEngineKind) -> &'static str {
    match engine {
        TranscriptionEngineKind::WhisperCpp => "whisper_cpp",
        TranscriptionEngineKind::OpenAiWhisper => "openai_whisper",
        TranscriptionEngineKind::FasterWhisper => "faster_whisper",
        TranscriptionEngineKind::SenseVoice => "sensevoice",
        TranscriptionEngineKind::LocalHttp => "ollama",
        TranscriptionEngineKind::OnlineProfile => "groq",
    }
}

fn styled_input(
    t: Tokens,
    val: &TextEdit,
    placeholder: &str,
    on_edit: impl Fn(&mut AppState) -> &mut TextEdit + 'static,
) -> El {
    col().grow(1.0).min_w(0.0).child(
        rune_kit::TextInput::new(val)
            .width(None)
            .placeholder(placeholder)
            .on_edit(on_edit)
            .build(t.kit),
    )
}

fn chip(
    t: Tokens,
    key: String,
    label: &str,
    active: bool,
    on_press: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let hm = theme::hover_anim(false);
    row()
        .key(key)
        .role("button")
        .label(label)
        .px(9.0)
        .h(24.0)
        .radius(t.r_sm())
        .items_center()
        .fill(if active { t.accent_soft } else { t.bg_elevated })
        .border(t.hair, if active { t.accent } else { t.border_subtle })
        .hover_fill(if active { t.accent_soft } else { t.bg_hover })
        .hover_motion(hm, hm)
        .on_press(on_press)
        .child(
            text(label)
                .font(t.caption())
                .color(if active { t.accent } else { t.text_secondary }),
        )
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let resources = &s.settings.local_resources.resources;
    let origin_filter = s.settings.resource_origin_filter;
    let broken_count = resources
        .iter()
        .filter(|r| r.status != ResourceStatus::Valid && r.status != ResourceStatus::Unchecked)
        .count();

    let top_actions = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            text("外部资源仅保存引用路径，不复制、不移动、不修改原文件；解除引用或清理缓存绝不删除外部文件。")
                .font(t.caption())
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
        .child(theme::action_btn(
            t,
            "res-refresh-btn",
            "重新校验",
            false,
            false,
            |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.load_local_resources();
                }
            },
        ))
        .child(theme::action_btn(
            t,
            "res-scan-btn",
            if s.settings.scanning_resources {
                "检测中…"
            } else {
                "检测本地已有资源"
            },
            true,
            s.settings.scanning_resources,
            |s: &mut AppState, _| {
                s.settings.scanning_resources = true;
                let extra_raw = s.settings.resource_scan_dir_input.text.trim().to_string();
                let extra = if extra_raw.is_empty() {
                    Vec::new()
                } else {
                    vec![PathBuf::from(extra_raw)]
                };
                if let Some(d) = s.dispatcher() {
                    d.scan_local_resources(extra);
                } else {
                    s.settings.scanning_resources = false;
                }
            },
        ));

    let mut filter_bar = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .child(chip(t, "res-filter-all".into(), "全部", origin_filter.is_none(), |s: &mut AppState, _: &mut rune::Tx| {
            s.settings.resource_origin_filter = None;
        }))
        .child(chip(t, "res-filter-managed".into(), "应用托管", origin_filter == Some(ResourceOrigin::Managed), |s: &mut AppState, _: &mut rune::Tx| {
            s.settings.resource_origin_filter = Some(ResourceOrigin::Managed);
        }))
        .child(chip(t, "res-filter-file".into(), "引用本地文件", origin_filter == Some(ResourceOrigin::ExternalFile), |s: &mut AppState, _: &mut rune::Tx| {
            s.settings.resource_origin_filter = Some(ResourceOrigin::ExternalFile);
        }))
        .child(chip(t, "res-filter-engine".into(), "引用本地引擎", origin_filter == Some(ResourceOrigin::ExternalEngine), |s: &mut AppState, _: &mut rune::Tx| {
            s.settings.resource_origin_filter = Some(ResourceOrigin::ExternalEngine);
        }))
        .child(chip(t, "res-filter-http".into(), "本地 HTTP", origin_filter == Some(ResourceOrigin::ExternalHttp), |s: &mut AppState, _: &mut rune::Tx| {
            s.settings.resource_origin_filter = Some(ResourceOrigin::ExternalHttp);
        }));
    if broken_count > 0 {
        filter_bar = filter_bar.child(theme::pill(
            t,
            &format!("{broken_count} 项路径待修复"),
            t.err,
            t.err_soft,
        ));
    }

    // Registered resources list
    let filtered: Vec<_> = resources
        .iter()
        .filter(|r| origin_filter.is_none_or(|f| r.origin == f))
        .cloned()
        .collect();

    let mut list_col = col().w_full().gap(8.0);
    if filtered.is_empty() {
        list_col = list_col.child(
            theme::card(t)
                .w_full()
                .items_center()
                .py(22.0)
                .child(icons::ic(&icons::FOLDER, 20.0, t.text_muted))
                .child(
                    text("尚未添加任何本地资源引用")
                        .font(t.body_medium())
                        .color(t.text_secondary),
                )
                .child(
                    text("点击右上角「检测本地已有资源」扫描 PATH / Hugging Face / Whisper 缓存，或在下方手动添加路径 / HTTP 服务地址。")
                        .font(t.caption())
                        .color(t.text_muted)
                        .wrap(),
                ),
        );
    } else {
        for r in filtered {
            let (st_fg, st_bg) = match r.status {
                ResourceStatus::Valid => (t.ok, t.ok_soft),
                ResourceStatus::Missing => (t.err, t.err_soft),
                ResourceStatus::Invalid => (t.warn, t.warn_soft),
                ResourceStatus::Unchecked => (t.info, t.info_soft),
            };
            let is_relocating = s.settings.relocating_resource_id.as_deref() == Some(&r.id);
            let id_active = r.id.clone();
            let id_remove = r.id.clone();
            let id_reloc_open = r.id.clone();
            let id_reloc_save = r.id.clone();
            let path_fill_model = r.path.clone();
            let kind_copy = r.kind;

            let mut badges = row()
                .w_full()
                .items_center()
                .gap(6.0)
                .flex_wrap()
                .child(text(&r.name).font(t.section_title()).color(t.text))
                .child(theme::pill(t, r.status.label_zh(), st_fg, st_bg))
                .child(theme::pill(t, r.origin.label_zh(), t.text_secondary, t.bg_elevated))
                .child(theme::pill(t, r.format.label_zh(), t.text_muted, t.bg_elevated));
            if r.active {
                badges = badges.child(theme::pill(t, "当前启用", t.accent, t.accent_soft));
            }

            let mut actions = row().shrink_by(0.0).gap(6.0).items_center();
            if !r.active && r.status == ResourceStatus::Valid {
                actions = actions.child(theme::action_btn(
                    t,
                    &format!("res-act-{}", r.id),
                    "启用",
                    false,
                    false,
                    move |s: &mut AppState, _: &mut rune::Tx| {
                        if let Some(d) = s.dispatcher() {
                            d.set_local_resource_active(id_active.clone());
                        }
                    },
                ));
            }
            if r.status == ResourceStatus::Missing || r.status == ResourceStatus::Invalid {
                actions = actions.child(theme::action_btn(
                    t,
                    &format!("res-reloc-{}", r.id),
                    "重新定位",
                    true,
                    false,
                    move |s: &mut AppState, _: &mut rune::Tx| {
                        s.settings.relocating_resource_id = Some(id_reloc_open.clone());
                        s.settings.relocate_path_input.clear();
                    },
                ));
            }
            actions = actions
                .child(theme::action_btn(
                    t,
                    &format!("res-use-tt-{}", r.id),
                    "填入测试",
                    false,
                    false,
                    move |s: &mut AppState, _: &mut rune::Tx| {
                        apply_resource_to_test_panel(s, kind_copy, &path_fill_model);
                    },
                ))
                .child(theme::danger_btn(
                    t,
                    &format!("res-del-{}", r.id),
                    "解除引用",
                    move |s: &mut AppState, _: &mut rune::Tx| {
                        if let Some(d) = s.dispatcher() {
                            d.remove_local_resource(id_remove.clone());
                        }
                    },
                ));

            let mut card = theme::card(t)
                .key(format!("res-row-{}", r.id))
                .w_full()
                .border(t.hair, if r.active { t.accent.alpha(0.55) } else { t.border })
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .child(brand_icons::engine_badge(t, kind_engine_icon_key(r.kind), 32.0, 18.0))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(badges)
                                .child(
                                    text(format!(
                                        "{}  ·  {}  ·  体积 {}  ·  硬件：{}",
                                        r.kind.label_zh(),
                                        r.path,
                                        fmt_size(r.size_bytes),
                                        if r.hardware_support.is_empty() {
                                            "未知"
                                        } else {
                                            &r.hardware_support
                                        }
                                    ))
                                    .font(t.caption())
                                    .color(t.text_muted)
                                    .wrap(),
                                ),
                        )
                        .child(actions),
                );
            if is_relocating {
                card = card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(styled_input(
                            t,
                            &s.settings.relocate_path_input,
                            "输入新文件路径或目录…",
                            |s| &mut s.settings.relocate_path_input,
                        ))
                        .child(theme::action_btn(
                            t,
                            "res-reloc-save",
                            "修复引用",
                            true,
                            false,
                            move |s: &mut AppState, _: &mut rune::Tx| {
                                let np = s.settings.relocate_path_input.text.trim().to_string();
                                if let Some(d) = s.dispatcher() {
                                    d.relocate_local_resource(id_reloc_save.clone(), np);
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "res-reloc-cancel",
                            "取消",
                            false,
                            false,
                            |s: &mut AppState, _: &mut rune::Tx| {
                                s.settings.relocating_resource_id = None;
                            },
                        )),
                );
            }
            list_col = list_col.child(card);
        }
    }

    // Scoped discovery candidates section
    let mut scan_section = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text("安全范围检测（PATH / Hugging Face / Whisper 缓存 / 指定目录）")
                        .font(t.section_title())
                        .color(t.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(theme::pill(t, "不执行未知程序 · 不扫全盘", t.ok, t.ok_soft)),
        )
        .child(styled_input(
            t,
            &s.settings.resource_scan_dir_input,
            "可选：附加指定本地模型目录路径（例如 D:\\AI\\models）",
            |s| &mut s.settings.resource_scan_dir_input,
        ));

    if !s.settings.scanned_candidates.is_empty() {
        let mut cands_col = col().w_full().gap(6.0);
        for (idx, c) in s.settings.scanned_candidates.iter().enumerate() {
            let name_c = c.name.clone();
            let kind_c = c.kind;
            let origin_c = c.origin;
            let path_c = c.path.clone();
            cands_col = cands_col.child(
                row()
                    .key(format!("res-cand-{idx}"))
                    .w_full()
                    .padding(8.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .border(t.hair, t.border_subtle)
                    .items_center()
                    .gap(8.0)
                    .child(brand_icons::engine_badge(t, kind_engine_icon_key(c.kind), 26.0, 15.0))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .items_center()
                                    .flex_wrap()
                                    .child(text(&c.name).font(t.label()).color(t.text))
                                    .child(theme::pill(t, &c.source_label, t.accent, t.accent_soft))
                                    .child(theme::pill(t, c.format.label_zh(), t.text_muted, t.bg_card))
                                    .child(text(fmt_size(c.size_bytes)).font(t.caption()).color(t.text_muted)),
                            )
                            .child(
                                text(format!("{}  ·  {}", c.path, c.compatibility_note))
                                    .font(t.caption())
                                    .color(t.text_muted)
                                    .wrap(),
                            ),
                    )
                    .child(theme::action_btn(
                        t,
                        &format!("res-cand-add-{idx}"),
                        "引用",
                        false,
                        false,
                        move |s: &mut AppState, _: &mut rune::Tx| {
                            if let Some(d) = s.dispatcher() {
                                d.add_local_resource(
                                    Some(name_c.clone()),
                                    kind_c,
                                    origin_c,
                                    path_c.clone(),
                                    None,
                                    false,
                                );
                            }
                        },
                    )),
            );
        }
        scan_section = scan_section.child(cands_col);
    }

    // Manual add section
    let selected_kind = MANUAL_KINDS
        .get(s.settings.resource_manual_kind_idx)
        .copied()
        .unwrap_or(ResourceKind::WhisperCppModel);
    let mut kind_pills = row().w_full().flex_wrap().gap(5.0);
    for (i, k) in MANUAL_KINDS.iter().enumerate() {
        let active = i == s.settings.resource_manual_kind_idx;
        kind_pills = kind_pills.child(chip(
            t,
            format!("res-mkind-{i}"),
            k.label_zh(),
            active,
            move |s: &mut AppState, _: &mut rune::Tx| {
                s.settings.resource_manual_kind_idx = i;
            },
        ));
    }

    let add_section = theme::card(t)
        .w_full()
        .child(text("手动添加外部资源引用").font(t.section_title()).color(t.text))
        .child(kind_pills)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(styled_input(
                    t,
                    &s.settings.resource_manual_path,
                    match selected_kind {
                        ResourceKind::LocalHttpService => "输入本地推理服务地址（如 http://127.0.0.1:8080/v1）",
                        ResourceKind::FasterWhisperModel => "输入 CTranslate2 模型目录路径（含 model.bin 与 config.json）",
                        _ => "输入或拖放本地文件 / 可执行程序路径…",
                    },
                    |s| &mut s.settings.resource_manual_path,
                ))
                .child(theme::action_btn(
                    t,
                    "res-manual-add-btn",
                    "添加引用",
                    true,
                    false,
                    move |s: &mut AppState, _: &mut rune::Tx| {
                        let raw = s.settings.resource_manual_path.text.trim().to_string();
                        let origin = match selected_kind {
                            ResourceKind::LocalHttpService => ResourceOrigin::ExternalHttp,
                            ResourceKind::WhisperCppCli
                            | ResourceKind::OpenAiWhisperPython
                            | ResourceKind::FasterWhisperPython
                            | ResourceKind::SenseVoiceRuntime
                            | ResourceKind::Ffmpeg
                            | ResourceKind::YtDlp
                            | ResourceKind::CudaRuntime => ResourceOrigin::ExternalEngine,
                            _ => ResourceOrigin::ExternalFile,
                        };
                        if let Some(d) = s.dispatcher() {
                            d.add_local_resource(None, selected_kind, origin, raw, None, false);
                            s.settings.resource_manual_path.clear();
                        }
                    },
                )),
        );

    // Decoupled Transcription Engine & Real "测试转写" workbench
    let tt_engines: &[TranscriptionEngineKind] = &[
        TranscriptionEngineKind::SenseVoice,
        TranscriptionEngineKind::WhisperCpp,
        TranscriptionEngineKind::FasterWhisper,
        TranscriptionEngineKind::OpenAiWhisper,
        TranscriptionEngineKind::LocalHttp,
    ];
    let cur_engine = tt_engines
        .get(s.settings.tt_engine_idx)
        .copied()
        .unwrap_or(TranscriptionEngineKind::WhisperCpp);
    let supported_devs = cur_engine.supported_devices();
    let eff_device = if supported_devs.contains(&s.settings.tt_device) {
        s.settings.tt_device
    } else {
        supported_devs[0]
    };

    let mut eng_row = row().w_full().flex_wrap().gap(6.0);
    for (i, eng) in tt_engines.iter().enumerate() {
        let active = i == s.settings.tt_engine_idx;
        let hm = theme::hover_anim(false);
        let eng_copy = *eng;
        eng_row = eng_row.child(
            row()
                .key(format!("tt-eng-{i}"))
                .role("button")
                .px(10.0)
                .h(28.0)
                .radius(t.r_sm())
                .items_center()
                .gap(6.0)
                .fill(if active { t.accent_soft } else { t.bg_elevated })
                .border(t.hair, if active { t.accent } else { t.border_subtle })
                .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                .hover_motion(hm, hm)
                .on_press(move |s: &mut AppState| {
                    s.settings.tt_engine_idx = i;
                    let devs = eng_copy.supported_devices();
                    if !devs.contains(&s.settings.tt_device) {
                        s.settings.tt_device = devs[0];
                    }
                })
                .child(brand_icons::render_spec(
                    brand_icons::engine_icon_spec(engine_icon_key(eng_copy)),
                    14.0,
                    if active { t.accent } else { t.text },
                ))
                .child(
                    text(eng_copy.label_zh())
                        .font(t.label())
                        .color(if active { t.accent } else { t.text_secondary }),
                ),
        );
    }

    let mut dev_row = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(text("计算设备：").font(t.caption()).color(t.text_secondary));
    for dev in supported_devs {
        let active = eff_device == *dev;
        let dv = *dev;
        dev_row = dev_row.child(chip(
            t,
            format!("tt-dev-{dev:?}"),
            dev.label_zh(),
            active,
            move |s: &mut AppState, _: &mut rune::Tx| {
                s.settings.tt_device = dv;
            },
        ));
    }

    let mut tt_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text("引擎 × 设备解耦与「测试转写」")
                        .font(t.section_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(theme::pill(
                    t,
                    &format!("要求格式：{}", cur_engine.required_model_format().label_zh()),
                    t.text_secondary,
                    t.bg_elevated,
                )),
        )
        .child(eng_row)
        .child(dev_row)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(styled_input(
                    t,
                    &s.settings.tt_runtime_path,
                    match cur_engine {
                        TranscriptionEngineKind::WhisperCpp => "可选：whisper-cli 路径（留空用内置/引用）",
                        TranscriptionEngineKind::SenseVoice => "必填：sherpa-onnx-offline 路径",
                        TranscriptionEngineKind::OpenAiWhisper
                        | TranscriptionEngineKind::FasterWhisper => "可选：Python 路径（留空用 python3）",
                        _ => "HTTP 服务无需本地运行时",
                    },
                    |s| &mut s.settings.tt_runtime_path,
                ))
                .child(styled_input(
                    t,
                    &s.settings.tt_model_path,
                    match cur_engine {
                        TranscriptionEngineKind::LocalHttp => "必填：http://127.0.0.1:8080/v1",
                        _ => "必填：模型文件或目录路径",
                    },
                    |s| &mut s.settings.tt_model_path,
                )),
        );

    if cur_engine == TranscriptionEngineKind::SenseVoice {
        tt_card = tt_card.child(
            row().w_full().child(styled_input(
                t,
                &s.settings.tt_tokens_path,
                "必填：SenseVoice tokens.txt 路径",
                |s| &mut s.settings.tt_tokens_path,
            )),
        );
    }

    tt_card = tt_card.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(styled_input(
                t,
                &s.settings.tt_audio_path,
                "可选：自定义短测试音频路径（留空自动生成 1 秒 16kHz 测试 WAV）",
                |s| &mut s.settings.tt_audio_path,
            ))
            .child(theme::action_btn(
                t,
                "tt-run-btn",
                if s.settings.tt_running {
                    "执行转写中…"
                } else {
                    "测试转写"
                },
                true,
                s.settings.tt_running,
                move |s: &mut AppState, _: &mut rune::Tx| {
                    let req = TestTranscribeRequest {
                        engine: cur_engine,
                        device: eff_device,
                        runtime_path: Some(s.settings.tt_runtime_path.text.trim().to_string())
                            .filter(|v| !v.is_empty()),
                        model_path: s.settings.tt_model_path.text.trim().to_string(),
                        tokens_path: Some(s.settings.tt_tokens_path.text.trim().to_string())
                            .filter(|v| !v.is_empty()),
                        audio_path: Some(s.settings.tt_audio_path.text.trim().to_string())
                            .filter(|v| !v.is_empty()),
                        timeout_secs: 30,
                    };
                    s.settings.tt_running = true;
                    s.settings.tt_result = None;
                    if let Some(d) = s.dispatcher() {
                        d.run_test_transcribe(req);
                    } else {
                        s.settings.tt_running = false;
                    }
                },
            )),
    );

    if let Some(res) = &s.settings.tt_result {
        let (fg, bg) = if res.ok { (t.ok, t.ok_soft) } else { (t.err, t.err_soft) };
        let body = if res.ok {
            format!(
                "通过 · {} · {} · {} ms\n输出预览：{}",
                res.engine.label_zh(),
                res.device.label_zh(),
                res.elapsed_ms,
                res.output_preview
            )
        } else {
            format!(
                "失败 · {} · {} · {} ms\n原因：{}",
                res.engine.label_zh(),
                res.device.label_zh(),
                res.elapsed_ms,
                res.error.as_deref().unwrap_or("未知错误")
            )
        };
        tt_card = tt_card.child(
            el().w_full()
                .padding(10.0)
                .radius(t.r_sm())
                .fill(bg)
                .border(t.hair, fg.alpha(0.4))
                .child(text(body).font(t.caption()).color(fg).wrap()),
        );
    }

    col()
        .key("settings-resources-page")
        .w_full()
        .gap(t.s4())
        .child(top_actions)
        .child(filter_bar)
        .child(list_col)
        .child(scan_section)
        .child(add_section)
        .child(tt_card)
}

fn apply_resource_to_test_panel(s: &mut AppState, kind: ResourceKind, path: &str) {
    match kind {
        ResourceKind::WhisperCppCli => {
            s.settings.tt_engine_idx = 1;
            s.settings.tt_runtime_path.replace_text(path);
        }
        ResourceKind::WhisperCppModel => {
            s.settings.tt_engine_idx = 1;
            s.settings.tt_model_path.replace_text(path);
        }
        ResourceKind::FasterWhisperPython => {
            s.settings.tt_engine_idx = 2;
            s.settings.tt_runtime_path.replace_text(path);
        }
        ResourceKind::FasterWhisperModel => {
            s.settings.tt_engine_idx = 2;
            s.settings.tt_model_path.replace_text(path);
        }
        ResourceKind::OpenAiWhisperPython => {
            s.settings.tt_engine_idx = 3;
            s.settings.tt_runtime_path.replace_text(path);
        }
        ResourceKind::OpenAiWhisperModel => {
            s.settings.tt_engine_idx = 3;
            s.settings.tt_model_path.replace_text(path);
        }
        ResourceKind::SenseVoiceRuntime => {
            s.settings.tt_engine_idx = 0;
            s.settings.tt_device = ComputeDevice::Cpu;
            s.settings.tt_runtime_path.replace_text(path);
        }
        ResourceKind::SenseVoiceModel => {
            s.settings.tt_engine_idx = 0;
            s.settings.tt_device = ComputeDevice::Cpu;
            s.settings.tt_model_path.replace_text(path);
        }
        ResourceKind::SenseVoiceTokens => {
            s.settings.tt_engine_idx = 0;
            s.settings.tt_device = ComputeDevice::Cpu;
            s.settings.tt_tokens_path.replace_text(path);
        }
        ResourceKind::LocalHttpService => {
            s.settings.tt_engine_idx = 4;
            s.settings.tt_model_path.replace_text(path);
        }
        _ => {}
    }
    s.push_toast("已将资源路径填入下方「测试转写」面板", false);
}
