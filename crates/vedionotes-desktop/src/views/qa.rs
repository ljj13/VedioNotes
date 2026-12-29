//! Dedicated single-note AI Q&A workspace strictly scoped to the selected note,
//! plus explicit optional web search with clickable external results.

use rune::{El, ScrollSpec, col, row, text};

use crate::state::{AppState, Route};
use crate::theme::{self, ControlFeedback, Tokens};
use crate::views::open_external_url;

fn submit_question(s: &mut AppState) {
    let Some(target_id) = s.active_note_chat_target() else {
        s.push_toast("请先在笔记库中选择一篇笔记", true);
        return;
    };
    let q = s.qa.question_input.text.trim().to_string();
    if q.is_empty() || s.qa.asking {
        return;
    }
    if let Some(d) = s.dispatcher() {
        s.qa.asking = true;
        s.qa.error = None;
        s.qa.turns
            .push(vedionotes_core::history_store::NoteChatTurn::user(q.clone()));
        s.qa.question_input.clear();
        d.ask_note(target_id, q);
    } else {
        s.qa.turns
            .push(vedionotes_core::history_store::NoteChatTurn::user(q.clone()));
        s.qa.question_input.clear();
        s.push_toast(format!("已记录提问：{q}"), false);
    }
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let target_id = s.active_note_chat_target();
    let target_title = target_id
        .map(|id| s.current_note_title(id))
        .unwrap_or_else(|| "尚未选择笔记".into());
    let web_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.web_search.enabled && c.web_search.configured && c.web_search.credential_ready)
        .unwrap_or(false);

    let mut transcript = col().w_full().max_w(theme::PROSE_WIDTH)
        .gap(t.s3());

    if let Some(err) = &s.qa.error {
        transcript = transcript.child(
            row()
                .w_full()
                .padding(10.0)
                .radius(t.r_md())
                .fill(t.err_soft)
                .border(t.hair, t.err.alpha(0.45))
                .child(
                    text(format!("{} {}", err.message, err.recovery))
                        .font(t.caption())
                        .color(t.err)
                        .wrap(),
                ),
        );
    }

    if !s.qa.web_search_results.is_empty() {
        let mut ws_card = col().gap(t.s1())
            .w_full()
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(text(format!("联网参考 · {} 条", s.qa.web_search_results.len())).font(t.section_title()).color(t.info).grow(1.0))
                    .child(theme::action_btn(
                        t,
                        "qa-web-clear",
                        "清除结果",
                        false,
                        false,
                        |s: &mut AppState, _| s.qa.web_search_results.clear(),
                    )),
            );
        for (idx, item) in s.qa.web_search_results.iter().enumerate() {
            let url = item.url.clone();
            ws_card = ws_card.child(
                col()
                    .key(format!("qa-ws-{idx}"))
                    .role("button")
                    .label(&item.title)
                    .w_full()
                    .px(t.s2()).py(3.0).radius(t.r_sm()).help(&item.url)
                    .hover_fill(t.bg_hover)
                    .control_feedback(t)
                    .focusable(true)
                    .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                        open_external_url(s, &url, tx);
                    })
                    .gap(2.0)
                    .child(row().w_full().gap(t.s2()).items_center()
                        .child(text(&item.title).font(t.body_medium()).color(t.accent_text).grow(1.0).min_w(0.0).truncate())
                        .child(text(item.url.split('/').nth(2).unwrap_or(&item.url)).font(t.caption()).color(t.text_muted).max_w(158.0).truncate()))
                    .child(text(&item.snippet).font(t.caption()).color(t.text_secondary).truncate().help(&item.snippet)),
            );
        }
        transcript = transcript.child(ws_card);
    }

    if target_id.is_none() {
        transcript = transcript.child(text("请先在笔记库中选择一篇笔记。").font(t.body()).color(t.text_secondary));
    } else if s.qa.turns.is_empty() {
        transcript = transcript.child(text("回答仅基于当前笔记和转写内容。").font(t.body()).color(t.text_secondary))
            .child(text("例如，这篇笔记的主要结论有哪些依据？").font(t.body()).color(t.text));
    } else {
        let style = theme::notion_markdown_style(t).heading_margin(1, 12.0, 6.0).heading_margin(2, 10.0, 6.0);
        for (idx, turn) in s.qa.turns.iter().enumerate() {
            let is_user = turn.role == "user";
            let body = if is_user {
                text(&turn.content)
                    .font(t.body())
                    .color(t.text)
                    .wrap()
                    .selectable(true)
            } else {
                rune_kit::Markdown::new(&turn.content)
                    .scroll_wide(true).wrap_anywhere(true)
                    .key(format!("qa-md-{idx}"))
                    .selectable(true)
                    .on_link_tx(|s: &mut AppState, url, tx| open_external_url(s, url, tx))
                    .render(&style)
            };
            transcript = transcript.child(
                col()
                    .key(format!("qa-turn-{idx}"))
                    .w_full()
                    .padding(if is_user { t.s3() } else { 0.0 })
                    .radius(t.r_md())
                    .fill(if is_user { t.accent_soft } else { rune::Color::TRANSPARENT })
                    .gap(6.0)
                    .child(
                        text(if is_user { "你" } else { "AI 助手" })
                            .font(t.caption())
                            .color(t.text_secondary),
                    )
                    .child(body),
            );
        }
    }

    let composer = rune_kit::TextArea::new(&s.qa.question_input)
        .width(None)
        .placeholder("围绕当前笔记提问…")
        .auto_grow(2, 6)
        .max_height(160.0)
        .on_edit(|s: &mut AppState| &mut s.qa.question_input)
        .on_submit(|s: &mut AppState, _| submit_question(s))
        .build(t.kit);

    let bar = col()
        .w_full()
        .padding(t.s4())
        .gap(8.0)
        .fill(t.bg_sidebar)
        .border_sides([t.hair, 0.0, 0.0, 0.0], t.border_subtle)
        .child(composer)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(theme::pill(
                    t,
                    if web_ready {
                        "联网能力已就绪"
                    } else {
                        "联网搜索未配置"
                    },
                    if web_ready { t.info } else { t.text_muted },
                    if web_ready { t.info_soft } else { t.bg_elevated },
                ))
                .child(theme::action_btn(
                    t,
                    "qa-web-search-btn",
                    if s.qa.web_searching {
                        "检索中…"
                    } else {
                        "联网检索"
                    },
                    false,
                    !web_ready || s.qa.web_searching,
                    |s: &mut AppState, _| {
                        let q = s.qa.question_input.text.trim().to_string();
                        if q.is_empty() {
                            s.push_toast("请先输入需要检索的问题关键词", true);
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            s.qa.web_searching = true;
                            s.qa.web_search_enabled = true;
                            d.web_search(q);
                        }
                    },
                ))
                .child(rune::el().grow(1.0))
                .child(theme::action_btn(
                    t,
                    "qa-send-btn",
                    if s.qa.asking { "思考中…" } else { "发送提问" },
                    true,
                    s.qa.asking || target_id.is_none(),
                    |s: &mut AppState, _| submit_question(s),
                )),
        );

    col()
        .key("view-qa")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .px(t.s5())
                .py(t.s3())
                .items_center()
                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text("同篇笔记问答").font(t.page_title()).color(t.text))
                        .child(
                            text(format!("当前上下文：{target_title}"))
                                .font(t.caption())
                                .color(t.text_muted)
                                .truncate(),
                        ),
                )
                .child(theme::action_btn(
                    t,
                    "qa-select-note",
                    if target_id.is_some() { "切换笔记" } else { "去笔记库选择" },
                    false,
                    false,
                    |s: &mut AppState, _| s.nav.route = Route::Library,
                )),
        )
        .child(col().key("qa-transcript").grow(1.0).min_h(0.0).w_full()
            .scroll(ScrollSpec::default()).padding(t.s4()).items_center().child(transcript))
        .child(bar)
}
