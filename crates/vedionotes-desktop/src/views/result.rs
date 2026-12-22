//! Result view rendering finished Markdown note via `rune_kit::Markdown`
//! with syntax highlighting, GFM tables, selectable copy, export, and Save As.

use rune::{El, FileDialogOptions, ScrollSpec, col, row, text};

use crate::state::{AppState, Route};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let Some(res) = &s.task.last_result else {
        return col()
            .key("view-result-empty")
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(text("尚无完成的提炼结果").font(t.section_title()).color(t.text_muted))
            .child(theme::action_btn(t, "result-go-create", "新建提炼", true, false, |s: &mut AppState, _| {
                s.nav.route = Route::Create;
            }));
    };

    let md_view = rune_kit::Markdown::new(&res.distillation.markdown)
        .key("result-markdown")
        .selectable(true)
        .on_link(|s: &mut AppState, url| {
            s.push_toast(format!("链接：{url}"), false);
        })
        .build(t.kit);

    let meta = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(theme::pill(
            t,
            &s.task.last_result_style,
            t.accent,
            t.accent_soft,
        ))
        .child(theme::pill(
            t,
            &s.task.last_result_template,
            t.text_secondary,
            t.bg_active,
        ))
        .child(
            text(&res.saved_path)
                .font(t.mono())
                .color(t.text_muted)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .selectable(true),
        );

    let content = col()
        .w_full()
        .gap(t.s4())
        .child(meta)
        .child(theme::card(t).w_full().padding(t.s5()).child(md_view));

    let src_path = res.saved_path.clone();
    let title_clone = res.distillation.title.clone();
    let md_clone = res.distillation.markdown.clone();
    let subtitle = if s.task.last_result_source.is_empty() {
        res.saved_path.as_str()
    } else {
        s.task.last_result_source.as_str()
    };

    col()
        .key("view-result")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s6())
        .gap(t.s4())
        .child(theme::page_header(
            t,
            &res.distillation.title,
            subtitle,
            Some(
                row()
                    .gap(8.0)
                    .child(theme::action_btn(
                        t,
                        "result-ask-qa",
                        "同篇问答",
                        false,
                        false,
                        |s: &mut AppState, _| {
                            if let (Some(id), Some(d)) = (s.active_note_chat_target(), s.dispatcher()) {
                                d.load_history_conversation(id);
                            }
                            s.nav.route = Route::Qa;
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        "result-save-as-btn",
                        "另存为",
                        false,
                        false,
                        move |s: &mut AppState, tx: &mut rune::Tx| {
                            let src = src_path.clone();
                            let opts = FileDialogOptions {
                                title: "另存 Markdown 笔记".into(),
                                file_name: Some("note.md".into()),
                                ..Default::default()
                            }
                            .filter("Markdown", &["md"]);
                            if s.dispatcher().is_none() {
                                s.push_toast("演示模式下跳过文件对话框保存", false);
                                return;
                            }
                            tx.save_file(opts, move |s: &mut AppState, res, _| {
                                if let Ok(Some(dst)) = res {
                                    if let Some(d) = s.dispatcher() {
                                        d.copy_result_file(
                                            src,
                                            dst.to_string_lossy().into_owned(),
                                        );
                                    }
                                }
                            });
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        "result-export-btn",
                        "导出副本",
                        false,
                        false,
                        move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                d.export_note(
                                    title_clone.clone(),
                                    md_clone.clone(),
                                    s.settings.export_format,
                                );
                            } else {
                                s.push_toast("已触发 Markdown / HTML / 纯文本导出", false);
                            }
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        "result-new-btn",
                        "+ 新建",
                        true,
                        false,
                        |s: &mut AppState, _| s.nav.route = Route::Create,
                    )),
            ),
        ))
        .child(content)
}
