//! Create distillation view — URL input, OS file dropzone, native file picker,
//! note style picker, screenshot toggle, and active processing plan sidebar.

use rune::{El, FileDialogOptions, ScrollSpec, col, row, text};
use vedionotes_core::domain::{TaskProgress, TaskStage, TranscriptionMode};

use crate::state::{input_source_label, AppState, Route, SettingsTab};
use crate::theme::{self, Tokens};

fn trigger_start(s: &mut AppState) {
    let source = match s.resolve_input_source() {
        Ok(Some(src)) => src,
        Ok(None) => {
            s.push_toast("请先输入视频链接或选择本地文件", true);
            return;
        }
        Err(err) => {
            s.push_toast(format!("{} {}", err.message, err.recovery), true);
            return;
        }
    };

    let opts = s.current_task_options();
    let mode = s.current_transcription_mode();
    let asr_id = s
        .active_transcription_profile()
        .map(|p| p.id.clone())
        .unwrap_or_default();
    let llm_id = s
        .active_summary_profile()
        .map(|p| p.id.clone())
        .unwrap_or_default();

    if let Some(d) = s.dispatcher() {
        if mode == TranscriptionMode::OnlineProfile && asr_id.is_empty() {
            s.push_toast("请先在「设置 → 语音转文字」配置或启用转写服务，或切换本地模式", true);
            return;
        }
        if llm_id.is_empty() {
            s.push_toast("请先在「设置 → AI 接入」配置并启用总结大模型", true);
            return;
        }
        let id = uuid::Uuid::new_v4().to_string();
        s.task.active_task_id = Some(id.clone());
        s.task.active_source_label = input_source_label(&source);
        s.task.active_transcription_label = match mode {
            TranscriptionMode::SensevoiceCpu => {
                format!("SenseVoice CPU · {}", s.current_sensevoice_model().as_str())
            }
            TranscriptionMode::WhisperLocal => "whisper.cpp 本地 (GPU/CPU)".into(),
            TranscriptionMode::OnlineProfile => s
                .active_transcription_profile()
                .map(|p| format!("{} · {}", p.name, p.model))
                .unwrap_or_default(),
        };
        s.task.active_summary_label = s
            .active_summary_profile()
            .map(|p| format!("{} · {}", p.name, p.model))
            .unwrap_or_default();
        s.task.fallback_notice = None;
        s.task.last_error = None;
        s.task.running = true;
        s.task.started_at = Some(std::time::Instant::now());
        s.task.elapsed_secs = 0.0;
        s.task.progress = Some(TaskProgress {
            stage: TaskStage::Downloading,
            message: "正在准备任务与检查字幕…".into(),
            percent: 5,
            download: None,
        });
        s.nav.route = Route::Progress;
        d.start_distillation(id, source, asr_id, llm_id, opts);
    } else {
        // Pure headless demo scene without attached runtime.
        let id = uuid::Uuid::new_v4().to_string();
        s.task.active_task_id = Some(id);
        s.task.active_source_label = input_source_label(&source);
        s.task.running = true;
        s.task.started_at = Some(std::time::Instant::now());
        s.task.elapsed_secs = 0.0;
        s.task.progress = Some(TaskProgress {
            stage: TaskStage::Downloading,
            message: "正在准备任务与检查字幕…".into(),
            percent: 5,
            download: None,
        });
        s.nav.route = Route::Progress;
    }
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let url_input = rune_kit::TextInput::new(&s.task.url_input)
        .width(None)
        .placeholder("粘贴抖音、Bilibili 或 YouTube 视频链接…")
        .on_edit(|s: &mut AppState| &mut s.task.url_input)
        .on_submit(|s: &mut AppState, _| trigger_start(s))
        .build(t.kit);

    let file_label = s
        .task
        .local_file
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "拖放本地视频/音频到此窗口，或点击下方按钮选择文件".into());

    let dropzone_border = if s.task.drop_hover {
        t.accent
    } else if s.task.local_file.is_some() {
        t.ok
    } else {
        t.border
    };
    let dropzone_fill = if s.task.drop_hover {
        t.accent_soft
    } else {
        t.bg_elevated.alpha(0.6)
    };

    let dropzone = col()
        .key("create-dropzone")
        .w_full()
        .padding(t.s5())
        .radius(t.r_lg())
        .border(if s.task.drop_hover { 2.0 } else { t.hair }, dropzone_border)
        .fill(dropzone_fill)
        .items_center()
        .gap(8.0)
        .child(crate::icons::ic(
            if s.task.local_file.is_some() {
                &crate::icons::FILE_TEXT
            } else {
                &crate::icons::UPLOAD
            },
            24.0,
            if s.task.drop_hover {
                t.accent
            } else if s.task.local_file.is_some() {
                t.ok
            } else {
                t.text_muted
            },
        ))
        .child(
            text(if s.task.local_file.is_some() {
                "已选择本地媒体文件"
            } else {
                "本地媒体文件"
            })
            .font(t.section_title())
            .color(t.text),
        )
        .child(text(&file_label).font(t.mono()).color(t.text_secondary).wrap())
        .child(
            text("支持 .mp4 / .mov / .mkv / .webm / .mp3 / .m4a / .wav / .aac / .flac / .ogg / .opus")
                .font(t.caption())
                .color(t.text_muted),
        )
        .child(
            row()
                .gap(8.0)
                .child(theme::action_btn(
                    t,
                    "create-pick-file",
                    "选择本地文件",
                    false,
                    false,
                    |_: &mut AppState, tx: &mut rune::Tx| {
                        let opts = FileDialogOptions {
                            title: "选择本地视频或音频文件".into(),
                            ..Default::default()
                        }
                        .filter(
                            "媒体文件",
                            &[
                                "mp4", "mov", "mkv", "webm", "avi", "wmv", "mp3", "m4a", "wav",
                                "aac", "flac", "ogg", "opus",
                            ],
                        );
                        tx.open_file(opts, |s: &mut AppState, res, _| match res {
                            Ok(Some(path)) => {
                                s.task.local_file = Some(path.clone());
                                s.task.url_input.clear();
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| path.to_string_lossy().into_owned());
                                s.push_toast(format!("已选择本地文件：{name}"), false);
                            }
                            Ok(None) => {}
                            Err(e) => s.push_toast(format!("打开文件对话框失败：{e}"), true),
                        });
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "create-clear-file",
                    "清除文件",
                    false,
                    s.task.local_file.is_none(),
                    |s: &mut AppState, _| {
                        s.task.local_file = None;
                    },
                )),
        );

    let styles = s.available_note_styles();
    let mut style_grid = col().w_full().gap(6.0);
    for chunk in styles.chunks(3) {
        let mut r = row().w_full().gap(8.0);
        for (id, name, desc) in chunk {
            let active = &s.task.selected_style_id == id;
            let id_clone = id.clone();
            r = r.child(
                col()
                    .key(format!("style-chip-{id}"))
                    .role("button")
                    .label(name)
                    .grow(1.0)
                    .min_w(0.0)
                    .padding(10.0)
                    .radius(t.r_md())
                    .fill(if active { t.accent_soft } else { t.bg_elevated })
                    .border(t.hair, if active { t.accent } else { t.border_subtle })
                    .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                    .focusable(true)
                    .on_press(move |s: &mut AppState| {
                        s.task.selected_style_id = id_clone.clone();
                        if let (Some(d), Some(ns)) = (s.dispatcher(), &s.settings.note_styles) {
                            d.select_note_style(id_clone.clone(), ns.revision);
                        }
                    })
                    .gap(2.0)
                    .child(
                        text(name)
                            .font(t.body_medium())
                            .color(if active { t.accent } else { t.text }),
                    )
                    .child(text(desc).font(t.caption()).color(t.text_muted).truncate()),
            );
        }
        style_grid = style_grid.child(r);
    }

    let left_col = col()
        .grow(1.8)
        .min_w(0.0)
        .gap(t.s4())
        .child(
            theme::card(t)
                .w_full()
                .child(text("在线视频链接").font(t.section_title()).color(t.text))
                .child(
                    text("Bilibili / YouTube 优先获取带时间字幕；无字幕或抖音链接自动提取音频转写。")
                        .font(t.caption())
                        .color(t.text_muted),
                )
                .child(url_input),
        )
        .child(dropzone)
        .child(
            theme::card(t)
                .w_full()
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("笔记风格").font(t.section_title()).color(t.text).grow(1.0))
                        .child(theme::pill(
                            t,
                            &s.selected_style_name(),
                            t.accent,
                            t.accent_soft,
                        )),
                )
                .child(style_grid)
                .child(theme::divider(t))
                .child(theme::toggle_row(
                    t,
                    "create-screenshots-toggle",
                    "截取关键依据画面",
                    "启用后使用本地 FFmpeg 为带时间戳的依据截取单帧（字幕直出无媒体时跳过）",
                    s.task.enable_screenshots,
                    |s: &mut AppState, _| s.task.enable_screenshots = !s.task.enable_screenshots,
                )),
        );

    let asr_label = match s.current_transcription_mode() {
        TranscriptionMode::SensevoiceCpu => {
            format!("SenseVoice CPU · {}", s.current_sensevoice_model().as_str())
        }
        TranscriptionMode::WhisperLocal => "whisper.cpp 本地 (GPU/CPU)".into(),
        TranscriptionMode::OnlineProfile => s
            .active_transcription_profile()
            .map(|p| format!("{} · {}", p.name, p.model))
            .unwrap_or_else(|| "尚未配置在线转写档".into()),
    };
    let llm_label = s
        .active_summary_profile()
        .map(|p| format!("{} · {}", p.name, p.model))
        .unwrap_or_else(|| "尚未配置总结大模型".into());

    let can_start = s.has_input_source();

    let right_col = col()
        .w(292.0)
        .gap(t.s4())
        .child(
            theme::card(t)
                .w_full()
                .child(text("处理方案").font(t.section_title()).color(t.text))
                .child(theme::kv_row(t, "语音转文字", &asr_label, false))
                .child(theme::kv_row(t, "核心提炼", &llm_label, false))
                .child(theme::kv_row(t, "当前风格", &s.selected_style_name(), false))
                .child(theme::kv_row(
                    t,
                    "关键截图",
                    if s.task.enable_screenshots { "开启" } else { "关闭" },
                    false,
                ))
                .child(theme::divider(t))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(theme::action_btn(
                            t,
                            "create-cfg-asr",
                            "调整转写",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.nav.return_route = Route::Create;
                                s.nav.settings_tab = SettingsTab::Transcription;
                                s.nav.route = Route::Settings;
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "create-cfg-ai",
                            "调整模型",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.nav.return_route = Route::Create;
                                s.nav.settings_tab = SettingsTab::Ai;
                                s.nav.route = Route::Settings;
                            },
                        )),
                ),
        )
        .child(
            theme::card(t)
                .w_full()
                .child(text("四阶段流水线").font(t.section_title()).color(t.text))
                .child(step_hint(t, "01", "链接解析 / 字幕读取 / 媒体下载"))
                .child(step_hint(t, "02", "音频规范化为 16 kHz 单声道"))
                .child(step_hint(t, "03", "本地或云端语音转写（支持回退）"))
                .child(step_hint(t, "04", "AI 核心提炼并保存 Markdown"))
                .child(theme::action_btn(
                    t,
                    "create-start-btn",
                    "开始提炼",
                    true,
                    !can_start,
                    |s: &mut AppState, _| trigger_start(s),
                )),
        );

    col()
        .key("view-create")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s6())
        .gap(t.s4())
        .child(theme::page_header(
            t,
            "新建提炼",
            "粘贴链接或拖入本地视频/音频，生成结构化可检索的 Markdown 笔记",
            None,
        ))
        .child(row().w_full().gap(t.s4()).child(left_col).child(right_col))
}

fn step_hint(t: Tokens, num: &str, desc: &str) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(text(num).font(t.mono()).color(t.accent))
        .child(text(desc).font(t.caption()).color(t.text_secondary).grow(1.0).min_w(0.0))
}
