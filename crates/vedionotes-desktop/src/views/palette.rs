//! Keyboard and pointer navigation use the same actions as the sidebar.
use rune::{col, row, text, El, Key, Tx};

use crate::icons;
use crate::state::{AppState, Route};
use crate::theme::{ControlFeedback, Tokens};

const COMMANDS: &[(Route, &str, &str)] = &[
    (Route::Home, "转到概览", "查看最近笔记和任务"),
    (Route::Create, "新建提炼", "输入来源并创建笔记"),
    (Route::Library, "打开笔记库", "搜索和阅读笔记"),
    (Route::Tasks, "打开任务记录", "查看处理历史"),
    (Route::Settings, "打开设置", "转写、模型服务与快捷键"),
    (Route::Qa, "同篇问答", "继续当前笔记的问答"),
    (Route::Progress, "提炼进度", "返回正在运行的任务"),
    (Route::Result, "提炼结果", "返回上次提炼的笔记"),
];

fn matches(s: &AppState) -> Vec<usize> {
    let query = s.command_palette_input.text.trim();
    COMMANDS.iter().enumerate().filter_map(|(idx, (route, label, hint))| {
        let available = match route {
            Route::Progress => s.task.running,
            Route::Result => s.task.last_result.is_some(),
            _ => true,
        };
        (available && (label.contains(query) || hint.contains(query))).then_some(idx)
    }).collect()
}

pub(crate) fn close(s: &mut AppState) {
    s.command_palette_open = false;
    s.command_palette_input.clear();
    s.command_palette_index = 0;
}

pub(crate) fn toggle(s: &mut AppState, tx: &mut Tx) {
    if s.command_palette_open {
        close(s);
    } else if s.confirm_modal.is_none() && !s.storage_setup_open && s.shortcuts.recording.is_none() {
        s.nav.reader_more_menu_open = false;
        s.command_palette_open = true;
        tx.focus_when_shown("command-palette-input", false);
    }
}

pub(crate) fn handle_key(s: &mut AppState, key: &Key, tx: &mut Tx) -> bool {
    match key {
        Key::Escape => close(s),
        Key::Up | Key::Down => {
            let n = matches(s).len().max(1);
            let step = if *key == Key::Down { 1 } else { n - 1 };
            s.command_palette_index = (s.command_palette_index + step) % n;
            tx.focus("command-palette-input", false);
        }
        _ => return false,
    }
    true
}

fn activate(s: &mut AppState, idx: usize, tx: &mut Tx) {
    close(s);
    super::navigate(s, COMMANDS[idx].0, tx);
}

pub(super) fn view(s: &AppState, t: Tokens, width: f32) -> El {
    let results = matches(s);
    let mut list = col().w_full().gap(3.);
    for (pos, &idx) in results.iter().enumerate() {
        let (_, label, hint) = COMMANDS[idx];
        let selected = s.command_palette_index.min(results.len() - 1) == pos;
        let icon = [&icons::HOME, &icons::PLUS, &icons::LIBRARY, &icons::HISTORY,
            &icons::SETTINGS, &icons::MESSAGE_SQUARE, &icons::ZAP, &icons::FILE_TEXT][idx];
        list = list.child(
            row().key(format!("command-palette-item-{idx}")).role("button").label(label)
                .w_full().px(14.).py(9.).radius(t.r_md()).items_center().gap(8.0)
                .fill(if selected { t.selection() } else { rune::Color::TRANSPARENT })
                .a11y_selected(selected).hover_fill(t.bg_hover).control_feedback(t).focusable(true)
                .on_press(move |s: &mut AppState, tx: &mut Tx| activate(s, idx, tx))
                .child(icons::ic(icon, 17., if selected { t.border_focus } else { t.text_secondary }))
                .child(text(label).font(t.body_medium()).color(t.text).grow(1.0))
                .child(text(hint).font(t.caption()).color(t.text_muted)),
        );
    }
    if results.is_empty() {
        list = list.child(text("没有匹配的命令").font(t.caption()).color(t.text_muted).padding(10.0));
    }
    crate::glass::dialog(col(), t).key("command-palette").role("dialog")
        .pin(Some((width - 548.0) * 0.5), Some(crate::TITLEBAR_HEIGHT + 42.0), None, None)
        .modal(true, close)
        .w(548.).padding(14.).gap(10.)
        .child(rune_kit::TextInput::new(&s.command_palette_input)
            .width(None).plain().height(42.).text_style(rune::TextStyle::new(19., 450.).lh(26.))
            .leading_icon(&icons::SEARCH).leading_icon_size(21.).placeholder("搜索命令…")
            .on_edit(|s: &mut AppState| &mut s.command_palette_input)
            .on_change(|s: &mut AppState, _| s.command_palette_index = 0)
            .on_submit(|s: &mut AppState, tx| {
                let results = matches(s);
                if let Some(&idx) = results.get(s.command_palette_index).or_else(|| results.last()) {
                    activate(s, idx, tx);
                }
            })
            .build(t.kit).key("command-palette-input"))
        .child(crate::theme::divider(t))
        .child(list)
        .child(text("↑ ↓ 选择    Enter 执行    Esc 关闭").font(t.caption()).color(t.text_muted).px(10.0))
}
