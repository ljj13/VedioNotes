//! Home overview dashboard — KPI cards, active pipeline, recent notes, recent tasks.

use rune::{El, ScrollSpec, col, row, text};
use vedionotes_core::domain::TranscriptionMode;
use vedionotes_core::task_store::TaskState as TS;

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
                .filter(|m| format!("{:?}", m.state).contains("Ready"))
                .count() as u64,
        );

    let asr_desc = match s.current_transcription_mode() {
        TranscriptionMode::SensevoiceCpu => {
            format!("SenseVoice CPU · {}", s.current_sensevoice_model().as_str())
        }
        TranscriptionMode::WhisperLocal => "whisper.cpp 本地推理".into(),
        TranscriptionMode::OnlineProfile => s
            .active_transcription_profile()
            .map(|p| format!("{} · {}", p.name, p.model))
            .unwrap_or_else(|| "未配置在线转写档".into()),
    };
    let llm_desc = s
        .active_summary_profile()
        .map(|p| format!("{} · {}", p.name, p.model))
        .unwrap_or_else(|| "未配置总结大模型".into());

    let kpis = row()
        .w_full()
        .gap(t.s3())
        .child(theme::metric_card(
            t,
            "kpi-notes",
            "已整理笔记",
            &note_count.to_string(),
            "支持全文检索与同篇问答",
            t.accent,
        ))
        .child(theme::metric_card(
            t,
            "kpi-tasks",
            "累计提炼任务",
            &task_count.to_string(),
            "可重试与审计回溯",
            t.info,
        ))
        .child(theme::metric_card(
            t,
            "kpi-models",
            "就绪本地模型",
            &model_count.to_string(),
            "Whisper / SenseVoice 离线可用",
            t.ok,
        ));

    let pipeline_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("当前处理管线").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "home-config-pipeline",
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
                .gap(t.s4())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .padding(t.s3())
                        .radius(t.r_md())
                        .fill(t.bg_elevated)
                        .border(t.hair, t.border_subtle)
                        .gap(4.0)
                        .child(text("语音转文字 (ASR)").font(t.caption()).color(t.text_muted))
                        .child(text(&asr_desc).font(t.body_medium()).color(t.text).truncate()),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .padding(t.s3())
                        .radius(t.r_md())
                        .fill(t.bg_elevated)
                        .border(t.hair, t.border_subtle)
                        .gap(4.0)
                        .child(text("核心提炼模型 (LLM)").font(t.caption()).color(t.text_muted))
                        .child(text(&llm_desc).font(t.body_medium()).color(t.text).truncate()),
                ),
        );

    let mut recent_notes = theme::card(t).grow(1.0).min_w(0.0);
    recent_notes = recent_notes.child(
        row()
            .w_full()
            .items_center()
            .child(text("最近笔记").font(t.section_title()).color(t.text).grow(1.0))
            .child(theme::action_btn(
                t,
                "home-open-library",
                "全部笔记",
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
            text("暂无笔记。拖入本地视频/音频或粘贴视频链接即可开始提炼。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        );
    } else {
        for entry in s.library.entries.iter().take(5) {
            let id = entry.id;
            recent_notes = recent_notes.child(
                row()
                    .key(format!("home-note-{id}"))
                    .role("button")
                    .label(&entry.title)
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .items_center()
                    .gap(8.0)
                    .fill(t.bg_elevated.alpha(0.55))
                    .hover_fill(t.bg_hover)
                    .focusable(true)
                    .on_press(move |s: &mut AppState| {
                        s.library.selected_id = Some(id);
                        s.nav.route = Route::Library;
                        if let Some(d) = s.dispatcher() {
                            s.library.selected_loading = true;
                            d.load_history_markdown(id);
                            d.load_history_conversation(id);
                        }
                    })
                    .child(theme::status_dot(if entry.favorite { t.warn } else { t.accent }, 6.0))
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
                        entry.note_style.as_str(),
                        t.text_secondary,
                        t.bg_active,
                    )),
            );
        }
    }

    let mut recent_tasks = theme::card(t).grow(1.0).min_w(0.0);
    recent_tasks = recent_tasks.child(
        row()
            .w_full()
            .items_center()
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
                .color(t.text_muted),
        );
    } else {
        for rec in s.tasks.iter().take(5) {
            let (st_label, st_color) = match rec.state {
                TS::Succeeded => ("成功", t.ok),
                TS::Running => ("运行中", t.accent),
                TS::Queued => ("排队", t.info),
                TS::Failed => ("失败", t.err),
                TS::Cancelled => ("已取消", t.warn),
            };
            recent_tasks = recent_tasks.child(
                row()
                    .key(format!("home-task-{}", rec.id))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.r_sm())
                    .items_center()
                    .gap(8.0)
                    .fill(t.bg_elevated.alpha(0.55))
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

    col()
        .key("view-home")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s6())
        .gap(t.s4())
        .child(theme::page_header(
            t,
            "概览",
            "本地视频/音频与在线链接提炼工作台 · 原生 GPU / CPU 渲染",
            Some(theme::action_btn(
                t,
                "home-new-task",
                "+ 新建提炼",
                true,
                false,
                |s: &mut AppState, _| s.nav.route = Route::Create,
            )),
        ))
        .child(kpis)
        .child(pipeline_card)
        .child(row().w_full().gap(t.s4()).child(recent_notes).child(recent_tasks))
}
