//! Appearance settings: Theme (System/Light/Dark), compact density, reduced motion, sidebar collapse.

use rune::{ColorScheme, El, col, row, text};

use crate::state::AppState;
use crate::theme::{self, DensityMode, Tokens};

fn persist_appearance(s: &AppState) {
    s.persist_appearance();
}

pub fn view(s: &AppState, t: Tokens) -> El {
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
                    "快捷键 Ctrl+B · 仅保留图标与状态指示灯，释放更多阅读空间",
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
                ))
                .child(theme::kv_row(
                    t,
                    "快捷键",
                    "Ctrl+B 切换侧边栏 · Ctrl+, 打开设置 · Esc 关闭弹窗/菜单",
                    false,
                )),
        )
}
