//! Shell layout assembling the unified native custom titlebar (`App::titlebar`),
//! animated resizable vector-icon sidebar with fixed-position toggle button,
//! active workspace view, storage bootstrap overlay, global confirmation modal
//! (including background-task exit guard), and floating toast stack.

pub mod create;
pub mod error;
pub mod home;
pub mod library;
pub(crate) mod palette;
pub mod progress;
pub mod qa;
pub mod result;
pub mod settings;
pub mod tasks;

use rune::{
    Color, ColorScheme, Cursor, Cx, Drag, El, FileDialogOptions, Phase, ScrollSpec, col, el, row,
    text,
};

use crate::{glass, icons};
use crate::state::shortcuts::Shortcut;
use crate::state::nav::{SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN};
use crate::state::{AiSubTab, AppState, ConfirmAction, Route, SettingsTab, SetupTarget, TranscriptionTab};
use crate::theme::{self, ControlFeedback, Tokens};
use crate::TITLEBAR_HEIGHT;

/// Returns true only for safe external URL schemes allowed to leave the app.
pub fn is_safe_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("mailto:")
}

/// Open an external URL strictly after scheme validation (`http`/`https`/`mailto`),
/// surfacing any error as a non-crashing toast.
pub fn open_external_url(s: &mut AppState, url: &str, tx: &mut rune::Tx) {
    let trimmed = url.trim();
    if !is_safe_external_url(trimmed) {
        s.push_toast(format!("已拦截不安全的链接协议：{trimmed}"), true);
        return;
    }
    let display = trimmed.to_string();
    if let Err(err) = tx.open_url_then(trimmed, move |st: &mut AppState, res, _| {
        if let Err(e) = res {
            st.push_toast(format!("无法打开外部链接 {display}：{e}"), true);
        }
    }) {
        s.push_toast(format!("无法打开外部链接：{err}"), true);
    }
}

// Display only. Keep indentation intact so an indented code block cannot become a heading.
fn strip_leading_h1<'a>(md: &'a str, title: &str) -> &'a str {
    let mut rest = md;
    while let Some((line, tail)) = rest.split_once('\n') {
        if !line.trim().is_empty() { break; }
        rest = tail;
    }
    let (line, tail) = rest.split_once('\n').unwrap_or((rest, ""));
    let heading = line.trim_start_matches(' ');
    if line.len() - heading.len() <= 3 && !title.trim().is_empty()
        && heading.strip_prefix("# ").is_some_and(|h| h.trim() == title.trim()) {
        return tail.trim_start_matches(['\r', '\n']);
    }
    md
}

#[test]
fn only_matching_opening_heading_is_hidden() {
    let raw = "\r\n#  标题 \r\n\r\n正文\n# 标题";
    assert_eq!(strip_leading_h1(raw, " 标题"), "正文\n# 标题");
    for md in ["# 其他\n正文", "正文\n# 标题", "    # 标题", "~~~\n# 标题\n~~~", "## 标题"] {
        assert_eq!(strip_leading_h1(md, "标题"), md);
    }
}

pub fn root_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let mode = glass::Mode::for_window(s, cx);
    window_view(s, cx, mode)
}

pub(crate) fn window_view(s: &AppState, cx: &mut Cx<AppState>, mode: glass::Mode) -> El {
    let dark = s.is_dark(cx.system_dark());
    let reduced = s.nav.reduce_motion || cx.system_reduced_motion();
    cx.reduced_motion(reduced);
    cx.titlebar_height(TITLEBAR_HEIGHT);
    let mut t = Tokens {
        reduce_motion: reduced,
        glass: mode,
        ..Tokens::resolve(dark, cx.env().scale, s.nav.density)
    };
    if let Some(lab) = s.glass_lab { return glass::lab::view(lab, t, cx); }
    let focus = s.nav.route == Route::Library && s.library.focus_mode;
    if focus { t.glass = glass::Mode::Opaque; }
    // Stronger foreground on surfaces that can pass over arbitrary content.
    let mut chrome = t;
    glass::adapt_contrast(&mut chrome);
    if t.glass == glass::Mode::Opaque { t = chrome; }
    cx.caption_color(t.text);
    cx.focus_ring(2.0, 1.0, chrome.border_focus);

    let insets = cx.chrome_insets();
    let window_width = cx.window_width();
    // Keep the user's preference intact while giving medium windows an icon
    // rail automatically. The preference can still be restored at larger
    // widths without overwriting the saved setting.
    let force_compact_nav = window_width < 1280.0;
    let sidebar_w = if focus {
        0.0
    } else if force_compact_nav {
        crate::state::nav::SIDEBAR_WIDTH_COLLAPSED
    } else {
        s.nav.effective_sidebar_width()
    };
    let handle = if focus || s.nav.sidebar_collapsed || force_compact_nav { 0.0 } else { 4.0 };
    let gutter = if focus { 0. } else { 10. };
    let inset = sidebar_w + handle + gutter * 2.;
    let workspace = (window_width - inset).max(0.0);

    let titlebar = build_titlebar(s, chrome, insets.leading, insets.trailing);
    let under_title = t.glass.active() && matches!(s.nav.route,
        Route::Home | Route::Create | Route::Settings | Route::Result | Route::Error);
    let main_body = match s.nav.route {
        Route::Home => home::view(s, t, workspace, cx.window_height()),
        Route::Create => create::view(s, t, workspace),
        Route::Progress => progress::view(s, t, workspace),
        Route::Result => result::view(s, t),
        Route::Library => library::view(s, t, workspace, window_width),
        Route::Qa => qa::view(s, t),
        Route::Tasks => tasks::view(s, t, workspace),
        Route::Error => error::view(s, t),
        Route::Settings => settings::view(s, t, workspace, cx),
    };

    // The canvas is painted first, all the way to the window edges. Only the
    // interactive document is inset. Paint chrome last, outside the scroll clip.
    let mut body = col().key("main-pane").w_full().h_full().min_h(0.0);
    if t.glass.active() {
        body = body.child(glass::canvas(t, s.nav.route, window_width, cx.window_height()));
    }
    // Toggling the decorative canvas must not remount the scrolling document.
    body = body.child(col().key("document").w_full().h_full().min_w(0.0).min_h(0.0)
        .pl(inset)
        .pt(if under_title { 0.0 } else { TITLEBAR_HEIGHT })
        .child(main_body.transition(rune::Transition::opacity())
            .transition_opacity_motion(theme::page_anim(reduced), theme::page_anim(reduced))));
    if !focus {
        let mut nav = row().key("shell-navigation")
            .transition(rune::Transition::none())
            .pin(Some(gutter), Some(TITLEBAR_HEIGHT + gutter), None, Some(gutter))
            .child(build_sidebar(s, t, sidebar_w, force_compact_nav));
        if handle > 0.0 {
            nav = nav.child(build_sidebar_resizer(s, t));
        }
        body = body.child(nav);
    }

    let mut shell = col()
        .key("app-shell")
        .role("window")
        .w_full()
        .h_full()
        .fill(t.bg)
        .on_drop_files(|s: &mut AppState, files, _| {
            if let Some(first) = files.first() {
                s.task.local_file = Some(first.clone());
                s.task.drop_hover = false;
                if s.nav.route == Route::Home {
                    s.nav.route = Route::Create;
                }
                let name = first
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| first.to_string_lossy().into_owned());
                s.push_toast(format!("已载入本地文件：{name}"), false);
            }
        })
        .on_drop_hover(|s: &mut AppState, over, _| {
            s.task.drop_hover = over;
        })
        .child(body)
        .child(titlebar.absolute(0.0, 0.0));

    let t = chrome;
    if !s.toasts.is_empty() {
        let mut stack = col()
            .key("toast-stack")
            .pin(None, None, Some(16.), Some(88.))
            .gap(6.0)
            .w(320.0);
        for item in s.toasts.iter().rev() {
            let fg = if item.is_error { t.err } else { t.text };
            stack = stack.child(
                glass::popover(row(), t)
                    .key(format!("toast-{}", item.id))
                    .role("status")
                    .px(16.)
                    .py(12.)
                    .items_center()
                    .gap(8.0)
                    .wheel_passes_below()
                    .child(theme::status_dot(
                        if item.is_error { t.err } else { t.ok },
                        6.0,
                    ))
                    .child(
                        text(&item.message)
                            .font(t.caption())
                            .color(fg)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(if item.count > 1 {
                        theme::pill(
                            t,
                            &format!("×{}", item.count),
                            if item.is_error { t.err } else { t.text_secondary },
                            if item.is_error { t.err_soft } else { t.bg_active },
                        )
                    } else {
                        el().w(0.0).h(0.0)
                    }),
            );
        }
        shell = shell.child(stack);
    }

    if s.storage_setup_open {
        shell = shell.child(storage_setup_overlay(s, t));
    }

    if s.command_palette_open {
        shell = shell.child(palette::view(s, t, window_width));
    }
    if let Some(action) = s.shortcuts.recording {
        shell = shell.child(settings::appearance::record_shortcut(s, action, t, window_width));
    }

    if let Some(action) = &s.confirm_modal {
        shell = shell.child(confirm_modal_overlay(action, t));
    }

    shell
}

pub(crate) fn navigate(s: &mut AppState, route: Route, tx: &mut rune::Tx) {
    s.nav.reader_more_menu_open = false;
    if s.nav.route == Route::Settings && route != Route::Settings {
        s.clear_transient_secrets();
    }
    if route == Route::Settings && s.nav.route != route {
        s.nav.return_route = s.nav.route;
    }
    if s.nav.reduce_motion {
        tx.instant();
    } else {
        tx.motion_curve(theme::page_anim(false));
    }
    s.nav.route = route;
    if route == Route::Library {
        if s.library.snapshot.is_none() {
            s.refresh_library_now();
        }
        if s.library.selected_id.is_none() {
            s.library.selected_id = s.library.entries.first().map(|e| e.id);
        }
        if let (Some(id), Some(d)) = (s.library.selected_id, s.dispatcher()) {
            if s.library.selected_markdown.is_none() && !s.library.selected_loading {
                s.library.selected_loading = true;
                d.load_history_markdown(id);
            }
        }
    } else if route == Route::Qa {
        if let (Some(id), Some(d)) = (s.active_note_chat_target(), s.dispatcher()) {
            d.load_history_conversation(id);
        }
    }
}

/// Integrated custom titlebar (`App::titlebar`):
/// - Blends directly with the sidebar/chrome surface (38pt high).
/// - Leading brand logo + wordmark have `.no_window_drag()` so double-clicking the logo
///   NEVER triggers Win32 `HTSYSMENU` / `SC_CLOSE`.
/// - Single sidebar toggle button stays pinned at the EXACT same screen coordinates
///   whether the sidebar is expanded or collapsed.
/// - Center blank area carries `.window_drag()` so dragging moves the window and
///   double-clicking blank area maximizes/restores.
/// - Trailing padding reserves `insets.trailing` for Rune's native Windows caption buttons
///   (min/max/close with red hover and Windows 11 Snap Layouts) — zero duplicate buttons.
fn build_titlebar(s: &AppState, t: Tokens, leading: f32, trailing: f32) -> El {
    let collapsed = s.nav.sidebar_collapsed;
    let toggle_tip = format!("{}侧边栏 ({})", if collapsed { "展开" } else { "折叠" },
        s.shortcuts.display(Shortcut::Sidebar));
    let toggle_icon = if collapsed {
        &icons::PANEL_LEFT_OPEN
    } else {
        &icons::PANEL_LEFT_CLOSE
    };

    let (theme_icon, theme_tip) = match s.nav.appearance {
        ColorScheme::System => (&icons::MONITOR, "配色：跟随系统（点击切换为浅色）"),
        ColorScheme::Light => (&icons::SUN, "配色：浅色（点击切换为深色）"),
        ColorScheme::Dark => (&icons::MOON, "配色：深色（点击切换为跟随系统）"),
    };

    let breadcrumb = match s.nav.route {
        Route::Settings => format!("设置   ›   {}", s.nav.settings_breadcrumb()),
        Route::Library => {
            if let Some(entry) = s.selected_library_entry() {
                format!("笔记库   ›   {}", entry.title)
            } else {
                "笔记库".into()
            }
        }
        r => r.title().to_string(),
    };

    let mut bar = glass::toolbar(row(), t)
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .items_center()
        .window_drag()
        .pl(leading + 10.0)
        .pr(trailing + 8.0)
        .gap(8.0)
        // Official logo + brand wordmark: explicitly client-area (`.no_window_drag()`)
        // so double-clicking the top-left icon can NEVER close the window.
        .child(
            row()
                .key("titlebar-brand")
                .no_window_drag()
                .items_center()
                .gap(7.0)
                .shrink_by(0.0)
                .child(icons::app_logo(21.0))
                .child(
                    text("VedioNotes")
                        .font(rune::TextStyle::new(13.0, 650.0).tracking(-0.1))
                        .color(t.text),
                ),
        )
        // Fixed-position single sidebar toggle button — never jumps when collapsing/expanding.
        .child(
            row()
                .key("sidebar-toggle-btn")
                .role("button")
                .label(&toggle_tip)
                .help(toggle_tip)
                .no_window_drag()
                .size(26.0, 26.0)
                .radius(t.r_sm())
                .center()
                .shrink_by(0.0)
                .hover_fill(t.bg_hover)
                .control_feedback(t)
                .focusable(true)
                .on_press(|s: &mut AppState, tx: &mut rune::Tx| {
                    s.toggle_sidebar();
                    if s.nav.reduce_motion {
                        tx.instant();
                    } else {
                        tx.motion_curve(theme::sidebar_anim(s.nav.reduce_motion));
                    }
                })
                .child(icons::ic(toggle_icon, 15.0, t.text_secondary)),
        )
        // Subtle separator & centered/leading breadcrumb inside drag band
        .child(el().w(t.hair).h(14.0).fill(t.border_subtle).shrink_by(0.0))
        .child(
            text(breadcrumb)
                .font(rune::TextStyle::new(12.5, 500.0))
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );

    // Compact background task indicator inside titlebar (replaces overlapping floating pill)
    if s.task.running && s.nav.route != Route::Progress {
        let pct = s.task.progress.as_ref().map(|p| p.percent).unwrap_or(5);
        bar = bar.child(
            row()
                .key("bg-task-pill")
                .role("button")
                .label("返回进行中的提炼任务")
                .help("点击查看当前提炼进度")
                .no_window_drag()
                .h(24.0)
                .px(9.0)
                .radius(999.0)
                .items_center()
                .gap(6.0)
                .shrink_by(0.0)
                .fill(t.accent_soft)
                .border(t.hair, t.accent.alpha(0.35))
                .hover_fill(t.accent.alpha(0.22))
                .control_feedback(t)
                .focusable(true)
                .on_press(|s: &mut AppState| s.nav.route = Route::Progress)
                .child(theme::status_dot(t.accent, 6.0))
                .child(
                    text(format!("提炼中 {pct}%"))
                        .font(rune::TextStyle::new(12.0, 500.0))
                        .color(t.accent_text),
                ),
        );
    }

    bar = bar.child(
        glass::search_field(row(), t).key("palette-open").role("button").label("命令面板")
            .help(format!("命令面板 ({})", s.shortcuts.display(Shortcut::Palette)))
            .no_window_drag().h(30.).w(192.).px(12.).gap(8.).items_center().shrink_by(0.)
            .hover_fill(t.text.alpha(0.085)).control_feedback(t).focusable(true)
            .on_press(palette::toggle)
            .child(icons::ic(&icons::SEARCH, 14.0, t.text_secondary))
            .child(text("搜索命令").font(t.label()).color(t.text_secondary).grow(1.))
            .child(text(s.shortcuts.display(Shortcut::Palette)).font(t.caption()).color(t.text_muted).px(5.).radius(5.).fill(t.text.alpha(0.05))),
    );

    // Compact theme toggle button before native caption controls
    bar = bar.child(
        row()
            .key("sidebar-theme-btn")
            .role("button")
            .label("切换主题")
            .help(theme_tip)
            .no_window_drag()
            .size(26.0, 26.0)
            .radius(t.r_sm())
            .center()
            .shrink_by(0.0)
            .hover_fill(t.bg_hover)
            .control_feedback(t)
            .focusable(true)
            .on_press(|s: &mut AppState, tx: &mut rune::Tx| {
                s.cycle_appearance(tx);
            })
            .child(icons::ic(theme_icon, 15.0, t.text_secondary)),
    );

    bar
}

fn build_sidebar_resizer(s: &AppState, t: Tokens) -> El {
    let highlight = if s.nav.sidebar_resizing {
        t.accent.alpha(0.65)
    } else {
        Color::TRANSPARENT
    };
    el().key("sidebar-resizer")
        .w(4.0)
        .h_full()
        .fill(highlight)
        .hover_fill(t.accent.alpha(0.35))
        .cursor(Cursor::ResizeColumn)
        .help("拖动调整侧边栏宽度")
        .on_drag(|s: &mut AppState, d: &mut Drag, _tx: &mut rune::Tx| match d.phase {
            Phase::Down => {
                d.data = s.nav.sidebar_width;
                s.nav.sidebar_resizing = true;
            }
            Phase::Move => {
                s.nav.sidebar_width =
                    (d.data + d.dx).clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX);
            }
            Phase::Up => {
                s.nav.sidebar_resizing = false;
                s.persist_appearance();
            }
        })
}

const NAV_HEIGHT: f32 = 36.;
const NAV_GAP: f32 = 3.;
const NAV_HEADER: f32 = 28.;

fn build_sidebar(s: &AppState, t: Tokens, width: f32, force_compact: bool) -> El {
    let collapsed = s.nav.sidebar_collapsed || force_compact;
    let asr = s.transcription_setup_check();
    let llm = s.summary_setup_check();
    let color = |check: &crate::state::SetupCheck| {
        if check.ready { t.ok } else if check.blocking { t.warn } else { t.text_secondary }
    };
    let asr_color = color(&asr);
    let llm_color = color(&llm);

    let nav_items: &[(Route, &str, &'static rune::Icon)] = &[
        (Route::Home, "概览", &icons::HOME),
        (Route::Create, "新建提炼", &icons::PLUS),
        (Route::Library, "笔记库", &icons::LIBRARY),
        (Route::Qa, "同篇问答", &icons::MESSAGE_SQUARE),
        (Route::Tasks, "任务记录", &icons::HISTORY),
    ];

    let pad = if collapsed { 8. } else { 10. };
    let mut nav_col = col().w_full().grow(1.).min_h(0.).padding(pad)
        .gap(NAV_GAP).scroll(ScrollSpec::default());
    let selected = match s.nav.route {
        Route::Progress | Route::Result | Route::Error => Route::Create,
        r => r,
    };
    // One keyed optical layer travels independently of the buttons. The
    // footer is bottom-anchored so wrapping its status cannot move the pill.
    let (top, bottom) = if let Some(i) = nav_items.iter().position(|(r, _, _)| *r == selected) {
        let groups = if collapsed { 0 } else if i < 2 { 1 } else { 2 };
        let y = pad + i as f32 * (NAV_HEIGHT + NAV_GAP)
            + groups as f32 * (NAV_HEADER + NAV_GAP);
        (Some(y), None)
    } else {
        (None, Some(8.))
    };
    let lens = glass::selection(el().key("nav-selection")
        .pin(Some(pad), top, Some(pad), bottom).h(NAV_HEIGHT).radius(NAV_HEIGHT * 0.5), t);
    for (route, label, ic) in nav_items {
        if !collapsed && matches!(route, Route::Home | Route::Library) {
            nav_col = nav_col.child(row().w_full().h(NAV_HEADER).items_center().px(12.)
                .child(text(if *route == Route::Home { "工作区" } else { "资料库" })
                    .font(t.caption()).color(t.text_muted)));
        }
        let active = selected == *route;
        nav_col = nav_col.child(sidebar_row(
            t,
            &format!("nav-{label}"),
            label,
            ic,
            active,
            collapsed,
            {
                let r = *route;
                move |s: &mut AppState, tx: &mut rune::Tx| navigate(s, r, tx)
            },
        ));
    }

    // Dots-only and labelled status rows have different paint trees. Don't
    // retain one as the other while the sidebar is changing width.
    let mut footer = col()
        .key(if collapsed { "sidebar-compact-footer" } else { "sidebar-full-footer" })
        .transition(rune::Transition::none())
        .w_full()
        .px(pad)
        .py(8.0)
        .gap(8.);

    if collapsed {
        footer = footer.child(
            row()
                .w_full()
                .py(2.0)
                .items_center()
                .justify_center()
                .gap(5.0)
                .help(format!("{}  ·  {}", asr.detail, llm.detail))
                .child(theme::status_dot(asr_color, 6.0))
                .child(theme::status_dot(llm_color, 6.0)),
        );
    } else {
        footer = footer.child(
            row()
                .w_full()
                .px(4.0)
                .py(2.0)
                .items_center()
                .flex_wrap()
                .gap(4.0)
                .child(theme::status_dot(asr_color, 6.0))
                .child(
                    text(format!("转写 {}", asr.status())).help(&asr.detail)
                        .font(t.caption())
                        .color(t.text_muted),
                )
                .child(el().grow(1.0))
                .child(theme::status_dot(llm_color, 6.0))
                .child(
                    text(format!("总结 {}", llm.status())).help(&llm.detail)
                        .font(t.caption())
                        .color(t.text_muted),
                ),
        );
    }

    footer = footer.child(sidebar_row(
        t,
        "nav-settings",
        "设置",
        &icons::SETTINGS,
        s.nav.route == Route::Settings,
        collapsed,
        |s: &mut AppState, tx: &mut rune::Tx| navigate(s, Route::Settings, tx),
    ));

    let mut node = glass::sidebar(col(), t)
        .key("sidebar")
        .role("navigation")
        .h_full()
        .shrink_by(0.0)
        .radius(glass::GlassMaterial::Sidebar.optics(t.dark).radius)
        .child(lens)
        .child(nav_col)
        .child(footer);

    // Disable width transition while actively dragging the resizer so pointer tracks 1:1.
    if s.nav.sidebar_resizing || t.reduce_motion {
        node = node.w(width);
    } else {
        node = node.animated_width(width, theme::sidebar_width_anim(t.reduce_motion));
    }
    node
}

fn sidebar_row(
    t: Tokens,
    key: &str,
    label: &str,
    ic: &'static rune::Icon,
    active: bool,
    collapsed: bool,
    on_press: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let fg = if active { t.accent_text } else { t.text };
    let ic_fg = if active { fg } else { t.border_focus };
    let mut r = row()
        .key(key)
        .role("button")
        .label(label)
        .h(NAV_HEIGHT).shrink_by(0.)
        .w_full()
        .px(if collapsed { 0. } else { 12. })
        .radius(NAV_HEIGHT * 0.5)
        .items_center()
        .gap(10.)
        .hover_fill(t.text.alpha(if active { 0.04 } else { 0.06 }))
        .control_feedback(t)
        .press_fill(t.text.alpha(0.11))
        .a11y_selected(active)
        .focusable(true)
        .on_press(on_press);
    if collapsed {
        r = r
            .help(label)
            .justify_center()
            .child(icons::ic(ic, 17.0, ic_fg));
    } else {
        r = r
            .child(icons::ic(ic, 17.0, ic_fg))
            .child(
                text(label)
                    .font(rune::TextStyle::new(
                        14.0,
                        if active { 600.0 } else { 500.0 },
                    ))
                    .color(fg)
                    .truncate(),
            );
    }
    r
}

fn confirm_modal_overlay(action: &ConfirmAction, t: Tokens) -> El {
    let title = action.title();
    let desc = action.description();
    let ok_label = match action {
        ConfirmAction::DeleteNote { .. } => "删除笔记",
        ConfirmAction::DeleteProfile { .. } => "删除配置档",
        ConfirmAction::DeleteLocalModel { .. } => "删除本地模型",
        ConfirmAction::DeleteCuda => "移除 CUDA",
        ConfirmAction::DeleteSenseVoice { .. } => "删除 SenseVoice 模型",
        ConfirmAction::DeleteCustomStyle { .. } => "删除自定义风格",
        ConfirmAction::DeleteCookie { .. } => "删除 Cookie",
        ConfirmAction::ClearAllCache => "清理全部缓存",
        ConfirmAction::ClearLogs => "清空日志",
        ConfirmAction::QuitWithRunningTask => "中止任务并退出",
    };
    let cancel_label = if matches!(action, ConfirmAction::QuitWithRunningTask) {
        "继续运行"
    } else {
        "取消"
    };
    let pending = action.clone();
    col()
        .key("confirm-modal")
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(t.scrim())
        .child(
            glass::dialog(col().padding(t.s6()).gap(t.s4()), t)
                .w(420.0)
                .child(text(title).font(t.section_title()).color(t.text))
                .child(text(desc).font(t.body()).color(t.text_secondary).wrap())
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(theme::action_btn(
                            t,
                            "confirm-modal-cancel",
                            cancel_label,
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.confirm_modal = None;
                            },
                        ))
                        .child(theme::danger_btn(
                            t,
                            "confirm-modal-ok",
                            ok_label,
                            move |s: &mut AppState, tx: &mut rune::Tx| {
                                if matches!(pending, ConfirmAction::QuitWithRunningTask) {
                                    s.confirm_modal = None;
                                    tx.close_window();
                                } else {
                                    execute_confirm(s, pending.clone());
                                    s.confirm_modal = None;
                                }
                            },
                        )),
                ),
        )
}

fn execute_confirm(s: &mut AppState, action: ConfirmAction) {
    match action {
        ConfirmAction::DeleteNote { id, .. } => {
            if let Some(d) = s.dispatcher() {
                d.delete_history(id);
            } else {
                s.library.entries.retain(|e| e.id != id);
                s.library.pending_delete_id = None;
                s.library.selected_id = s.library.entries.first().map(|e| e.id);
                s.push_toast("已删除笔记", false);
            }
        }
        ConfirmAction::DeleteProfile {
            profile_type,
            profile_id,
            ..
        } => {
            if let Some(d) = s.dispatcher() {
                d.delete_profile(profile_type, profile_id);
            } else {
                s.push_toast("演示模式下跳过删除配置档", false);
            }
        }
        ConfirmAction::DeleteLocalModel { model_id } => {
            if let Some(d) = s.dispatcher() {
                d.delete_local_model(model_id);
            } else {
                s.push_toast("演示模式下不删除本地模型", false);
            }
        }
        ConfirmAction::DeleteCuda => {
            if let Some(d) = s.dispatcher() {
                d.delete_cuda();
            } else {
                s.push_toast("演示模式下不移除 CUDA 运行时", false);
            }
        }
        ConfirmAction::DeleteSenseVoice { model } => {
            if let Some(d) = s.dispatcher() {
                d.delete_sensevoice(model);
            } else {
                s.push_toast("演示模式下不删除 SenseVoice 模型", false);
            }
        }
        ConfirmAction::DeleteCustomStyle { id, revision, .. } => {
            if let Some(d) = s.dispatcher() {
                s.settings.style_saves += 1;
                d.delete_custom_style(id, revision);
            } else {
                s.push_toast("演示模式下跳过删除风格", false);
            }
        }
        ConfirmAction::DeleteCookie { platform, .. } => {
            if let Some(d) = s.dispatcher() {
                d.delete_cookie(platform);
            } else {
                s.push_toast("演示模式下跳过删除 Cookie", false);
            }
        }
        ConfirmAction::ClearAllCache => {
            if let Some(d) = s.dispatcher() {
                d.clear_cache(vedionotes_core::data_management::CacheCategory::All);
            } else {
                s.push_toast("演示模式下跳过清理全部缓存", false);
            }
        }
        ConfirmAction::ClearLogs => {
            if let Some(d) = s.dispatcher() {
                d.clear_logs();
            } else {
                s.push_toast("演示模式下跳过清空日志", false);
            }
        }
        ConfirmAction::QuitWithRunningTask => {}
    }
}

fn storage_setup_overlay(s: &AppState, t: Tokens) -> El {
    let default_dir = s
        .settings
        .storage_layout
        .as_ref()
        .map(|l| l.defaults.app_data_dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    let input = t.field(rune_kit::TextInput::new(&s.settings.storage_root_input)
        .width(None)
        .placeholder("选择便携数据目录路径…")
        .on_edit(|s: &mut AppState| &mut s.settings.storage_root_input));

    col()
        .key("storage-setup-modal")
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(t.scrim())
        .child(
            glass::dialog(col().padding(t.s6()).gap(t.s4()), t)
                .w(480.0)
                .child(text("初始化存储目录").font(t.page_title()).color(t.text))
                .child(
                    text("首次启动需要指定应用数据、模型与 Markdown 默认保存根目录。")
                        .font(t.body())
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(
                    text(format!("推荐路径：{default_dir}"))
                        .font(t.mono())
                        .color(t.text_muted)
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(col().grow(1.0).min_w(0.0).child(input))
                        .child(theme::action_btn(
                            t,
                            "storage-pick-folder",
                            "浏览",
                            false,
                            false,
                            |_: &mut AppState, tx: &mut rune::Tx| {
                                let opts = FileDialogOptions {
                                    title: "选择 VedioNotes 数据根目录".into(),
                                    ..Default::default()
                                };
                                tx.open_folder(opts, |s: &mut AppState, res, _| {
                                    if let Ok(Some(path)) = res {
                                        s.settings
                                            .storage_root_input
                                            .replace_text(path.to_string_lossy().as_ref());
                                    }
                                });
                            },
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(theme::action_btn(
                            t,
                            "storage-skip",
                            "稍后设置",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.storage_setup_open = false;
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "storage-init",
                            "确认并初始化",
                            true,
                            false,
                            |s: &mut AppState, _| {
                                let mut root =
                                    s.settings.storage_root_input.text.trim().to_string();
                                if root.is_empty() {
                                    if let Some(l) = &s.settings.storage_layout {
                                        root =
                                            l.defaults.app_data_dir.to_string_lossy().into_owned();
                                    }
                                }
                                if !root.is_empty() {
                                    if let Some(d) = s.dispatcher() {
                                        d.initialize_storage_layout(root);
                                    } else {
                                        s.push_toast(format!("已准备初始化目录：{root}"), false);
                                    }
                                    s.storage_setup_open = false;
                                }
                            },
                        )),
                ),
        )
}

pub fn open_setup(s: &mut AppState, target: SetupTarget) {
    use vedionotes_core::domain::TranscriptionMode;
    if s.nav.route != Route::Settings {
        s.nav.return_route = s.nav.route;
    }
    s.settings.clear_revealed_secret();
    match target {
        SetupTarget::Transcription => {
            s.nav.settings_tab = SettingsTab::Transcription;
            s.nav.transcription_tab = match s.current_transcription_mode() {
                TranscriptionMode::SensevoiceCpu => TranscriptionTab::Cpu,
                TranscriptionMode::WhisperLocal => TranscriptionTab::Gpu,
                TranscriptionMode::OnlineProfile => TranscriptionTab::Online,
            };
        }
        SetupTarget::Summary | SetupTarget::Style => {
            s.nav.settings_tab = SettingsTab::Ai;
            s.nav.ai_sub_tab = if target == SetupTarget::Style { AiSubTab::Prompts } else { AiSubTab::Llm };
        }
    }
    s.nav.route = Route::Settings;
}

#[cfg(test)]
mod tests;
