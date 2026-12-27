//! Result view rendering finished Markdown note via `rune_kit::Markdown`
//! with clickable external links, clipboard copy, TTS/Image capability triggers,
//! export, and Save As.

use rune::{El, FileDialogOptions, ScrollSpec, col, row, text};

use crate::state::{AppState, Route};
use crate::theme::{self, Tokens};
use crate::views::open_external_url;

pub fn view(s: &AppState, t: Tokens) -> El {
    let Some(res) = &s.task.last_result else {
        return col()
            .key("view-result-empty")
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(text("尚无完成的提炼结果").font(t.section_title()).color(t.text_muted))
            .child(theme::action_btn(
                t,
                "result-go-create",
                "新建提炼",
                true,
                false,
                |s: &mut AppState, _| s.nav.route = Route::Create,
            ));
    };

    let md_style = theme::notion_markdown_style(t);
    let md_view = rune_kit::Markdown::new(&res.distillation.markdown)
        .key("result-markdown")
        .selectable(true)
        .on_link_tx(|s: &mut AppState, url, tx| open_external_url(s, url, tx))
        .render(&md_style);

    let tts_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.tts.enabled && c.tts.configured && c.tts.credential_ready)
        .unwrap_or(false);
    let image_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.image.enabled && c.image.configured && c.image.credential_ready)
        .unwrap_or(false);

    let mut meta = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(theme::pill(
            t,
            theme::note_style_label(&s.task.last_result_style),
            t.accent,
            t.accent_soft,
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

    let tts_text = format!(
        "{}\n{}",
        res.distillation.title, res.distillation.core_conclusion
    );
    let img_prompt = format!(
        "简洁现代的视频知识笔记封面图，主题：{}",
        res.distillation.title
    );
    let md_for_copy = res.distillation.markdown.clone();

    if tts_ready {
        meta = meta.child(theme::icon_label_btn(
            t,
            "result-tts-btn",
            &crate::icons::VOLUME,
            if s.library.capability_busy { "生成中…" } else { "朗读摘要" },
            false,
            s.library.capability_busy,
            move |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    s.library.capability_busy = true;
                    d.synthesize_speech(tts_text.clone());
                }
            },
        ));
    }
    if image_ready {
        meta = meta.child(theme::icon_label_btn(
            t,
            "result-image-btn",
            &crate::icons::IMAGE,
            if s.library.capability_busy { "生成中…" } else { "生成配图" },
            false,
            s.library.capability_busy,
            move |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    s.library.capability_busy = true;
                    d.generate_note_image(img_prompt.clone());
                }
            },
        ));
    }

    let mut content = col()
        .w_full()
        .max_w(780.0)
        .padding(t.s5())
        .gap(t.s4())
        .fill(t.bg_card)
        .border(t.hair, t.border)
        .radius(t.r_lg())
        .child(meta);

    if let Some(tts_path) = &s.library.last_tts_path {
        let p = tts_path.clone();
        content = content.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(t.r_md())
                .fill(t.ok_soft)
                .border(t.hair, t.ok.alpha(0.35))
                .items_center()
                .gap(8.0)
                .child(text(format!("已生成朗读音频：{tts_path}")).font(t.mono()).color(t.ok).grow(1.0).truncate())
                .child(theme::action_btn(
                    t,
                    "result-open-tts",
                    "打开文件",
                    false,
                    false,
                    move |s: &mut AppState, tx: &mut rune::Tx| {
                        if let Err(e) = tx.open_path(&p) {
                            s.push_toast(format!("无法打开音频：{e}"), true);
                        }
                    },
                )),
        );
    }

    if let Some(img_path) = &s.library.last_image_path {
        let p = img_path.clone();
        content = content.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(t.r_md())
                .fill(t.info_soft)
                .border(t.hair, t.info.alpha(0.35))
                .items_center()
                .gap(8.0)
                .child(text(format!("已生成封面图片：{img_path}")).font(t.mono()).color(t.info).grow(1.0).truncate())
                .child(theme::action_btn(
                    t,
                    "result-open-image",
                    "打开图片",
                    false,
                    false,
                    move |s: &mut AppState, tx: &mut rune::Tx| {
                        if let Err(e) = tx.open_path(&p) {
                            s.push_toast(format!("无法打开图片：{e}"), true);
                        }
                    },
                )),
        );
    }

    content = content
        .child(theme::divider(t))
        .child(col().w_full().py(t.s2()).child(md_view));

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
        .items_center()
        .gap(t.s4())
        .child(
            col()
                .w_full()
                .max_w(780.0)
                .gap(t.s4())
                .child(theme::page_header(
                    t,
                    &res.distillation.title,
                    subtitle,
                    Some(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(theme::icon_btn(
                                t,
                                "result-copy-md",
                                &crate::icons::COPY,
                                "复制正文",
                                false,
                                false,
                                move |s: &mut AppState, tx: &mut rune::Tx| {
                                    tx.copy(md_for_copy.clone());
                                    s.push_toast("已复制 Markdown 正文到剪贴板", false);
                                },
                            ))
                            .child(theme::icon_btn(
                                t,
                                "result-ask-qa",
                                &crate::icons::MESSAGE_SQUARE,
                                "同篇问答",
                                false,
                                false,
                                |s: &mut AppState, _| {
                                    if let (Some(id), Some(d)) =
                                        (s.active_note_chat_target(), s.dispatcher())
                            {
                                d.load_history_conversation(id);
                            }
                            s.nav.route = Route::Qa;
                        },
                    ))
                    .child(theme::icon_btn(
                        t,
                        "result-save-as-btn",
                        &crate::icons::DOWNLOAD,
                        "另存为 Markdown",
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
                    .child(theme::icon_label_btn(
                        t,
                        "result-export-btn",
                        &crate::icons::FOLDER,
                        "导出",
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
                    .child(theme::icon_label_btn(
                        t,
                        "result-new-btn",
                        &crate::icons::PLUS,
                        "新建",
                        true,
                        false,
                        |s: &mut AppState, _| s.nav.route = Route::Create,
                    )),
                    ),
                ))
                .child(content),
        )
}
