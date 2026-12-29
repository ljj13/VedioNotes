//! Home overview dashboard — clean Linear-inspired flat hierarchy with zero nested card noise.

use rune::{El, ScrollSpec, col, row, text};
use vedionotes_core::domain::TranscriptionMode;

use crate::icons;
use crate::state::{AppState, Route, SettingsTab};
use crate::theme::{self, ControlFeedback, Tokens};

pub fn view(s: &AppState, t: Tokens, workspace: f32) -> El {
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
            format!("SenseVoice {}{}", s.current_sensevoice_model().as_str(), if s.sensevoice_ready() { "" } else { " · 未就绪" })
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

    let welcome = s.home.as_ref().is_some_and(|h| h.note_count == 0 && h.task_count == 0);
    let summary = if welcome {
        "拖入音视频，或新建提炼后粘贴链接".to_string()
    } else if s.home.is_none() && note_count == 0 && task_count == 0 {
        "正在读取本地记录…".to_string()
    } else {
        format!("笔记 {note_count}   ·   任务 {task_count}   ·   本地模型 {model_count}")
    };
    let header = theme::page_header(t, "概览", &summary, Some(theme::icon_label_btn(
        t, "home-new-task", &icons::PLUS, "新建提炼", true, false,
        |s: &mut AppState, _| s.nav.route = Route::Create,
    )));
    let service = |label: &str, value: &str| {
        text(format!("{label} · {value}")).font(t.label()).color(t.text_secondary)
            .help(value).grow(1.0).min_w(0.0).truncate()
    };
    let pipeline = row().w_full().gap(t.s3()).items_center()
        .child(service("转写", &asr_desc))
        .child(service("总结", &llm_desc))
        .child(theme::icon_label_btn(t, "home-config-pipeline", &icons::SETTINGS, "配置服务", false, false,
            |s: &mut AppState, _| super::open_settings(s, SettingsTab::Transcription)));
    let mut content = col().w_full().max_w(1040.0).gap(t.s4()).child(header).child(pipeline);
    let notes = s.home.as_ref().map(|h| &h.recent_notes).unwrap_or(&s.library.entries);
    let tasks = s.home.as_ref().map(|h| &h.recent_tasks).unwrap_or(&s.tasks);
    let section = |title: &str, key: &str, label: &str, route| {
        col().min_w(0.0).gap(t.s1()).child(row().w_full().items_center()
            .child(text(title).font(t.section_title()).color(t.text).grow(1.0))
            .child(theme::action_btn(t, key, label, false, false, move |s: &mut AppState, _| {
                s.nav.route = route;
                if route == Route::Library {
                    super::library::clear_filters(s);
                    if let Some(id) = s.library.selected_id {
                        if s.library.selected_markdown.is_none() {
                            super::library::select_library_note(s, id);
                        }
                    }
                }
            })))
    };
    let mut recent_notes = section("最近笔记", "home-open-library", "查看全部", Route::Library);
    for entry in notes.iter().take(6) {
        let id = entry.id;
        let source = entry.source.split_once("://")
            .and_then(|(_, rest)| rest.split('/').next())
            .unwrap_or_else(|| entry.source.rsplit(['/', '\\']).next().unwrap_or(&entry.source));
        let mut title = row().w_full().items_center().gap(6.0);
        if entry.favorite {
            title = title.child(icons::ic(&icons::STAR_FILLED, 14.0, t.warn));
        }
        recent_notes = recent_notes.child(col().key(format!("home-note-{id}"))
            .role("button").label(&entry.title).help(&entry.source)
            .w_full().padding(t.s2()).gap(3.0).radius(t.r_sm())
            .hover_fill(t.bg_hover)
            .control_feedback(t)
            .focusable(true)
            .on_press(move |s: &mut AppState| {
                super::library::select_library_note(s, id);
                s.nav.route = Route::Library;
            })
            .child(title.child(text(&entry.title).font(t.body_medium()).color(t.text)
                .grow(1.0).min_w(0.0).truncate()))
            .child(row().w_full().items_center().gap(t.s2())
                .child(text(source).font(t.caption()).color(t.text_muted).grow(1.0).min_w(0.0).truncate())
                .child(text(&entry.created_at).font(t.caption()).color(t.text_muted))));
    }
    if notes.is_empty() {
        recent_notes = recent_notes.child(text("暂无笔记，提炼完成后可在这里继续阅读。")
            .font(t.caption()).color(t.text_secondary).wrap());
    }
    let mut recent_tasks = section("近期任务", "home-open-tasks", "任务记录", Route::Tasks);
    for rec in tasks.iter().take(6) {
        let (label, color, _) = theme::task_status(t, rec.state);
        recent_tasks = recent_tasks.child(row().key(format!("home-task-{}", rec.id))
            .w_full().py(t.s2()).gap(t.s2()).items_center()
            .child(text(&rec.title).font(t.body_medium()).color(t.text).grow(1.0).min_w(0.0).truncate())
            .child(text(label).font(t.label()).color(color)));
    }
    if tasks.is_empty() {
        recent_tasks = recent_tasks.child(text("暂无任务记录").font(t.caption()).color(t.text_muted));
    }
    if !welcome && (s.home.is_some() || !notes.is_empty() || !tasks.is_empty()) {
        let lists = if workspace >= 840.0 {
            row().w_full().gap(t.s6())
                .child(recent_notes.w(0.0).grow(3.0))
                .child(recent_tasks.w(0.0).grow(2.0))
        } else {
            col().w_full().gap(t.s4()).child(recent_notes.w_full()).child(recent_tasks.w_full())
        };
        content = content.child(lists);
    }
    col().key("view-home").w_full().h_full().min_h(0.0)
        .scroll(ScrollSpec::default()).padding(if workspace < 760.0 { t.s4() } else { t.s6() })
        .items_center().child(content)
}
