//! Create distillation view — URL input, OS file dropzone, native file picker,
//! note style picker, screenshot toggle, and active processing plan sidebar.

use rune::{El, FileDialogOptions, ScrollSpec, col, row, text};
use vedionotes_core::domain::{TaskProgress, TaskStage, TranscriptionMode};

use crate::state::{input_source_label, AppState, Route, SetupTarget};
use crate::theme::{self, Tokens};

pub(super) fn trigger_start(s: &mut AppState) {
    if let Some(reason) = s.start_blocker() {
        s.push_toast(reason, true);
        return;
    }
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
    s.task.active_style_id = s.task.selected_style_id.clone();
    if let Some(d) = s.dispatcher() {
        d.start_distillation(id, source, asr_id, llm_id, opts);
    }
}

pub fn view(s: &AppState, t: Tokens, workspace: f32) -> El {
    let narrow = workspace < 780.0;
    let url_input = t.field(rune_kit::TextInput::new(&s.task.url_input)
        .width(None)
        .placeholder("粘贴抖音、Bilibili 或 YouTube 视频链接…")
        .on_edit(|s: &mut AppState| &mut s.task.url_input)
        .on_submit(|s: &mut AppState, _| trigger_start(s)));

    let path = s.task.local_file.as_ref();
    let file_label = path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "拖入音视频文件，或从本地选择".into());
    let hint = if path.is_some() {
        "将处理本地文件，清除文件后可使用链接"
    } else {
        "支持 MP4、MOV、MP3、WAV 等格式"
    };
    let dropzone_border = if s.task.drop_hover {
        t.accent
    } else if s.task.local_file.is_some() {
        t.ok
    } else {
        t.border_focus.alpha(0.2)
    };
    let dropzone_fill = if t.glass == crate::glass::Mode::Opaque {
        t.bg_card
    } else if s.task.drop_hover {
        t.accent.alpha(0.17)
    } else if !t.dark && matches!(t.glass, crate::glass::Mode::High | crate::glass::Mode::Balanced) {
        rune::Color::TRANSPARENT
    } else {
        t.info.alpha(0.035)
    };

    let dropzone = crate::glass::panel(col(), t)
        .key("create-dropzone")
        .w_full()
        .padding(if narrow { t.s3() } else { t.s5() })
        .radius(t.r_lg())
        .border(if s.task.drop_hover { 1.5 } else { t.hair }, dropzone_border)
        .fill(dropzone_fill)
        .items_center()
        .gap(6.0)
        .child(crate::icons::ic(if path.is_some() { &crate::icons::FILE_TEXT } else { &crate::icons::UPLOAD },
            if narrow { 21.0 } else { 29.0 }, if path.is_some() { t.ok } else { t.border_focus }))
        .child(text(&file_label).font(t.body_medium()).color(t.text)
            .max_w((workspace - if narrow { 120.0 } else { 490.0 }).max(160.0))
            .truncate().help(path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()))
        .child(text(hint).font(t.caption()).color(if path.is_some() { t.accent_text } else { t.text_muted }).wrap())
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
    for chunk in styles.chunks(if narrow { 2 } else { 3 }) {
        let mut r = row().w_full().gap(8.0);
        for (id, name, desc) in chunk {
            let active = s.task.style_matches(id);
            let id_clone = id.clone();
            r = r.child(theme::choice(t, &format!("style-chip-{id}"), name, active,
                move |s: &mut AppState, _| s.choose_style(&id_clone)).w(0.0).grow(1.0).min_w(0.0).help(desc));
        }
        style_grid = style_grid.child(r);
    }
    let description = styles.iter().find(|(id, _, _)| s.task.style_matches(id))
        .map(|(_, _, desc)| desc.as_str()).unwrap_or_default();
    let style_panel = theme::card(t).w_full().gap(t.s2())
        .child(text("笔记风格").font(t.section_title()).color(t.text))
        .child(style_grid)
        .child(text(description).font(t.caption()).color(t.text_secondary).wrap())
        .child(theme::divider(t))
        .child(theme::toggle_row(t, "create-screenshots-toggle", "截取关键依据画面",
            "用本地 FFmpeg 截取时间戳对应的画面，无媒体时跳过。", s.task.enable_screenshots,
            |s: &mut AppState, _| s.task.enable_screenshots = !s.task.enable_screenshots));
    let source = col().w_full().gap(t.s3())
        .child(text("在线视频链接").font(t.section_title()).color(t.text))
        .child(url_input.key("create-url")).child(dropzone);

    let blocker = s.start_blocker();

    let mut plan = theme::card(t).w_full().gap(t.s3())
        .child(row().w_full().items_center().gap(6.0)
            .child(text("处理方案").font(t.section_title()).color(t.text).grow(1.0))
            .child(theme::action_btn(t, "create-start-btn", "开始提炼", true, blocker.is_some(),
                |s: &mut AppState, _| trigger_start(s))));
    let checks = [s.transcription_setup_check(), s.summary_setup_check(), s.style_setup_check()];
    if let Some(reason) = blocker {
        plan = plan.child(text(reason).font(t.caption()).color(t.warn).wrap());
    }
    for (idx, check) in checks.into_iter().enumerate() {
        let target = check.target;
        let key = format!("create-check-{}", idx);
        let status = check.status();
        let color = if check.ready { t.ok } else if check.blocking { t.warn } else { t.text_secondary };
        plan = plan.child(
            row().key(key).w_full().items_center().gap(t.s2()).flex_wrap()
                .child(text(check.label).font(t.label()).color(t.text_secondary).w(68.0))
                .child(text(&check.detail).font(t.caption()).color(t.text).grow(1.0).min_w(100.0).wrap().help(&check.detail))
                .child(theme::pill(t, status, color, if check.ready { t.ok_soft } else if check.blocking { t.warn_soft } else { t.bg_active }))
                .child(if check.blocking {
                    theme::action_btn(t, &format!("create-fix-{idx}"), "去修复", false, false,
                        move |s: &mut AppState, _| super::open_setup(s, target))
                } else { rune::el().w(0.0) }),
        );
    }
    plan = plan
        .child(row().w_full().gap(8.0).flex_wrap()
            .child(theme::action_btn(t, "create-cfg-asr", "调整转写", false, false,
                |s: &mut AppState, _| super::open_setup(s, SetupTarget::Transcription)))
            .child(theme::action_btn(t, "create-cfg-ai", "调整模型", false, false,
                |s: &mut AppState, _| super::open_setup(s, SetupTarget::Summary))));
    let layout = if narrow {
        col().w_full().gap(t.s3()).child(source).child(plan).child(style_panel)
    } else {
        row().w_full().gap(t.s4())
            .child(col().grow(1.0).min_w(0.0).gap(t.s4()).child(source).child(style_panel))
            .child(col().w(332.0).shrink_by(0.0).child(plan))
    };

    col()
        .key("view-create")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(if narrow { t.s4() } else { t.s6() })
        .pt(crate::glass::top_inset(t) + if narrow { t.s4() } else { t.s6() })
        .gap(t.s3())
        .child(theme::page_header(t, "新建提炼", "优先读取字幕，无字幕时转写音频", None))
        .child(layout)
}
