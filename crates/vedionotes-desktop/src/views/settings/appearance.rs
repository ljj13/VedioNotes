//! Appearance settings: Theme (System/Light/Dark), compact density, reduced motion, sidebar collapse.

use rune::{ColorScheme, El, col, row, text};

use crate::state::AppState;
use crate::theme::{self, DensityMode, Tokens};

fn persist_appearance(s: &AppState) {
    if let Some(d) = s.dispatcher() {
        let dark_opt = match s.nav.appearance {
            ColorScheme::System => None,
            ColorScheme::Light => Some(false),
            ColorScheme::Dark => Some(true),
        };
        d.save_appearance(dark_opt, s.nav.density, s.nav.reduce_motion);
    }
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
                        .py(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text("配色方案").font(t.body_medium()).color(t.text))
                                .child(text("基于 OpenCode / Zed / Linear 设计语言，即时切换无闪烁").font(t.caption()).color(t.text_muted)),
                        )
                        .child(scheme_picker),
                )
                .child(theme::divider(t))
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .py(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(text("信息密度").font(t.body_medium()).color(t.text))
                                .child(text("紧凑模式适合高分辨率屏幕与大量笔记浏览").font(t.caption()).color(t.text_muted)),
                        )
                        .child(density_picker),
                )
                .child(theme::divider(t))
                .child(theme::toggle_row(
                    t,
                    "appearance-reduce-motion",
                    "减少动画",
                    "关闭弹簧位移与过渡动效，仅保留瞬时状态切换",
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
                    "仅显示图标导航与状态指示灯，释放更多正文阅读空间",
                    s.nav.sidebar_collapsed,
                    |s: &mut AppState, _| {
                        s.nav.sidebar_collapsed = !s.nav.sidebar_collapsed;
                    },
                )),
        )
        .child(
            theme::card(t)
                .w_full()
                .child(text("字体与渲染引擎").font(t.section_title()).color(t.text))
                .child(theme::kv_row(t, "界面字体", crate::theme::SANS_FAMILIES, true))
                .child(theme::kv_row(t, "等宽字体", crate::theme::MONO_FAMILIES, true))
                .child(theme::kv_row(
                    t,
                    "渲染管线",
                    "Rune Native (GPU 加速，无 Vulkan 自动回退 CpuPainter)",
                    false,
                ))
                .child(theme::kv_row(
                    t,
                    "中文输入法",
                    "Windows IMM32 / Linux Wayland text-input-v3 / macOS NSTextInputClient",
                    false,
                )),
        )
}
