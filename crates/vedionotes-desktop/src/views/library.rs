//! Library split-view workspace with FTS5 search, virtualized list (`El::virtual_rows`),
//! Markdown reader, inline rename, export, 2-step delete confirm, and Q&A navigation.

use rune::{El, FileDialogOptions, GrowthSpec, ScrollSpec, col, row, text};

use crate::state::{AppState, Route};
use crate::theme::{self, Tokens};

pub fn filtered_library_ids(s: &AppState) -> Vec<i64> {
    let query_text = s.library.search_input.text.trim().to_lowercase();
    let fav_only = s.library.favorite_only;
    s.library
        .entries
        .iter()
        .filter(|e| {
            if fav_only && !e.favorite {
                return false;
            }
            if query_text.is_empty() {
                return true;
            }
            e.title.to_lowercase().contains(&query_text)
                || e.source.to_lowercase().contains(&query_text)
                || e.tags.iter().any(|tg| tg.to_lowercase().contains(&query_text))
        })
        .map(|e| e.id)
        .collect()
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let fav_only = s.library.favorite_only;
    let filtered_ids = filtered_library_ids(s);

    let count = filtered_ids.len();
    let search_box = rune::col()
        .key("library-search-box")
        .w_full()
        .child(
            rune_kit::TextInput::new(&s.library.search_input)
                .width(None)
                .placeholder("搜索标题、来源或标签…")
                .on_edit(|s: &mut AppState| &mut s.library.search_input)
                .on_submit(|s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.refresh_library(
                            s.library.search_input.text.clone(),
                            s.library.favorite_only,
                        );
                    }
                })
                .build(t.kit),
        );

    let list_col = if count == 0 {
        col()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .padding(t.s4())
            .child(text("无匹配笔记").font(t.caption()).color(t.text_muted))
    } else {
        col()
            .key("library-scroll")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key("library-virtual-list")
                    .w_full()
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        64.0,
                        move |st: &AppState, idx| {
                            let id = filtered_library_ids(st).get(idx).copied().unwrap_or(0);
                            format!("lib-row-{id}").into()
                        },
                        move |st: &AppState, idx| {
                            let ids = filtered_library_ids(st);
                            let Some(&id) = ids.get(idx) else {
                                return col().h(64.0);
                            };
                            let Some(entry) = st.library.entries.iter().find(|e| e.id == id) else {
                                return col().h(64.0);
                            };
                            let active = st.library.selected_id == Some(id);
                            col()
                                .key(format!("lib-item-{id}"))
                                .role("button")
                                .label(&entry.title)
                                .w_full()
                                .h(64.0)
                                .px(12.0)
                                .py(8.0)
                                .justify_center()
                                .gap(4.0)
                                .fill(if active { t.accent_soft } else { t.bg_sidebar })
                                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                                .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                                .focusable(true)
                                .on_press(move |s: &mut AppState| {
                                    s.library.selected_id = Some(id);
                                    s.library.pending_delete_id = None;
                                    s.library.renaming = false;
                                    if let Some(d) = s.dispatcher() {
                                        s.library.selected_loading = true;
                                        s.library.selected_markdown = None;
                                        d.load_history_markdown(id);
                                        d.load_history_conversation(id);
                                    }
                                })
                                .child(
                                    row()
                                        .w_full()
                                        .items_center()
                                        .gap(6.0)
                                        .child(theme::status_dot(
                                            if entry.favorite { t.warn } else { t.accent.alpha(0.6) },
                                            6.0,
                                        ))
                                        .child(
                                            text(&entry.title)
                                                .font(t.body_medium())
                                                .color(if active { t.accent } else { t.text })
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .truncate(),
                                        ),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .items_center()
                                        .gap(6.0)
                                        .child(
                                            text(&entry.created_at)
                                                .font(t.caption())
                                                .color(t.text_muted)
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .truncate(),
                                        )
                                        .child(theme::pill(
                                            t,
                                            entry.note_style.as_str(),
                                            t.text_secondary,
                                            t.bg_elevated,
                                        )),
                                )
                        },
                    ),
            )
    };

    let left_pane = col()
        .key("library-list-pane")
        .w(284.0)
        .h_full()
        .min_h(0.0)
        .fill(t.bg_sidebar)
        .border_sides([0.0, t.hair, 0.0, 0.0], t.border_subtle)
        .child(
            col()
                .w_full()
                .padding(t.s3())
                .gap(8.0)
                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text(format!("笔记库 ({count})")).font(t.section_title()).color(t.text).grow(1.0))
                        .child(theme::action_btn(
                            t,
                            "library-fav-filter",
                            if fav_only { "仅收藏" } else { "全部" },
                            fav_only,
                            false,
                            |s: &mut AppState, _| {
                                s.library.favorite_only = !s.library.favorite_only;
                                if let Some(d) = s.dispatcher() {
                                    d.refresh_library(
                                        s.library.search_input.text.clone(),
                                        s.library.favorite_only,
                                    );
                                }
                            },
                        )),
                )
                .child(search_box),
        )
        .child(list_col);

    let reader_pane = build_reader(s, t);

    row()
        .key("view-library")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(left_pane)
        .child(reader_pane)
}

fn build_reader(s: &AppState, t: Tokens) -> El {
    let Some(entry) = s.selected_library_entry() else {
        return col()
            .grow(1.0)
            .h_full()
            .center()
            .gap(10.0)
            .child(text("从左侧选择一篇笔记以阅读").font(t.section_title()).color(t.text_muted))
            .child(theme::action_btn(
                t,
                "library-empty-create",
                "+ 新建提炼",
                true,
                false,
                |s: &mut AppState, _| s.nav.route = Route::Create,
            ));
    };

    let id = entry.id;
    let rev = entry.revision;
    let current_fav = entry.favorite;
    let title_for_rename = entry.title.clone();
    let title_for_export = entry.title.clone();
    let md_path = entry.markdown_path.to_string_lossy().into_owned();
    let is_confirming_delete = s.library.pending_delete_id == Some(id);
    let md_src = s
        .library
        .selected_markdown
        .as_deref()
        .unwrap_or(if s.library.selected_loading {
            "正在读取笔记 Markdown 文件…"
        } else {
            "# 暂无正文内容\n\n若该记录为离线元数据，请检查导出目录中的 Markdown 文件。"
        });
    let md_for_export = md_src.to_string();

    let md = rune_kit::Markdown::new(md_src)
        .key(format!("library-md-{id}"))
        .selectable(true)
        .on_link(|s: &mut AppState, url| s.push_toast(format!("打开链接：{url}"), false))
        .build(t.kit);

    let title_block = if s.library.renaming {
        let input = rune_kit::TextInput::new(&s.library.rename_input)
            .width(None)
            .placeholder("输入新标题…")
            .on_edit(|s: &mut AppState| &mut s.library.rename_input)
            .build(t.kit);
        row()
            .grow(1.0)
            .min_w(0.0)
            .gap(6.0)
            .items_center()
            .child(col().grow(1.0).min_w(0.0).child(input))
            .child(theme::action_btn(t, "lib-rename-save", "保存", true, false, move |s: &mut AppState, _| {
                let new_title = s.library.rename_input.text.trim().to_string();
                if new_title.is_empty() {
                    return;
                }
                if let Some(d) = s.dispatcher() {
                    d.rename_note(id, new_title, rev);
                } else {
                    if let Some(e) = s.library.entries.iter_mut().find(|e| e.id == id) {
                        e.title = new_title;
                        e.revision += 1;
                    }
                    s.library.renaming = false;
                    s.push_toast("已重命名笔记", false);
                }
            }))
            .child(theme::action_btn(t, "lib-rename-cancel", "取消", false, false, |s: &mut AppState, _| {
                s.library.renaming = false;
            }))
    } else {
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(text(&entry.title).font(t.page_title()).color(t.text).truncate())
            .child(
                text(format!("{} · {} · {}", entry.source, entry.note_style.as_str(), entry.created_at))
                    .font(t.caption())
                    .color(t.text_muted)
                    .truncate(),
            )
    };

    let header = row()
        .w_full()
        .px(t.s5())
        .py(t.s3())
        .items_center()
        .gap(6.0)
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .child(title_block)
        .child(theme::action_btn(
            t,
            "lib-rename-btn",
            "重命名",
            false,
            s.library.renaming,
            move |s: &mut AppState, _| {
                s.library.rename_input.replace_text(&title_for_rename);
                s.library.renaming = true;
            },
        ))
        .child(theme::action_btn(
            t,
            "lib-fav-btn",
            if current_fav { "已收藏" } else { "收藏" },
            current_fav,
            false,
            move |s: &mut AppState, _| {
                let next = !current_fav;
                if let Some(e) = s.library.entries.iter_mut().find(|e| e.id == id) {
                    e.favorite = next;
                }
                if let Some(d) = s.dispatcher() {
                    d.set_note_favorite(id, next);
                }
            },
        ))
        .child(theme::action_btn(
            t,
            "lib-export-btn",
            "导出",
            false,
            false,
            move |s: &mut AppState, tx: &mut rune::Tx| {
                if let Some(d) = s.dispatcher() {
                    let src = md_path.clone();
                    let title = title_for_export.clone();
                    let md_body = md_for_export.clone();
                    if std::path::Path::new(&src).is_file() {
                        let opts = FileDialogOptions {
                            title: "导出笔记副本".into(),
                            file_name: Some(format!("{title}.md")),
                            ..Default::default()
                        }
                        .filter("Markdown", &["md"]);
                        tx.save_file(opts, move |s: &mut AppState, res, _| {
                            if let Ok(Some(dst)) = res {
                                if let Some(d) = s.dispatcher() {
                                    d.copy_result_file(src, dst.to_string_lossy().into_owned());
                                }
                            }
                        });
                    } else {
                        d.export_note(title, md_body, s.settings.export_format);
                    }
                } else {
                    s.push_toast("演示模式下已模拟导出", false);
                }
            },
        ))
        .child(theme::action_btn(
            t,
            "lib-chat-toggle",
            "问答",
            s.library.drawer_chat_open,
            false,
            move |s: &mut AppState, _| {
                s.qa.note_id = Some(id);
                if let Some(d) = s.dispatcher() {
                    d.load_history_conversation(id);
                }
                s.nav.route = Route::Qa;
            },
        ))
        .child(if is_confirming_delete {
            theme::danger_btn(t, "lib-del-confirm", "确认删除", move |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.delete_history(id);
                } else {
                    s.library.entries.retain(|e| e.id != id);
                    s.library.pending_delete_id = None;
                    s.library.selected_id = s.library.entries.first().map(|e| e.id);
                    s.push_toast("已删除笔记", false);
                }
            })
        } else {
            theme::action_btn(t, "lib-del-btn", "删除", false, false, move |s: &mut AppState, _| {
                s.library.pending_delete_id = Some(id);
            })
        });

    col()
        .key("library-reader-pane")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .padding(t.s5())
                .gap(t.s4())
                .child(theme::card(t).w_full().padding(t.s5()).child(md)),
        )
}
