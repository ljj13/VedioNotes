//! Library split-view workspace with FTS5/semantic search, sort & tag filter,
//! virtualized list (`El::virtual_rows`), Markdown reader with external links,
//! inline rename, tag editor, screenshot gallery, TTS/Image/Vector actions,
//! export, and confirm-modal delete.

use rune::{El, FileDialogOptions, GrowthSpec, ScrollSpec, SurfaceFit, col, row, text};
use vedionotes_core::history_store::LibrarySort;

use crate::state::{AppState, ConfirmAction, Route};
use crate::theme::{self, Tokens};
use crate::views::open_external_url;

pub fn filtered_library_ids(s: &AppState) -> Vec<i64> {
    let query_text = s.library.search_input.text.trim().to_lowercase();
    let fav_only = s.library.favorite_only;
    let tag_filter = s.library.tag_filter.as_deref();
    let mut items: Vec<_> = s
        .library
        .entries
        .iter()
        .filter(|e| {
            if fav_only && !e.favorite {
                return false;
            }
            if let Some(tg) = tag_filter {
                if !e.tags.iter().any(|item| item == tg) {
                    return false;
                }
            }
            if query_text.is_empty() || s.library.semantic_mode {
                return true;
            }
            e.title.to_lowercase().contains(&query_text)
                || e.source.to_lowercase().contains(&query_text)
                || e.tags
                    .iter()
                    .any(|tg| tg.to_lowercase().contains(&query_text))
        })
        .collect();

    match s.library.sort {
        LibrarySort::Newest => {}
        LibrarySort::RecentlyOpened => {
            items.sort_by(|a, b| b.last_opened_at.cmp(&a.last_opened_at));
        }
        LibrarySort::Title => {
            items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        }
    }

    items.into_iter().map(|e| e.id).collect()
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let fav_only = s.library.favorite_only;
    let vector_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.vector.enabled && c.vector.configured && c.vector.credential_ready)
        .unwrap_or(false);
    let filtered_ids = filtered_library_ids(s);
    let count = filtered_ids.len();

    let search_box = row()
        .key("library-search-box")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            col().grow(1.0).min_w(0.0).child(
                rune_kit::TextInput::new(&s.library.search_input)
                    .width(None)
                    .placeholder(if s.library.semantic_mode {
                        "输入语义检索问题…"
                    } else {
                        "搜索标题、来源或标签…"
                    })
                    .on_edit(|s: &mut AppState| &mut s.library.search_input)
                    .on_submit(|s: &mut AppState, _| {
                        let q = s.library.search_input.text.trim().to_string();
                        if s.library.semantic_mode && !q.is_empty() {
                            if let Some(d) = s.dispatcher() {
                                s.library.semantic_busy = true;
                                d.semantic_search(q, 10);
                            }
                        } else {
                            s.refresh_library_now();
                        }
                    })
                    .build(t.kit),
            ),
        );

    let sort_labels = ["最新", "最近打开", "标题"];
    let sort_idx = match s.library.sort {
        LibrarySort::Newest => 0,
        LibrarySort::RecentlyOpened => 1,
        LibrarySort::Title => 2,
    };
    let sort_tabs = theme::segmented_tabs(
        t,
        "library-sort-tabs",
        &sort_labels,
        sort_idx,
        |s: &mut AppState, idx, _| {
            s.library.sort = match idx {
                1 => LibrarySort::RecentlyOpened,
                2 => LibrarySort::Title,
                _ => LibrarySort::Newest,
            };
            s.refresh_library_now();
        },
    );

    let all_tags = s.library.all_tags();
    let mut filter_bar = row().w_full().gap(6.0).flex_wrap().items_center();
    if !all_tags.is_empty() {
        let active_all = s.library.tag_filter.is_none();
        filter_bar = filter_bar.child(theme::action_btn(
            t,
            "lib-tag-filter-all",
            "全部标签",
            active_all,
            false,
            |s: &mut AppState, _| {
                s.library.tag_filter = None;
                s.refresh_library_now();
            },
        ));
        for tg in all_tags.into_iter().take(6) {
            let tg_cmp = tg.clone();
            let active = s.library.tag_filter.as_deref() == Some(tg.as_str());
            filter_bar = filter_bar.child(theme::action_btn(
                t,
                &format!("lib-tag-filter-{tg}"),
                &format!("#{tg}"),
                active,
                false,
                move |s: &mut AppState, _| {
                    s.library.tag_filter = if active { None } else { Some(tg_cmp.clone()) };
                    s.refresh_library_now();
                },
            ));
        }
    }

    let list_col = if s.library.semantic_mode && !s.library.semantic_hits.is_empty() {
        let mut hits_col = col()
            .key("library-semantic-results")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec::default())
            .padding(8.0)
            .gap(6.0);
        for (idx, hit) in s.library.semantic_hits.iter().enumerate() {
            let parsed_id = hit.id.parse::<i64>().ok();
            hits_col = hits_col.child(
                col()
                    .key(format!("sem-hit-{idx}"))
                    .role("button")
                    .label(&hit.id)
                    .w_full()
                    .padding(10.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .border(t.hair, t.border_subtle)
                    .hover_fill(t.bg_hover)
                    .focusable(true)
                    .on_press(move |s: &mut AppState| {
                        if let Some(id) = parsed_id {
                            select_library_note(s, id);
                        }
                    })
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(text(format!("笔记 #{}", hit.id)).font(t.body_medium()).color(t.accent).grow(1.0))
                            .child(theme::pill(
                                t,
                                &format!("{:.2}", hit.score),
                                t.ok,
                                t.ok_soft,
                            )),
                    )
                    .child(text(&hit.text).font(t.caption()).color(t.text_secondary).wrap()),
            );
        }
        hits_col
    } else if count == 0 {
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
                        68.0,
                        move |st: &AppState, idx| {
                            let id = filtered_library_ids(st).get(idx).copied().unwrap_or(0);
                            format!("lib-row-{id}").into()
                        },
                        move |st: &AppState, idx| {
                            let ids = filtered_library_ids(st);
                            let Some(&id) = ids.get(idx) else {
                                return col().h(68.0);
                            };
                            let Some(entry) = st.library.entries.iter().find(|e| e.id == id) else {
                                return col().h(68.0);
                            };
                            let active = st.library.selected_id == Some(id);
                            let mut meta_row = row()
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
                                );
                            if let Some(first_tag) = entry.tags.first() {
                                meta_row = meta_row.child(theme::pill(
                                    t,
                                    &format!("#{first_tag}"),
                                    t.accent,
                                    t.accent_soft,
                                ));
                            }
                            meta_row = meta_row.child(theme::pill(
                                t,
                                entry.note_style.as_str(),
                                t.text_secondary,
                                t.bg_elevated,
                            ));
                            col()
                                .key(format!("lib-item-{id}"))
                                .role("button")
                                .label(&entry.title)
                                .w_full()
                                .h(68.0)
                                .px(12.0)
                                .py(8.0)
                                .justify_center()
                                .gap(4.0)
                                .fill(if active { t.accent_soft } else { t.bg_sidebar })
                                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                                .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                                .focusable(true)
                                .on_press(move |s: &mut AppState| select_library_note(s, id))
                                .child(
                                    row()
                                        .w_full()
                                        .items_center()
                                        .gap(6.0)
                                        .child(theme::status_dot(
                                            if entry.favorite {
                                                t.warn
                                            } else {
                                                t.accent.alpha(0.6)
                                            },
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
                                .child(meta_row)
                        },
                    ),
            )
    };

    let mut header_controls = col()
        .w_full()
        .padding(t.s3())
        .gap(8.0)
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text(format!("笔记库 ({count})"))
                        .font(t.section_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(theme::action_btn(
                    t,
                    "library-fav-filter",
                    if fav_only { "仅收藏" } else { "全部" },
                    fav_only,
                    false,
                    |s: &mut AppState, _| {
                        s.library.favorite_only = !s.library.favorite_only;
                        s.refresh_library_now();
                    },
                )),
        )
        .child(search_box)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(sort_tabs)
                .child(rune::el().grow(1.0))
                .child(theme::action_btn(
                    t,
                    "library-semantic-toggle",
                    if s.library.semantic_mode {
                        "语义"
                    } else {
                        "全文"
                    },
                    s.library.semantic_mode,
                    !vector_ready && !s.library.semantic_mode,
                    |s: &mut AppState, _| {
                        s.library.semantic_mode = !s.library.semantic_mode;
                        s.library.semantic_hits.clear();
                    },
                )),
        );
    if !filter_bar_is_empty(s) {
        header_controls = header_controls.child(filter_bar);
    }

    let left_pane = col()
        .key("library-list-pane")
        .w(300.0)
        .h_full()
        .min_h(0.0)
        .fill(t.bg_sidebar)
        .border_sides([0.0, t.hair, 0.0, 0.0], t.border_subtle)
        .child(header_controls)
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

fn filter_bar_is_empty(s: &AppState) -> bool {
    s.library.entries.iter().all(|e| e.tags.is_empty())
}

pub(crate) fn select_library_note(s: &mut AppState, id: i64) {
    s.library.selected_id = Some(id);
    s.library.pending_delete_id = None;
    s.library.renaming = false;
    s.library.editing_tags = false;
    let waker = s.runtime.as_ref().map(|r| r.dispatcher.waker.clone());
    s.library.preload_selected_screenshots(waker);
    if let Some(d) = s.dispatcher() {
        s.library.selected_loading = true;
        s.library.selected_markdown = None;
        d.load_history_markdown(id);
        d.load_history_conversation(id);
        d.mark_note_opened(id);
    }
}

fn build_reader(s: &AppState, t: Tokens) -> El {
    let Some(entry) = s.selected_library_entry() else {
        return col()
            .grow(1.0)
            .h_full()
            .center()
            .gap(10.0)
            .child(
                text("从左侧选择一篇笔记以阅读")
                    .font(t.section_title())
                    .color(t.text_muted),
            )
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
    let current_tags = entry.tags.clone();
    let title_for_rename = entry.title.clone();
    let title_for_export = entry.title.clone();
    let title_for_delete = entry.title.clone();
    let tags_for_edit = entry.tags.join(", ");
    let md_path = entry.markdown_path.to_string_lossy().into_owned();
    let screenshot_paths = entry.screenshot_paths.clone();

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
    let md_for_index = md_src.to_string();
    let md_for_copy = md_src.to_string();

    let vector_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.vector.enabled && c.vector.configured && c.vector.credential_ready)
        .unwrap_or(false);

    let md = rune_kit::Markdown::new(md_src)
        .key(format!("library-md-{id}"))
        .selectable(true)
        .on_link_tx(|s: &mut AppState, url, tx| open_external_url(s, url, tx))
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
            .child(theme::action_btn(
                t,
                "lib-rename-save",
                "保存",
                true,
                false,
                move |s: &mut AppState, _| {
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
                },
            ))
            .child(theme::action_btn(
                t,
                "lib-rename-cancel",
                "取消",
                false,
                false,
                |s: &mut AppState, _| {
                    s.library.renaming = false;
                },
            ))
    } else {
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(&entry.title)
                    .font(t.page_title())
                    .color(t.text)
                    .truncate(),
            )
            .child(
                text(format!(
                    "{} · {} · {}",
                    entry.source,
                    entry.note_style.as_str(),
                    entry.created_at
                ))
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
            "lib-copy-btn",
            "复制",
            false,
            false,
            move |s: &mut AppState, tx: &mut rune::Tx| {
                tx.copy(md_for_copy.clone());
                s.push_toast("已复制正文到剪贴板", false);
            },
        ))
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
        .child(theme::danger_btn(
            t,
            "lib-del-btn",
            "删除",
            move |s: &mut AppState, _| {
                s.request_confirm(ConfirmAction::DeleteNote {
                    id,
                    title: title_for_delete.clone(),
                });
            },
        ));

    // Tag editor & optional vector index bar
    let mut tags_bar = row()
        .w_full()
        .px(t.s5())
        .py(8.0)
        .items_center()
        .gap(6.0)
        .flex_wrap()
        .fill(t.bg_sidebar.alpha(0.5))
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle);

    if s.library.editing_tags {
        tags_bar = tags_bar
            .child(
                col().grow(1.0).min_w(180.0).child(
                    rune_kit::TextInput::new(&s.library.tags_input)
                        .width(None)
                        .placeholder("输入标签，使用逗号分隔（如：Rust, 架构, 会议）")
                        .on_edit(|s: &mut AppState| &mut s.library.tags_input)
                        .build(t.kit),
                ),
            )
            .child(theme::action_btn(
                t,
                "lib-tags-save",
                "保存标签",
                true,
                false,
                move |s: &mut AppState, _| {
                    let parsed: Vec<String> = s
                        .library
                        .tags_input
                        .text
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string)
                        .collect();
                    if let Some(d) = s.dispatcher() {
                        d.set_note_tags(id, parsed);
                    } else {
                        if let Some(e) = s.library.entries.iter_mut().find(|e| e.id == id) {
                            e.tags = parsed;
                        }
                        s.library.editing_tags = false;
                        s.push_toast("已更新笔记标签", false);
                    }
                },
            ))
            .child(theme::action_btn(
                t,
                "lib-tags-cancel",
                "取消",
                false,
                false,
                |s: &mut AppState, _| {
                    s.library.editing_tags = false;
                },
            ));
    } else {
        tags_bar = tags_bar.child(text("标签：").font(t.caption()).color(t.text_muted));
        if current_tags.is_empty() {
            tags_bar = tags_bar.child(text("暂无标签").font(t.caption()).color(t.text_muted));
        } else {
            for tg in &current_tags {
                tags_bar = tags_bar.child(theme::pill(
                    t,
                    &format!("#{tg}"),
                    t.accent,
                    t.accent_soft,
                ));
            }
        }
        tags_bar = tags_bar
            .child(rune::el().grow(1.0))
            .child(theme::action_btn(
                t,
                "lib-tags-edit",
                "编辑标签",
                false,
                false,
                move |s: &mut AppState, _| {
                    s.library.tags_input.replace_text(&tags_for_edit);
                    s.library.editing_tags = true;
                },
            ));
        if vector_ready {
            tags_bar = tags_bar.child(theme::action_btn(
                t,
                "lib-index-btn",
                if s.library.indexing_note_id == Some(id) {
                    "索引中…"
                } else {
                    "建立向量索引"
                },
                false,
                s.library.indexing_note_id == Some(id),
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        s.library.indexing_note_id = Some(id);
                        d.index_note(id.to_string(), md_for_index.clone());
                    }
                },
            ));
        }
    }

    let mut body_col = col()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s5())
        .gap(t.s4())
        .child(theme::card(t).w_full().padding(t.s5()).child(md));

    if !screenshot_paths.is_empty() {
        let mut shot_row = row().w_full().gap(10.0).flex_wrap();
        for (idx, p) in screenshot_paths.iter().enumerate() {
            let p_open = p.clone();
            let thumb = if let Some(img) = s.library.decoded_images.get(p) {
                rune::el()
                    .w(200.0)
                    .h(112.0)
                    .radius(t.r_sm())
                    .clip_rounded(t.r_sm())
                    .pixels_fit(img.pixels(), SurfaceFit::Fill)
            } else {
                col()
                    .w(200.0)
                    .h(72.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .border(t.hair, t.border_subtle)
                    .center()
                    .padding(8.0)
                    .child(
                        text(
                            p.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| p.to_string_lossy().into_owned()),
                        )
                        .font(t.mono())
                        .color(t.text_muted)
                        .truncate(),
                    )
            };
            shot_row = shot_row.child(
                col()
                    .key(format!("lib-shot-{idx}"))
                    .role("button")
                    .label("打开截图")
                    .gap(4.0)
                    .focusable(true)
                    .on_press(move |st: &mut AppState, tx: &mut rune::Tx| {
                        if let Err(e) = tx.open_path(&p_open) {
                            st.push_toast(format!("无法打开截图：{e}"), true);
                        }
                    })
                    .child(thumb),
            );
        }
        body_col = body_col.child(
            theme::card(t)
                .w_full()
                .child(text(format!("关键截图 ({})", screenshot_paths.len())).font(t.section_title()).color(t.text))
                .child(shot_row),
        );
    }

    col()
        .key("library-reader-pane")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(tags_bar)
        .child(body_col)
}
