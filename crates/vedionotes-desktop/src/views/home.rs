//! Home overview dashboard — clean Linear-inspired flat hierarchy with zero nested card noise.

use rune::{El, ScrollSpec, col, el, row, text};
use vedionotes_core::domain::TranscriptionMode;
use vedionotes_core::task_store::TaskState as TS;

use crate::icons;
use crate::state::{AppState, Route, SettingsTab};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let note_count = s
        .home
        .as_ref()
        .map(|h| h.note_count)
        .unwrap_or(s.library.entries.len() as u64);
    let task_count = s
        .home
        .as_ref()
        .map(|h| h.task_count)
        .unwrap_or(s.tasks.len() as u64);
    let model_count = s
        .home
        .as_ref()
        .map(|h| h.ready_local_model_count)
        .unwrap_or(
            s.settings
                .local_models
                .iter()
                .filter(|m| m.state == vedionotes_core::local_models::LocalModelState::Ready)
                .count() as u64,
        );

    let asr_desc = match s.current_transcription_mode() {
        TranscriptionMode::SensevoiceCpu => {
            format!("SenseVoice 本地 · {}", s.current_sensevoice_model().as_str())
        }
        TranscriptionMode::WhisperLocal => "Whisper 本地推理".into(),
        TranscriptionMode::OnlineProfile => s
            .active_transcription_profile()
            .map(|p| format!("{} · {}", p.name, p.model))
            .unwrap_or_else(|| "尚未配置转写服务".into()),
    };
    let llm_desc = s
        .active_summary_profile()
        .map(|p| format!("{} · {}", p.name, p.model))
        .unwrap_or_else(|| "尚未配置总结模型".into());

    let kpi = |key: &str, ic: &'static rune::Icon, label: &str, value: &str, color: rune::Color| {
        col()
            .key(key)
            .grow(1.0)
            .min_w(0.0)
            .fill(t.bg_card)
            .border(t.hair, t.border_subtle)
            .radius(t.r_lg())
            .px(t.s4())
            .py(t.s3())
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(icons::ic(ic, 14.0, color))
                    .child(text(label).font(t.caption()).color(t.text_muted).truncate()),
            )
            .child(text(value).font(t.kpi()).color(t.text))
    };

    let kpis = row()
        .w_full()
        .gap(t.s3())
        .child(kpi("kpi-notes", &icons::LIBRARY, "已整理笔记", &note_count.to_string(), t.accent))
        .child(kpi("kpi-tasks", &icons::HISTORY, "提炼任务", &task_count.to_string(), t.info))
        .child(kpi("kpi-models", &icons::CPU, "就绪本地模型", &model_count.to_string(), t.ok));

    // Two-column pipeline strip separated by a single vertical hairline.
    let pipeline = col()
        .w_full()
        .fill(t.bg_card)
        .border(t.hair, t.border_subtle)
        .radius(t.r_lg())
        .child(
            row()
                .w_full()
                .px(t.s4())
                .py(10.0)
                .items_center()
                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                .child(text("当前处理管线").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::icon_label_btn(
                    t,
                    "home-config-pipeline",
                    &icons::SETTINGS,
                    "配置服务",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        s.nav.return_route = Route::Home;
                        s.nav.settings_tab = SettingsTab::Transcription;
                        s.nav.route = Route::Settings;
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .px(t.s4())
                        .py(t.s3())
                        .gap(4.0)
                        .child(text("语音转文字 (ASR)").font(t.caption()).color(t.text_muted))
                        .child(text(&asr_desc).font(t.body_medium()).color(t.text).truncate()),
                )
                .child(el().w(t.hair).h(52.0).fill(t.border_subtle))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .px(t.s4())
                        .py(t.s3())
                        .gap(4.0)
                        .child(text("核心提炼模型 (LLM)").font(t.caption()).color(t.text_muted))
                        .child(text(&llm_desc).font(t.body_medium()).color(t.text).truncate()),
                ),
        );

    let mut recent_notes = col()
        .grow(1.0)
        .min_w(0.0)
        .fill(t.bg_card)
        .border(t.hair, t.border_subtle)
        .radius(t.r_lg())
        .padding(t.s3())
        .gap(t.s2())
        .child(
            row()
                .w_full()
                .pb(6.0)
                .items_center()
                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                .child(text("最近笔记").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "home-open-library",
                    "查看全部",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        s.nav.route = Route::Library;
                        if let (Some(id), Some(d)) = (s.library.selected_id, s.dispatcher()) {
                            if s.library.selected_markdown.is_none() {
                                s.library.selected_loading = true;
                                d.load_history_markdown(id);
                            }
                        }
                    },
                )),
        );
    if s.library.entries.is_empty() {
        recent_notes = recent_notes.child(
            text("暂无笔记，拖入本地音视频或粘贴链接即可开始。")
                .font(t.caption())
                .color(t.text_muted)
                .py(t.s3())
                .wrap(),
        );
    } else {
        for entry in s.library.entries.iter().take(6) {
            let id = entry.id;
            recent_notes = recent_notes.child(
                row()
                    .key(format!("home-note-{id}"))
                    .role("button")
                    .label(&entry.title)
                    .w_full()
                    .px(8.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .items_center()
                    .gap(8.0)
                    .hover_fill(t.bg_hover)
                    .focusable(true)
                    .on_press(move |s: &mut AppState| {
                        crate::views::library::select_library_note(s, id);
                        s.nav.route = Route::Library;
                    })
                    .child(icons::ic(
                        if entry.favorite { &icons::STAR_FILLED } else { &icons::FILE_TEXT },
                        14.0,
                        if entry.favorite { t.warn } else { t.text_muted },
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(text(&entry.title).font(t.body_medium()).color(t.text).truncate())
                            .child(
                                text(format!("{} · {}", entry.source, entry.created_at))
                                    .font(t.caption())
                                    .color(t.text_muted)
                                    .truncate(),
                            ),
                    )
                    .child(theme::pill(
                        t,
                        theme::note_style_label(entry.note_style.as_str()),
                        t.text_secondary,
                        t.bg_active,
                    )),
            );
        }
    }

    let mut recent_tasks = col()
        .grow(1.0)
        .min_w(0.0)
        .fill(t.bg_card)
        .border(t.hair, t.border_subtle)
        .radius(t.r_lg())
        .padding(t.s3())
        .gap(t.s2())
        .child(
            row()
                .w_full()
                .pb(6.0)
                .items_center()
                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                .child(text("最近任务").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "home-open-tasks",
                    "任务记录",
                    false,
                    false,
                    |s: &mut AppState, _| s.nav.route = Route::Tasks,
                )),
        );
    if s.tasks.is_empty() {
        recent_tasks = recent_tasks.child(
            text("暂无任务记录。")
                .font(t.caption())
                .color(t.text_muted)
                .py(t.s3()),
        );
    } else {
        for rec in s.tasks.iter().take(6) {
            let (st_label, st_color) = match rec.state {
                TS::Succeeded => ("成功", t.ok),
                TS::Running => ("运行中", t.accent),
                TS::Queued => ("排队中", t.info),
                TS::Failed => ("失败", t.err),
                TS::Cancelled => ("已取消", t.warn),
            };
            recent_tasks = recent_tasks.child(
                row()
                    .key(format!("home-task-{}", rec.id))
                    .w_full()
                    .px(8.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .items_center()
                    .gap(8.0)
                    .hover_fill(t.bg_hover.alpha(0.6))
                    .child(theme::status_dot(st_color, 6.0))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(text(&rec.title).font(t.body_medium()).color(t.text).truncate())
                            .child(
                                text(format!("{} · {}", rec.transcription_model, rec.summary_model))
                                    .font(t.caption())
                                    .color(t.text_muted)
                                    .truncate(),
                            ),
                    )
                    .child(theme::pill(t, st_label, st_color, st_color.alpha(0.14))),
            );
        }
    }

    let content = col()
        .w_full()
        .max_w(1040.0)
        .gap(t.s5())
        .child(theme::page_header(
            t,
            "概览",
            "本地音视频与在线链接知识工作台",
            Some(theme::icon_label_btn(
                t,
                "home-new-task",
                &icons::PLUS,
                "新建提炼",
                true,
                false,
                |s: &mut AppState, _| s.nav.route = Route::Create,
            )),
        ))
        .child(kpis)
        .child(pipeline)
        .child(row().w_full().gap(t.s6()).child(recent_notes).child(recent_tasks));

    col()
        .key("view-home")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s6())
        .items_center()
        .child(content)
}
