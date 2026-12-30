//! About settings tab: runtime versions, component health, directories,
//! manual update check, and release page launcher.

use rune::{El, col, row, text};

use crate::state::AppState;
use crate::theme::{self, Tokens};
use crate::views::open_external_url;

pub fn view(s: &AppState, t: Tokens) -> El {
    let about = s.settings.about.as_ref();
    let app_ver = about
        .map(|a| a.app_version.as_str())
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    let rust_ver = about
        .map(|a| a.rust_version.as_str())
        .unwrap_or(option_env!("VIDEO_DISTILLER_RUST_VERSION").unwrap_or("rustc"));
    let data_dir = about.map(|a| a.app_data_dir.as_str()).unwrap_or("-");
    let export_dir = about.map(|a| a.export_dir.as_str()).unwrap_or("-");
    let log_dir = about.map(|a| a.log_dir.as_str()).unwrap_or("-");

    let (update_msg, release_url) = if s.settings.checking_update {
        ("正在检查 GitHub Releases…".to_string(), None)
    } else if let Some(err) = &s.settings.update_error {
        (err.clone(), None)
    } else if let Some(info) = &s.settings.update_info {
        if info.has_update {
            (
                format!(
                    "发现新版本 {}（当前 {}），可前往 Releases 下载",
                    info.latest_version.as_deref().unwrap_or("latest"),
                    info.current_version
                ),
                info.release_url.clone(),
            )
        } else {
            (format!("当前已是最新版本（{}）", info.current_version), None)
        }
    } else {
        ("点击检查更新以查询 GitHub Releases".to_string(), None)
    };

    let mut comp_card = theme::card(t)
        .w_full()
        .child(text("核心组件状态").font(t.section_title()).color(t.text));
    if let Some(a) = about {
        for c in &a.components {
            let status_label = match c.status.as_str() {
                "ready" => "就绪",
                "model_required" => "需下载模型",
                "not_installed" => "未安装",
                "missing" => "缺失",
                other => other,
            };
            let is_ready = c.status == "ready";
            comp_card = comp_card.child(
                row()
                    .w_full()
                    .py(4.0)
                    .items_center()
                    .gap(8.0)
                    .flex_wrap()
                    .child(text(&c.name).font(t.body_medium()).color(t.text).w(120.0))
                    .child(text(&c.version).font(t.mono()).color(t.text_secondary).grow(1.0))
                    .child(text(&c.license).font(t.caption()).color(t.text_secondary).wrap())
                    .child(theme::pill(
                        t,
                        status_label,
                        if is_ready { t.ok } else { t.warn },
                        if is_ready { t.ok_soft } else { t.warn_soft },
                    )),
            );
        }
    } else {
        comp_card = comp_card
            .child(theme::kv_row(t, "UI 框架", "Rune (pinned rev 5a46d97f) · MIT", true))
            .child(theme::kv_row(t, "组件库", "rune-kit + rune-theme-opencode · MIT", true))
            .child(theme::kv_row(t, "本地推理", "whisper.cpp / SenseVoice (可选下载)", false));
    }

    let mut update_btns = row().gap(8.0);
    if let Some(url) = release_url {
        update_btns = update_btns.child(theme::action_btn(
            t,
            "about-open-release",
            "打开下载页",
            false,
            false,
            move |s: &mut AppState, tx: &mut rune::Tx| {
                open_external_url(s, &url, tx);
            },
        ));
    }
    update_btns = update_btns.child(theme::action_btn(
        t,
        "about-check-update",
        if s.settings.checking_update {
            "检查中…"
        } else {
            "检查更新"
        },
        true,
        s.settings.checking_update,
        |s: &mut AppState, _| {
            s.settings.checking_update = true;
            if let Some(d) = s.dispatcher() {
                d.check_for_update();
            } else {
                s.push_toast("正在检查 GitHub 最新版本", false);
            }
        },
    ));

    col()
        .w_full()
        .gap(t.s4())
        .child(
            theme::card(t)
                .w_full()
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0).flex_wrap()
                        .child(
                            col()
                                .grow(1.0).min_w(160.0)
                                .gap(2.0)
                                .child(
                                    text(format!("VedioNotes v{app_ver}"))
                                        .font(t.section_title())
                                        .color(t.text),
                                )
                                .child(
                                    text("原生 Rust + Rune 桌面应用")
                                        .font(t.caption())
                                        .color(t.text_muted).wrap(),
                                ),
                        )
                        .child(update_btns),
                )
                .child(theme::divider(t))
                .child(theme::kv_row(t, "Rust 编译器", rust_ver, true))
                .child(theme::kv_row(t, "更新状态", &update_msg, false))
                .child(theme::kv_row(t, "数据目录", data_dir, true))
                .child(theme::kv_row(t, "导出目录", export_dir, true))
                .child(theme::kv_row(t, "日志目录", log_dir, true))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .flex_wrap()
                        .child(theme::action_btn(
                            t,
                            "about-open-data",
                            "打开数据目录",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.open_dir("app_data");
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "about-open-export",
                            "打开导出目录",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.open_dir("export");
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "about-open-log",
                            "打开日志目录",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.open_dir("log");
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "about-open-docs",
                            "打开使用文档",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.open_dir("docs");
                                }
                            },
                        )),
                ),
        )
        .child(comp_card)
}
