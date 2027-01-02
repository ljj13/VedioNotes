//! Overview with grouped recent items and a compact first-use setup sheet.

use rune::{Color, El, ScrollSpec, col, row, text};
use crate::icons;
use crate::state::{AppState, Route, SetupTarget};
use crate::theme::{self, ControlFeedback, Tokens};

fn continue_reading(s: &AppState, t: Tokens) -> Option<El> {
    // Startup preselects a note. Only a real open timestamp qualifies it for resume.
    let (opened, entry) = s.home.iter().flat_map(|h| &h.recent_notes)
        .chain(&s.library.entries)
        .filter_map(|entry| {
            // A filtered library may only have the latest timestamp on the open
            // note. Do not resurrect a deleted note from the reader cache alone.
            let entry = s.library.opened_entry.as_ref()
                .filter(|e| e.id == entry.id && e.last_opened_at > entry.last_opened_at)
                .unwrap_or(entry);
            let stamp = entry.last_opened_at.as_deref()?.trim();
            (!stamp.is_empty()).then_some((stamp, entry))
        })
        .max_by_key(|(stamp, _)| *stamp)?;
    let id = entry.id;
    let time = opened.strip_suffix("+00:00").and_then(|stamp| stamp.split_once('T'))
        .and_then(|(date, time)| Some(format!("{date} {} UTC", time.get(..5)?)))
        .unwrap_or_else(|| opened.to_owned());
    let mut meta = format!("上次打开 {time}   ·   {}", theme::note_style_label(entry.note_style.as_str()));
    for tag in entry.tags.iter().take(3) {
        meta.push_str("   #");
        meta.push_str(tag);
    }
    let mut note = theme::card(t).key("home-resume").w_full().gap(t.s2())
        .child(row().w_full().items_center().gap(t.s3())
            .child(icons::ic(&icons::LIBRARY, 20., t.accent_text))
            .child(text("继续阅读").font(t.section_title()).color(t.text).grow(1.))
            .child(theme::action_btn(t, "home-resume-open", "打开笔记", false, false,
                move |s: &mut AppState, _| {
                    super::library::select_library_note(s, id);
                    s.nav.route = Route::Library;
                }).label(format!("继续阅读 {}", entry.title))))
        .child(text(&entry.title).font(t.card_title()).color(t.text).truncate().help(&entry.title));
    if let Some(preview) = super::library::loaded_excerpt(s, id) {
        note = note.child(text(preview).font(t.body()).color(t.text_secondary).max_lines(2));
    }
    Some(note.child(text(&meta).font(t.caption()).color(t.text_muted).truncate().help(meta)))
}

pub fn view(s: &AppState, t: Tokens, workspace: f32, height: f32) -> El {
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

    let asr_check = s.transcription_setup_check();
    let llm_check = s.summary_setup_check();

    let welcome = s.home.as_ref().is_some_and(|h| h.note_count == 0 && h.task_count == 0);
    let summary = if s.home_error.is_some() {
        "本地记录读取失败".to_string()
    } else if welcome {
        "粘贴链接或拖入音视频，完成第一篇笔记".to_string()
    } else if s.home.is_none() && note_count == 0 && task_count == 0 {
        "正在读取本地记录…".to_string()
    } else {
        format!("笔记 {note_count}   ·   任务 {task_count}   ·   本地模型 {model_count}")
    };
    let header = theme::page_header(t, "概览", &summary, Some(theme::icon_label_btn(
        t, "home-new-task", &icons::PLUS, "新建提炼", true, false,
        |s: &mut AppState, _| s.nav.route = Route::Create,
    ).h(38.).px(16.).radius(t.r_md())));
    let service = |label: &str, value: &str, icon: &'static rune::Icon, tint| {
        row().items_center().gap(t.s2()).grow(1.0).min_w(0.0)
            .child(theme::glyph_tile(icon, tint, 30.0))
            .child(col().gap(2.0).grow(1.0).min_w(0.0)
                .child(text(label).font(t.caption()).color(t.text_muted))
                .child(text(value).font(t.body_medium()).color(t.text).help(value).truncate()))
    };
    let checks = [asr_check, llm_check, s.style_setup_check()];
    let target = checks.iter().find(|c| c.blocking).map(|c| c.target);
    let config_label = match target {
        Some(SetupTarget::Transcription) => "配置转写引擎",
        Some(SetupTarget::Summary) => "配置总结模型",
        Some(SetupTarget::Style) => "配置笔记风格",
        None => "配置服务",
    };
    let extra = if !welcome && workspace >= 840. {
        ((height - 720.) / 12.).clamp(0., t.s5())
    } else { 0. };
    let mut content = col().w_full().max_w(if welcome { 700.0 } else { 1080.0 }).gap(t.s6() + extra);
    if welcome {
        let input = t.field(rune_kit::TextInput::new(&s.task.url_input)
            .width(None)
            .placeholder("粘贴视频链接，或拖入音视频文件…")
            .on_edit(|s: &mut AppState| &mut s.task.url_input)
            .on_submit(|s: &mut AppState, _| super::create::trigger_start(s))).key("home-url");
        let mut quick = crate::glass::panel(col().radius(t.r_lg()), t).key("home-first-use-card").w_full().gap(t.s3())
            .padding(t.s6())
            .child(row().items_center().gap(t.s3())
                .child(icons::app_logo(48.0))
                .child(col().gap(3.0)
                    .child(text("完成第一篇笔记").font(t.page_title()).color(t.text))
                    .child(text("从视频链接或本地音视频开始").font(t.body()).color(t.text_secondary))))
            .child(input)
            .child(theme::divider(t));
        if let Some(path) = &s.task.local_file {
            quick = quick.child(row().w_full().gap(8.0).items_center()
                .child(text(format!("优先处理文件 · {}", path.display())).font(t.label())
                    .color(t.text_secondary).grow(1.0).min_w(0.0).truncate().help(path.to_string_lossy()))
                .child(theme::action_btn(t, "home-clear-file", "清除文件", false, false,
                    |s: &mut AppState, _| s.task.local_file = None)));
        }
        for (idx, check) in checks.iter().enumerate() {
            let route = check.target;
            let fg = if check.ready { t.ok } else if check.blocking { t.warn } else { t.text_secondary };
            quick = quick.child(row().key(format!("home-setup-check-{idx}")).w_full().items_center().gap(8.0)
                .child(text(check.label).font(t.label()).color(t.text_secondary).w(68.0))
                .child(text(&check.detail).font(t.caption()).color(t.text).grow(1.0).min_w(0.0).truncate().help(&check.detail))
                .child(text(check.status()).font(t.label()).color(fg))
                .child(theme::action_btn(t, &format!("home-fix-{idx}"), "设置", false, false,
                    move |s: &mut AppState, _| super::open_setup(s, route))));
        }
        let blocker = s.start_blocker();
        if target.is_none() {
            if let Some(reason) = &blocker {
                quick = quick.child(text(reason).font(t.caption()).color(t.text_secondary).wrap());
            }
        }
        content = content.child(quick.child(theme::divider(t)).child(row().w_full().justify_end().gap(8.0)
            .child(theme::action_btn(t, "home-new-task", "选择文件或风格", false, false,
                |s: &mut AppState, _| s.nav.route = Route::Create))
            .child(if let Some(target) = target {
                theme::action_btn(t, "home-config-pipeline", config_label, true, false,
                    move |s: &mut AppState, _| super::open_setup(s, target))
            } else {
                theme::action_btn(t, "home-start-create", "开始提炼", true, blocker.is_some(),
                    |s: &mut AppState, _| super::create::trigger_start(s))
            })));
    } else {
        let pipeline = crate::glass::panel(row(), t).w_full().gap(t.s4()).items_center().padding(t.s4())
            .radius(t.r_lg())
            .child(service("转写", &checks[0].detail, &icons::MIC, Color::srgb_u8(64, 133, 192)))
            .child(service("总结", &checks[1].detail, &icons::SPARKLES, Color::srgb_u8(136, 110, 190)))
            .child(theme::icon_label_btn(t, "home-config-pipeline", &icons::SETTINGS, config_label, false, false,
                move |s: &mut AppState, _| super::open_setup(s, target.unwrap_or(SetupTarget::Summary))));
        content = content.child(header);
        if s.home.is_some() || s.settings.profiles.is_some() {
            content = content.child(pipeline);
        }
    }
    let notes = s.home.as_ref().map(|h| &h.recent_notes).unwrap_or(&s.library.entries);
    let tasks = s.home.as_ref().map(|h| &h.recent_tasks).unwrap_or(&s.tasks);
    if let Some(err) = &s.home_error {
        let mut message = col().key("home-load-error").w_full().gap(t.s2())
            .child(text(err).font(t.body()).color(t.err).wrap());
        if s.runtime.is_some() {
            message = message.child(theme::action_btn(t, "home-retry", "重新读取", false, false,
                |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        s.home_error = None;
                        d.refresh_home_and_tasks();
                    }
                }));
        }
        content = content.child(message);
    } else if s.home.is_none() && notes.is_empty() && tasks.is_empty() {
        content = content.child(theme::skeleton(t, "home-skeleton", "正在读取最近记录…", 6));
    }
    let section = |title: &str, key: &str, label: &str, route| {
        col().min_w(0.0).gap(t.s1() + extra * 0.4).child(row().w_full().items_center()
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
            }).fill(Color::TRANSPARENT).border(0., Color::TRANSPARENT).px(6.)))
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
        recent_notes = recent_notes.child(row().items_center().key(format!("home-note-{id}"))
            .role("button").label(&entry.title).help(&entry.source)
            .w_full().py(t.s2()).px(6.).gap(t.s3()).radius(t.r_md())
            .hover_fill(t.bg_hover)
            .control_feedback(t)
            .focusable(true)
            .on_press(move |s: &mut AppState| {
                super::library::select_library_note(s, id);
                s.nav.route = Route::Library;
            })
            .child(row().size(36., 38.).center().radius(t.r_sm()).continuous_corners().fill(if entry.favorite { t.warn_soft } else { t.info_soft })
                .child(icons::ic(&icons::FILE_TEXT, 19., if entry.favorite { t.warn } else { t.info })))
            .child(col().grow(1.0).min_w(0.0).gap(3.0)
                .child(title.child(text(&entry.title).font(t.card_title()).color(t.text)
                    .grow(1.0).min_w(0.0).truncate()))
                .child(row().w_full().items_center().gap(t.s2())
                    .child(text(source).font(t.caption()).color(t.text_muted).grow(1.0).min_w(0.0).truncate())
                    .child(text(entry.created_at.split_whitespace().next().unwrap_or_default()).help(&entry.created_at).font(t.caption()).color(t.text_muted)))));
    }
    if notes.is_empty() {
        recent_notes = recent_notes.child(text("暂无笔记，提炼完成后可在这里继续阅读。")
            .font(t.caption()).color(t.text_secondary).wrap());
    }
    let mut recent_tasks = section("近期任务", "home-open-tasks", "任务记录", Route::Tasks);
    for rec in tasks.iter().take(6) {
        let (label, color, fill) = theme::task_status(t, rec.state);
        recent_tasks = recent_tasks.child(row().key(format!("home-task-{}", rec.id))
            .w_full().py(t.s3()).gap(t.s2()).items_center()
            .child(col().grow(1.).min_w(0.).gap(3.)
                .child(text(&rec.title).font(t.body_medium()).color(t.text).truncate())
                .child(text(&rec.started_at).font(t.caption()).color(t.text_muted)))
            .child(theme::pill(t, label, color, fill)));
    }
    if tasks.is_empty() {
        recent_tasks = recent_tasks.child(text("暂无任务记录").font(t.caption()).color(t.text_muted));
    }
    if !welcome && (s.home.is_some() || !notes.is_empty() || !tasks.is_empty()) {
        let lists = if workspace >= 840.0 {
            row().w_full().gap(t.s6() * 1.5)
                .child(recent_notes.w(0.0).grow(3.0))
                .child(recent_tasks.w(0.0).grow(2.0))
        } else {
            col().w_full().gap(t.s4()).child(recent_notes.w_full()).child(recent_tasks.w_full())
        };
        content = content.child(lists);
        if note_count > 0 && s.home_error.is_none() {
            if let Some(note) = continue_reading(s, t) {
                content = content.child(note);
            }
        }
    }
    let margin = if workspace < 760.0 { t.s4() } else { t.s6() };
    col().key("view-home").w_full().h_full().min_h(0.0)
        .scroll(ScrollSpec::default()).padding(margin).pt(margin + crate::glass::top_inset(t))
        .items_center().child(content)
}
