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
    let md_view = rune_kit::Markdown::new(super::strip_leading_h1(&res.distillation.markdown, &res.distillation.title))
        .scroll_wide(true).wrap_anywhere(true)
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

    let mut meta = row().w_full().gap(t.s2()).items_center().flex_wrap()
        .child(theme::pill(t, theme::note_style_label(&s.task.last_result_style), t.accent_text, t.accent_soft));
    let source = s.task.last_result_source.trim();
    if !source.is_empty() && source != res.saved_path {
        meta = meta.child(text(source).font(t.caption()).color(t.text_secondary)
            .min_w(0.0).grow(1.0).truncate().help(source));
    }
    let mut attachments = row().w_full().gap(t.s2()).items_center().flex_wrap();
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
        attachments = attachments.child(theme::icon_label_btn(
            t,
            "result-tts-btn",
            &crate::icons::VOLUME,
            "朗读摘要",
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
        attachments = attachments.child(theme::icon_label_btn(
            t,
            "result-image-btn",
            &crate::icons::IMAGE,
            "生成配图",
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

    let panel_width = theme::PROSE_WIDTH + 2.0 * t.s5();
    let mut content = col().w_full().max_w(panel_width).padding(t.s5())
        .gap(t.s2()).fill(t.bg_card).border(t.hair, t.border).radius(t.r_lg())
        .child(theme::article_title(t, &res.distillation.title))
        .child(meta);
    if !res.saved_path.is_empty() {
        let path = super::settings::resource_widgets::middle_ellipsis(&res.saved_path, 54);
        content = content.child(text(format!("保存于  {path}")).font(t.mono())
            .color(t.text_muted).help(&res.saved_path).truncate().selectable(true));
    }
    if s.library.capability_busy {
        attachments = attachments.child(text("正在生成附件…").font(t.caption()).color(t.text_secondary));
    }
    for (key, label, path) in [
        ("result-open-tts", "打开音频", &s.library.last_tts_path),
        ("result-open-image", "打开配图", &s.library.last_image_path),
    ] {
        if let Some(path) = path {
            let p = path.clone();
            attachments = attachments.child(theme::action_btn(t, key, label, false, false,
                move |s: &mut AppState, tx| {
                    if let Err(e) = tx.open_path(&p) {
                        s.push_toast(format!("无法打开附件：{e}"), true);
                    }
                }).help(path));
        }
    }
    if tts_ready || image_ready || s.library.capability_busy
        || s.library.last_tts_path.is_some() || s.library.last_image_path.is_some() {
        content = content.child(attachments);
    }
    content = content.child(col().w_full().pt(t.s2()).child(md_view));

    let src_path = res.saved_path.clone();
    let title_clone = res.distillation.title.clone();
    let md_clone = res.distillation.markdown.clone();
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
                .max_w(panel_width)
                .gap(t.s3())
                .child(
                    row().w_full().gap(6.0).flex_wrap().items_center()
                    .child(theme::icon_label_btn(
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
                    .child(theme::icon_label_btn(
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
                    .child(theme::icon_label_btn(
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
                        "按偏好导出",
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
                        false,
                        false,
                        |s: &mut AppState, _| s.nav.route = Route::Create,
                    )),
                )
                .child(content),
        )
}
