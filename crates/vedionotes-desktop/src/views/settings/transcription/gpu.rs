//! GPU (whisper.cpp + CUDA) transcription settings panel.

use rune::{El, col, row, text};
use vedionotes_core::cuda_runtime::{CudaRuntimeState, LocalComputeMode};
use vedionotes_core::domain::TranscriptionMode;

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let cuda = s.settings.cuda_status.as_ref();
    let gpu_name = cuda
        .and_then(|c| c.gpu_name.as_deref())
        .unwrap_or("未检测到 CUDA 设备");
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
                .child(crate::brand_icons::engine_badge(t, "cuda", 26.0, 15.0))
                .child(text("Whisper 本地转写").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "whisper-enable-mode",
                    if whisper_active { "当前模式" } else { "设为当前模式" },
                    !whisper_active,
                    whisper_active,
                    |s: &mut AppState, _| {
                        let langs = s.current_sensevoice_languages();
                        if let Some(d) = s.dispatcher() {
                            d.set_transcription_preferences(TranscriptionMode::WhisperLocal, langs);
                        } else {
                            s.push_toast("演示模式：已切换为 Whisper 本地模式", false);
                        }
                    },
                )),
        )
        .child(text("CUDA 运行时").font(t.body_medium()).color(t.text))
        .child(theme::kv_row(t, "运行时状态", if cuda_ready { "已就绪" } else { "未就绪" }, false))
        .child(theme::kv_row(t, "检测到的 GPU", gpu_name, false))
        .child(theme::divider(t))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("计算策略").font(t.label()).color(t.text_secondary).w(116.0))
                .child(compute_picker),
        )
        .child(text(match compute_mode {
            LocalComputeMode::Cpu => "已选择仅 CPU，安装 CUDA 不会改变计算策略。",
            LocalComputeMode::Auto => "自动模式优先使用 CUDA，不可用时回退到 CPU。",
        }).font(t.caption()).color(t.text_secondary).wrap())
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
                    s.request_confirm(ConfirmAction::DeleteCuda);
                })),
        );

    if let Some((dl, total)) = s.settings.cuda_progress {
        let pct = if total > 0 {
            Some((dl as f32 / total as f32).clamp(0.0, 1.0))
        } else {
            None
        };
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
                    .flex_wrap()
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
            let ready = model.state == vedionotes_core::local_models::LocalModelState::Ready;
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
            let state_label = pct_str
                .unwrap_or_else(|| theme::local_model_state_label(model.state).to_string());
            models_card = models_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .flex_wrap()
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
                        theme::danger_btn(
                            t,
                            &format!("whisper-del-{}", model.id),
                            "删除",
                            move |s: &mut AppState, _| {
                                s.request_confirm(ConfirmAction::DeleteLocalModel {
                                    model_id: mid_del.clone(),
                                });
                            },
                        )
                    } else {
                        theme::action_btn(
                            t,
                            &format!("whisper-dl-{}", model.id),
                            "下载",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.download_local_model(mid.clone());
                                }
                            },
                        )
                    }),
            );
        }
    }

    const GPU_KINDS: &[vedionotes_core::local_resources::ResourceKind] = &[
        vedionotes_core::local_resources::ResourceKind::WhisperCppCli,
        vedionotes_core::local_resources::ResourceKind::CudaRuntime,
        vedionotes_core::local_resources::ResourceKind::WhisperCppModel,
    ];
    let gpu_resources = super::super::resource_widgets::scoped_resource_section(
        s,
        t,
        "gpu-resources",
        "引用本地 whisper.cpp / CUDA 资源（只读引用）",
        "复用已有 whisper-cli、CUDA 运行库目录及 GGML (.bin / .gguf) 模型，绝不复制、移动或删除原文件。",
        GPU_KINDS,
        s.settings.gpu_manual_kind,
        &s.settings.gpu_manual_path_input,
        |st, k| st.settings.gpu_manual_kind = k,
        |st| &mut st.settings.gpu_manual_path_input,
    );

    let mut root = col()
        .w_full()
        .gap(t.s4())
        .child(cuda_card)
        .child(models_card)
        .child(gpu_resources);
    if let Some(banner) = super::super::resource_widgets::inline_test_transcribe_banner(
        s,
        t,
        &[vedionotes_core::local_resources::TranscriptionEngineKind::WhisperCpp],
    ) {
        root = root.child(banner);
    }
    root
}
