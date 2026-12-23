//! Shell layout assembling collapsible sidebar, active workspace view,
//! storage bootstrap overlay, global destructive confirm modal, and floating toast stack.

pub mod create;
pub mod error;
pub mod home;
pub mod library;
pub mod progress;
pub mod qa;
pub mod result;
pub mod settings;
pub mod tasks;

use rune::{Color, ColorScheme, Cx, El, FileDialogOptions, ScrollSpec, col, el, row, text};

use crate::state::{AppState, ConfirmAction, Route, SettingsTab};
use crate::theme::{self, Tokens};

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

pub fn root_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = s.is_dark(cx.system_dark());
    cx.reduced_motion(s.nav.reduce_motion);
    let t = Tokens::resolve(dark, cx.env().scale, s.nav.density);

    let sidebar_w = if s.nav.sidebar_collapsed { 56.0 } else { 208.0 };
    let sidebar = build_sidebar(s, t, sidebar_w);

    let main_body = match s.nav.route {
        Route::Home => home::view(s, t),
        Route::Create => create::view(s, t),
        Route::Progress => progress::view(s, t),
        Route::Result => result::view(s, t),
        Route::Library => library::view(s, t),
        Route::Qa => qa::view(s, t),
        Route::Tasks => tasks::view(s, t),
        Route::Error => error::view(s, t),
        Route::Settings => settings::view(s, t),
    };

    let mut shell = row()
        .key("app-shell")
        .role("window")
        .w_full()
        .h_full()
        .fill(t.bg)
        .on_drop_files(|s: &mut AppState, files, _| {
            if let Some(first) = files.first() {
                s.task.local_file = Some(first.clone());
                s.task.url_input.clear();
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
        .child(sidebar)
        .child(
            col()
                .key("main-pane")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .fill(t.bg)
                .child(main_body),
        );

    if s.task.running && s.nav.route != Route::Progress {
        let pct = s.task.progress.as_ref().map(|p| p.percent).unwrap_or(5);
        shell = shell.child(
            row()
                .key("bg-task-pill")
                .role("button")
                .label("返回进行中的提炼任务")
                .pin(Some(sidebar_w + 16.0), None, None, Some(16.0))
                .h(34.0)
                .px(12.0)
                .radius(999.0)
                .items_center()
                .gap(8.0)
                .fill(t.bg_elevated)
                .border(t.hair, t.accent.alpha(0.6))
                .hover_fill(t.bg_hover)
                .focusable(true)
                .on_press(|s: &mut AppState| s.nav.route = Route::Progress)
                .child(theme::status_dot(t.accent, 7.0))
                .child(text(format!("提炼进行中 · {pct}%")).font(t.label()).color(t.text)),
        );
    }

    if !s.toasts.is_empty() {
        let mut stack = col()
            .key("toast-stack")
            .pin(None, None, Some(16.0), Some(16.0))
            .gap(6.0)
            .w(320.0);
        for item in s.toasts.iter().rev() {
            let fg = if item.is_error { t.err } else { t.text };
            let bd = if item.is_error {
                t.err.alpha(0.45)
            } else {
                t.border
            };
            stack = stack.child(
                row()
                    .key(format!("toast-{}", item.id))
                    .role("status")
                    .px(12.0)
                    .py(8.0)
                    .radius(t.r_md())
                    .items_center()
                    .gap(8.0)
                    .fill(t.bg_elevated)
                    .border(t.hair, bd)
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
                    ),
            );
        }
        shell = shell.child(stack);
    }

    if s.storage_setup_open {
        shell = shell.child(storage_setup_overlay(s, t));
    }

    if let Some(action) = &s.confirm_modal {
        shell = shell.child(confirm_modal_overlay(action, t));
    }

    shell
}

fn confirm_modal_overlay(action: &ConfirmAction, t: Tokens) -> El {
    let title = action.title();
    let desc = action.description();
    let pending = action.clone();
    col()
        .key("confirm-modal")
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::srgba_u8(0, 0, 0, 168))
        .child(
            theme::card(t)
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
                            "取消",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.confirm_modal = None;
                            },
                        ))
                        .child(theme::danger_btn(
                            t,
                            "confirm-modal-ok",
                            "确认执行",
                            move |s: &mut AppState, _| {
                                execute_confirm(s, pending.clone());
                                s.confirm_modal = None;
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
    }
}

fn build_sidebar(s: &AppState, t: Tokens, width: f32) -> El {
    let collapsed = s.nav.sidebar_collapsed;
    let asr_ready = s.active_transcription_profile().is_some()
        || s.current_transcription_mode()
            == vedionotes_core::domain::TranscriptionMode::SensevoiceCpu;
    let llm_ready = s.active_summary_profile().is_some();

    let brand = row()
        .key("sidebar-brand")
        .w_full()
        .h(48.0)
        .px(if collapsed { 10.0 } else { 14.0 })
        .items_center()
        .gap(8.0)
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .child(
            row()
                .size(26.0, 26.0)
                .radius(7.0)
                .center()
                .fill(t.accent)
                .child(
                    text("V")
                        .font(rune::TextStyle::new(14.0, 700.0))
                        .color(Color::WHITE),
                ),
        );
    let brand = if collapsed {
        brand.justify_center()
    } else {
        brand
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text("VedioNotes")
                            .font(rune::TextStyle::new(13.5, 650.0))
                            .color(t.text),
                    )
                    .child(text("Rune Native").font(t.caption()).color(t.text_muted)),
            )
            .child(
                row()
                    .key("sidebar-collapse-btn")
                    .role("button")
                    .label("折叠侧边栏")
                    .size(24.0, 24.0)
                    .radius(5.0)
                    .center()
                    .hover_fill(t.bg_hover)
                    .focusable(true)
                    .on_press(|s: &mut AppState| {
                        s.nav.sidebar_collapsed = !s.nav.sidebar_collapsed
                    })
                    .child(text("«").font(t.body_medium()).color(t.text_secondary)),
            )
    };

    let nav_items: &[(Route, &str, &str)] = &[
        (Route::Home, "概览", "H"),
        (Route::Create, "新建提炼", "+"),
        (Route::Library, "笔记库", "L"),
        (Route::Qa, "同篇问答", "Q"),
        (Route::Tasks, "任务记录", "T"),
    ];

    let mut nav_col = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(8.0)
        .gap(3.0)
        .scroll(ScrollSpec::default());

    for (route, label, glyph) in nav_items {
        let active = s.nav.route == *route
            || (*route == Route::Create
                && matches!(s.nav.route, Route::Progress | Route::Result | Route::Error));
        nav_col = nav_col.child(sidebar_row(
            t,
            &format!("nav-{label}"),
            label,
            glyph,
            active,
            collapsed,
            {
                let r = *route;
                move |s: &mut AppState| {
                    if s.nav.route == Route::Settings && r != Route::Settings {
                        s.clear_transient_secrets();
                    }
                    s.nav.route = r;
                    if r == Route::Library {
                        if s.library.selected_id.is_none() {
                            s.library.selected_id = s.library.entries.first().map(|e| e.id);
                        }
                        if let (Some(id), Some(d)) = (s.library.selected_id, s.dispatcher()) {
                            if s.library.selected_markdown.is_none() {
                                s.library.selected_loading = true;
                                d.load_history_markdown(id);
                            }
                        }
                    } else if r == Route::Qa {
                        if let (Some(id), Some(d)) = (s.active_note_chat_target(), s.dispatcher()) {
                            d.load_history_conversation(id);
                        }
                    }
                }
            },
        ));
    }

    let mut footer = col()
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .border_sides([t.hair, 0.0, 0.0, 0.0], t.border_subtle);

    if collapsed {
        footer = footer.child(
            row()
                .key("sidebar-expand-btn")
                .role("button")
                .label("展开侧边栏")
                .h(30.0)
                .w_full()
                .radius(6.0)
                .center()
                .hover_fill(t.bg_hover)
                .focusable(true)
                .on_press(|s: &mut AppState| s.nav.sidebar_collapsed = false)
                .child(text("⟩").font(t.caption()).color(t.text_muted)),
        );
    } else {
        footer = footer.child(
            row()
                .w_full()
                .px(8.0)
                .py(4.0)
                .items_center()
                .gap(8.0)
                .child(theme::status_dot(if asr_ready { t.ok } else { t.warn }, 6.0))
                .child(
                    text(if asr_ready { "ASR 就绪" } else { "ASR 未配" })
                        .font(t.caption())
                        .color(t.text_secondary),
                )
                .child(el().grow(1.0))
                .child(theme::status_dot(if llm_ready { t.ok } else { t.warn }, 6.0))
                .child(
                    text(if llm_ready { "LLM 就绪" } else { "LLM 未配" })
                        .font(t.caption())
                        .color(t.text_secondary),
                ),
        );
    }

    let next_theme_label = match s.nav.appearance {
        ColorScheme::System => "主题：系统",
        ColorScheme::Light => "主题：浅色",
        ColorScheme::Dark => "主题：深色",
    };
    if !collapsed {
        footer = footer.child(
            row()
                .key("sidebar-theme-btn")
                .role("button")
                .label("切换主题")
                .h(28.0)
                .w_full()
                .px(8.0)
                .radius(6.0)
                .items_center()
                .gap(8.0)
                .hover_fill(t.bg_hover)
                .focusable(true)
                .on_press(|s: &mut AppState, tx: &mut rune::Tx| {
                    let (next, pref_opt) = match s.nav.appearance {
                        ColorScheme::System => (ColorScheme::Light, Some(false)),
                        ColorScheme::Light => (ColorScheme::Dark, Some(true)),
                        ColorScheme::Dark => (ColorScheme::System, None),
                    };
                    s.nav.appearance = next;
                    s.nav.dark_override = None;
                    tx.set_color_scheme(next);
                    if let Some(d) = s.dispatcher() {
                        d.save_appearance(pref_opt, s.nav.density, s.nav.reduce_motion);
                    }
                })
                .child(text(next_theme_label).font(t.caption()).color(t.text_muted)),
        );
    }

    footer = footer.child(sidebar_row(
        t,
        "nav-settings",
        "设置",
        "S",
        s.nav.route == Route::Settings,
        collapsed,
        |s: &mut AppState| {
            if s.nav.route != Route::Settings {
                s.nav.return_route = s.nav.route;
                s.nav.route = Route::Settings;
            }
        },
    ));

    col()
        .key("sidebar")
        .role("navigation")
        .w(width)
        .h_full()
        .fill(t.bg_sidebar)
        .border_sides([0.0, t.hair, 0.0, 0.0], t.border_subtle)
        .child(brand)
        .child(nav_col)
        .child(footer)
}

fn sidebar_row(
    t: Tokens,
    key: &str,
    label: &str,
    glyph: &str,
    active: bool,
    collapsed: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let fg = if active { t.text } else { t.text_secondary };
    let bg = if active {
        t.bg_active
    } else {
        Color::TRANSPARENT
    };
    let mut r = row()
        .key(key)
        .role("button")
        .label(label)
        .h(32.0)
        .w_full()
        .px(if collapsed { 0.0 } else { 8.0 })
        .radius(6.0)
        .items_center()
        .gap(8.0)
        .fill(bg)
        .hover_fill(if active { t.bg_active } else { t.bg_hover })
        .focusable(true)
        .on_press(on_press);
    if collapsed {
        r = r.justify_center().child(
            text(glyph)
                .font(rune::TextStyle::new(
                    12.0,
                    if active { 700.0 } else { 500.0 },
                ))
                .color(if active { t.accent } else { fg }),
        );
    } else {
        r = r
            .child(
                row()
                    .size(18.0, 18.0)
                    .radius(4.0)
                    .center()
                    .fill(if active {
                        t.accent_soft
                    } else {
                        t.bg_elevated.alpha(0.6)
                    })
                    .child(
                        text(glyph)
                            .font(rune::TextStyle::new(10.5, 650.0))
                            .color(if active { t.accent } else { t.text_muted }),
                    ),
            )
            .child(
                text(label)
                    .font(rune::TextStyle::new(
                        12.5,
                        if active { 600.0 } else { 450.0 },
                    ))
                    .color(fg)
                    .truncate(),
            );
    }
    r
}

fn storage_setup_overlay(s: &AppState, t: Tokens) -> El {
    let default_dir = s
        .settings
        .storage_layout
        .as_ref()
        .map(|l| l.defaults.app_data_dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    let input = rune_kit::TextInput::new(&s.settings.storage_root_input)
        .width(None)
        .placeholder("选择便携数据目录路径…")
        .on_edit(|s: &mut AppState| &mut s.settings.storage_root_input)
        .build(t.kit);

    col()
        .key("storage-setup-modal")
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::srgba_u8(0, 0, 0, 130))
        .child(
            theme::card(t)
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

#[allow(dead_code)]
pub fn open_settings(s: &mut AppState, tab: SettingsTab) {
    if s.nav.route != Route::Settings {
        s.nav.return_route = s.nav.route;
    }
    s.nav.settings_tab = tab;
    s.nav.route = Route::Settings;
}
