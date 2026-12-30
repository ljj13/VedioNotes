//! Appearance settings: Theme (System/Light/Dark), compact density, reduced motion, sidebar collapse.

use rune::{ColorScheme, El, col, row, text};

use crate::state::{shortcuts::Shortcut, AppState};
use crate::theme::{self, DensityMode, Tokens};

fn persist_appearance(s: &AppState) {
    s.persist_appearance();
}

pub fn view(s: &AppState, t: Tokens) -> El {
    use crate::glass::GlassQuality::*;
    let levels = [Auto, High, Balanced, Low, Disabled];
    let glass_picker = theme::segmented_tabs(
        t, "appearance-glass", &["自动", "高质量", "均衡", "低功耗", "关闭"],
        levels.iter().position(|&q| q == s.nav.glass_quality).unwrap_or_default(),
        move |s: &mut AppState, idx, tx| {
            s.nav.glass_quality = levels[idx];
            tx.instant();
            persist_appearance(s);
        },
    );
    let scheme_labels = ["跟随系统", "浅色", "深色"];
    let scheme_idx = match s.nav.appearance {
        ColorScheme::System => 0,
        ColorScheme::Light => 1,
        ColorScheme::Dark => 2,
    };

    let scheme_picker = theme::segmented_tabs(
        t,
        "appearance-theme-picker",
        &scheme_labels,
        scheme_idx,
        |s: &mut AppState, idx, tx| {
            let next = match idx {
                1 => ColorScheme::Light,
                2 => ColorScheme::Dark,
                _ => ColorScheme::System,
            };
            s.nav.appearance = next;
            s.nav.dark_override = None;
            tx.set_color_scheme(next);
            persist_appearance(s);
            s.push_toast("外观主题已立即应用", false);
        },
    );

    let density_labels = ["舒适", "紧凑"];
    let density_idx = match s.nav.density {
        DensityMode::Comfortable => 0,
        DensityMode::Compact => 1,
    };
    let density_picker = theme::segmented_tabs(
        t,
        "appearance-density-picker",
        &density_labels,
        density_idx,
        |s: &mut AppState, idx, _| {
            s.nav.density = if idx == 1 {
                DensityMode::Compact
            } else {
                DensityMode::Comfortable
            };
            persist_appearance(s);
        },
    );

    col()
        .w_full()
        .gap(t.s4())
        .child(
            theme::card(t)
                .w_full()
                .child(text("界面主题与布局").font(t.section_title()).color(t.text))
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .py(6.0).flex_wrap().gap(t.s2())
                        .child(
                            col()
                                .grow(1.0).min_w(146.0)
                                .gap(2.0)
                                .child(text("配色方案").font(t.body_medium()).color(t.text))
                                .child(text("支持浅色、深色或跟随系统自动切换").font(t.caption()).color(t.text_muted).wrap()),
                        )
                        .child(scheme_picker),
                )
                .child(theme::divider(t))
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .py(6.0).flex_wrap().gap(t.s2())
                        .child(
                            col()
                                .grow(1.0).min_w(146.0)
                                .gap(2.0)
                                .child(text("信息密度").font(t.body_medium()).color(t.text))
                                .child(text("紧凑模式适合高分辨率屏幕与大量笔记浏览").font(t.caption()).color(t.text_muted).wrap()),
                        )
                        .child(density_picker),
                )
                .child(theme::divider(t))
                .child(theme::toggle_row(
                    t,
                    "appearance-reduce-motion",
                    "减少动画",
                    "关闭侧边栏与过渡动效，仅保留瞬时状态切换",
                    s.nav.reduce_motion,
                    |s: &mut AppState, tx| {
                        s.nav.reduce_motion = !s.nav.reduce_motion;
                        tx.instant();
                        persist_appearance(s);
                    },
                ))
                .child(theme::divider(t))
                .child(theme::toggle_row(
                    t,
                    "appearance-sidebar-collapse",
                    "折叠左侧边栏",
                    "仅保留图标与状态指示灯。窄窗口自动使用图标导航。",
                    s.nav.sidebar_collapsed,
                    |s: &mut AppState, tx| {
                        s.toggle_sidebar();
                        if s.nav.reduce_motion {
                            tx.instant();
                        } else {
                            tx.motion_curve(theme::sidebar_anim(s.nav.reduce_motion));
                        }
                    },
                )),
        )
        .child(shortcut_settings(s, t))
        .child(theme::card(t).w_full()
            .child(text("液态玻璃").font(t.section_title()).color(t.text))
            .child(glass_picker)
            .child(text(t.glass.description()).font(t.caption()).color(t.text_secondary).wrap())
            .child(theme::divider(t))
            .child(theme::toggle_row(
                t, "appearance-reduce-transparency", "减少透明度",
                "使用实色表面。系统减少透明度或高对比度设置始终优先。",
                s.nav.reduce_transparency,
                |s: &mut AppState, tx| {
                    s.nav.reduce_transparency = !s.nav.reduce_transparency;
                    tx.instant();
                    persist_appearance(s);
                },
            )))
        .child(
            col().gap(t.s2())
                .w_full()
                .child(text("字体与显示").font(t.section_title()).color(t.text))
                .child(theme::kv_row(t, "界面字体", crate::theme::SANS_FAMILIES, true))
                .child(theme::kv_row(t, "等宽字体", crate::theme::MONO_FAMILIES, true))
                .child(theme::kv_row(
                    t,
                    "图形渲染",
                    "GPU 硬件加速（无可用显卡时自动回退 CPU 软件渲染）",
                    false,
                )),
        )
}

fn shortcut_settings(s: &AppState, t: Tokens) -> El {
    let mut panel = col().key("shortcut-management").w_full().gap(t.s2())
        .child(row().w_full().items_center().gap(8.0)
            .child(text("快捷键").font(t.section_title()).color(t.text).grow(1.0))
            .child(theme::action_btn(t, "shortcuts-toggle",
                if s.shortcuts.expanded { "收起" } else { "管理" }, false, false,
                |s: &mut AppState, _| s.shortcuts.expanded = !s.shortcuts.expanded)))
        .child(text(format!("窗口内生效 · 命令面板 {} · Esc 关闭弹窗或菜单",
            s.shortcuts.display(Shortcut::Palette))).font(t.caption()).color(t.text_secondary).wrap());
    if s.shortcuts.expanded {
        for action in Shortcut::ALL {
            let binding = s.shortcuts.display(action);
            panel = panel.child(row().w_full().items_center().gap(t.s2())
                .child(text(action.label()).font(t.body()).color(t.text).grow(1.0))
                .child(text(&binding).font(t.mono()).color(t.text_secondary))
                .child(theme::action_btn(t, &format!("shortcut-edit-{}", action.id()),
                    "修改", false, false, move |s: &mut AppState, _| {
                        s.shortcuts.error = None;
                        s.shortcuts.recording = Some(action);
                    }))
                .child(theme::action_btn(t, &format!("shortcut-disable-{}", action.id()),
                    "停用", false, s.shortcuts.disabled(action), move |s: &mut AppState, _| {
                        s.shortcuts.bind(action, String::new());
                        s.persist_appearance();
                    })));
        }
        panel = panel.child(row().w_full().justify_end()
            .child(theme::action_btn(t, "shortcuts-reset", "恢复默认快捷键", false,
                s.shortcuts.overrides.is_empty(), |s: &mut AppState, _| {
                    s.shortcuts.overrides.clear();
                    s.persist_appearance();
                })));
    }
    panel
}

pub(crate) fn record_shortcut(s: &AppState, action: Shortcut, t: Tokens, width: f32) -> El {
    let mut dialog = crate::glass::dialog(theme::card(t), t).key("shortcut-recorder").role("dialog")
        .pin(Some((width - 400.0) * 0.5), Some(130.0), None, None).w(400.0)
        .modal(true, |s: &mut AppState| s.shortcuts.recording = None)
        .child(text(format!("修改「{}」快捷键", action.label())).font(t.section_title()).color(t.text))
        .child(text("按 Ctrl 或 ⌘ 加字母或逗号，可同时按 Shift。保留复制、粘贴等编辑快捷键。")
            .font(t.body()).color(t.text_secondary).wrap());
    if let Some(error) = &s.shortcuts.error {
        dialog = dialog.child(text(error).font(t.caption()).color(t.err).wrap());
    }
    dialog.child(theme::action_btn(t, "shortcut-cancel", "取消录入 (Esc)", false, false,
        |s: &mut AppState, _| s.shortcuts.recording = None))
}
