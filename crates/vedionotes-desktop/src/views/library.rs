//! Library split-view workspace with FTS5/semantic search, sort & tag filter,
//! virtualized list (`El::virtual_rows`), Markdown reader with external links,
//! inline rename, tag editor, screenshot gallery, TTS/Image/Vector actions,
//! export, and confirm-modal delete.

use rune::{El, FileDialogOptions, GrowthSpec, ScrollSpec, SurfaceFit, col, row, text};
use vedionotes_core::history_store::LibrarySort;

use crate::state::{AppState, ConfirmAction, Route};
use crate::theme::{self, ControlFeedback, Tokens};
use crate::views::open_external_url;

// Both the library and overview can show a preview without doing I/O during layout.
pub(super) fn loaded_excerpt(s: &AppState, id: i64) -> Option<String> {
    if s.library.selected_id != Some(id) || s.library.selected_error.is_some() {
        return None;
    }
    s.library.selected_markdown.as_deref()?.lines().map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| line.trim_start_matches(['>', ' ', '*']).replace("**", ""))
}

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

pub(super) fn clear_filters(s: &mut AppState) {
    s.library.search_input.clear();
    s.library.favorite_only = false;
    s.library.tag_filter = None;
    s.library.reader_focus = false;
    s.library.focus_mode = false;
    s.library.list_offset = 0.0;
    s.library.semantic_mode = false;
    s.library.reset_semantic();
    s.refresh_library_now();
}

pub(super) fn submit_search(s: &mut AppState) {
    if !s.library.semantic_mode {
        s.refresh_library_now();
        return;
    }
    let query = s.library.search_input.text.trim().to_string();
    if query.is_empty() || (s.library.semantic_busy && s.library.submitted_query()) {
        return;
    }
    s.library.reset_semantic();
    s.library.semantic_query = query.clone();
    s.library.semantic_busy = true;
    if let Some(d) = s.dispatcher() {
        d.semantic_search_tracked(query, 10, s.library.semantic_request_id);
    }
}

pub fn view(s: &AppState, t: Tokens, workspace: f32, window_width: f32) -> El {
    let fav_only = s.library.favorite_only;
    let vector_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.vector.enabled && c.vector.configured && c.vector.credential_ready)
        .unwrap_or(false);
    let semantic = s.library.semantic_mode;
    let submitted = s.library.submitted_query();
    let hits = if submitted { s.library.semantic_hits.as_slice() } else { &[] };
    let count = if semantic { hits.len() } else { filtered_library_ids(s).len() };
    let narrow = workspace < 760.0;
    let single_column = window_width < 960.0;
    let list_width = if narrow || window_width < 1280.0 { 248.0 } else { 300.0 };
    let query = s.library.search_input.text.trim();
    let search_box = col().key("library-search-box").w_full().child(
        t.field(rune_kit::TextInput::new(&s.library.search_input)
            .width(None).leading_icon(&crate::icons::SEARCH).leading_icon_size(14.0)
            .placeholder(if semantic { "输入语义检索问题…" } else { "搜索标题、来源或标签…" })
            .on_edit(|s: &mut AppState| &mut s.library.search_input)
            .on_change(|s: &mut AppState, _| {
                if s.library.semantic_mode && !s.library.submitted_query() {
                    s.library.reset_semantic();
                }
            })
            .on_submit(|s: &mut AppState, _| submit_search(s))).radius(17.));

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

    let mut all_tags = s.library.all_tags();
    if let Some(snapshot) = &s.library.snapshot {
        all_tags.extend(snapshot.tags.iter().map(|tag| tag.name.clone()));
        all_tags.sort();
        all_tags.dedup();
    }
    // Keep the active filter outside the scrollable two-line list, even on zero hits.
    let selected = s.library.tag_filter.as_deref();
    let mut filter_bar = row().w_full().gap(5.0).flex_wrap();
    for tg in &all_tags {
        if selected == Some(tg) { continue; }
        let tag = tg.clone();
        filter_bar = filter_bar.child(theme::choice(t, &format!("lib-tag-filter-{tg}"),
            &format!("#{tg}"), false, move |s: &mut AppState, _| {
                s.library.tag_filter = Some(tag.clone());
                s.refresh_library_now();
            }).max_w(190.0).help(tg));
    }

    let record_position = |s: &mut AppState, pos: rune::ScrollPos, tx: &mut rune::Tx| {
        s.library.list_offset = pos.offset[1];
        tx.live_only();
    };
    let list_col = if semantic {
        let mut hits_col = col()
            .key("library-semantic-results")
            .on_scroll_offset_state(record_position)
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec::default())
            .padding(8.0)
            .gap(6.0);
        if submitted {
            hits_col = hits_col.child(text(format!("检索 · {}", s.library.semantic_query))
                .font(t.caption()).color(t.text_secondary).truncate().help(&s.library.semantic_query));
        }
        let hint = if !submitted {
            Some(if query.is_empty() { "输入问题并按 Enter" } else { "按 Enter 提交新问题" })
        } else if s.library.semantic_busy {
            hits_col = hits_col.child(theme::skeleton(t, "semantic-skeleton", "正在检索…", 3));
            None
        } else if let Some(err) = &s.library.semantic_error {
            hits_col = hits_col.child(text(format!("检索失败 · {}", err.message))
                .font(t.label()).color(t.err).wrap())
                .child(theme::action_btn(t, "library-semantic-retry", "重试", false, false,
                    |s: &mut AppState, _| submit_search(s)));
            None
        } else if hits.is_empty() {
            Some("暂无语义匹配")
        } else {
            None
        };
        if let Some(hint) = hint {
            hits_col = hits_col.child(text(hint).font(t.label()).color(t.text_secondary).wrap());
        }
        for (idx, hit) in hits.iter().enumerate() {
            let parsed_id = hit.id.parse::<i64>().ok();
            let title = parsed_id.and_then(|id| entry_by_id(s, id)).map(|e| e.title.clone())
                .unwrap_or_else(|| format!("笔记 #{}", hit.id));
            hits_col = hits_col.child(
                col()
                    .key(format!("sem-hit-{idx}"))
                    .role("button")
                    .label(&title)
                    .w_full()
                    .padding(10.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .border(t.hair, t.border_subtle)
                    .hover_fill(t.bg_hover)
                    .control_feedback(t)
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
                            .child(text(&title).font(t.body_medium()).color(t.text).grow(1.0).min_w(0.0).truncate())
                            .child(text(format!("{:.2}", hit.score)).font(t.caption()).color(t.text_secondary)),
                    )
                    .child(text(&hit.text).font(t.caption()).color(t.text_secondary).wrap()),
            );
        }
        hits_col
    } else if count == 0 {
        let filtered = fav_only || selected.is_some() || !query.is_empty();
        let mut empty = col().grow(1.0).min_h(0.0).center().padding(t.s3()).gap(t.s2());
        if filtered {
            empty = empty.child(text("没有匹配的笔记").font(t.label()).color(t.text_secondary))
                .child(theme::action_btn(t, "library-reset", "清除筛选", false, false,
                    |s: &mut AppState, _| clear_filters(s)));
        } else if s.home.is_none() && s.library.snapshot.is_none() {
            if let Some(err) = &s.home_error {
                empty = empty.child(text(err).font(t.caption()).color(t.err).wrap());
            } else {
                empty = empty.child(theme::skeleton(t, "library-skeleton", "正在加载笔记…", 4));
            }
        } else {
            empty = empty.child(text("笔记库为空").font(t.label()).color(t.text_secondary))
                .child(theme::icon_label_btn(t, "library-empty-create", &crate::icons::PLUS,
                    "新建提炼", true, false, |s: &mut AppState, _| s.nav.route = Route::Create));
        }
        empty
    } else {
        col()
            .key("library-scroll")
            .on_scroll_offset_state(record_position)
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
                        78.0,
                        move |st: &AppState, idx| {
                            let id = filtered_library_ids(st).get(idx).copied().unwrap_or(0);
                            format!("lib-row-{id}").into()
                        },
                        move |st: &AppState, idx| {
                            let ids = filtered_library_ids(st);
                            let Some(&id) = ids.get(idx) else {
                                return col().h(78.0);
                            };
                            let Some(entry) = st.library.entries.iter().find(|e| e.id == id) else {
                                return col().h(78.0);
                            };
                            let active = st.library.selected_id == Some(id);
                            let tag = entry.tags.first().map(|v| format!("  ·  #{v}")).unwrap_or_default();
                            let date = entry.created_at.split_whitespace().next().unwrap_or_default();
                            let meta = format!("{date}{tag}");
                            // Never read Markdown from disk in virtual rows. Use the loaded
                            // note if available, otherwise give source + style as context.
                            let summary = loaded_excerpt(st, id)
                                .unwrap_or_else(|| {
                                    let source = entry.source.split_once("://")
                                        .and_then(|(_,rest)| rest.split('/').next())
                                        .unwrap_or_else(|| entry.source.rsplit(['/', '\\']).next().unwrap_or_default());
                                    format!("{} · {source}", theme::note_style_label(entry.note_style.as_str()))
                                });
                            let mut title = row().w_full().items_center().gap(6.0);
                            if entry.favorite {
                                title = title.child(crate::icons::ic(&crate::icons::STAR_FILLED, 14.0, t.warn));
                            }
                            col()
                                .role("button")
                                .label(&entry.title)
                                .w_full()
                                .h(78.0)
                                .px(12.0)
                                .py(7.)
                                .justify_center()
                                .gap(3.)
                                .radius(t.r_md())
                                .continuous_corners()
                                .fill(if active { t.selection() } else { rune::Color::TRANSPARENT })
                                .a11y_selected(active)
                                .focus_ring(2.0, -2.0, t.border_focus)
                                .hover_fill(if active { t.selection() } else { t.bg_hover })
                                .control_feedback(t)
                                .focusable(true)
                                .on_press(move |s: &mut AppState| select_library_note(s, id))
                                .child(title.child(text(&entry.title)
                                    .font(if active { t.card_title() } else { t.body_medium() })
                                    .color(if active { t.accent_text } else { t.text })
                                    .grow(1.0).min_w(0.0).truncate()))
                                .child(text(summary).font(t.caption()).color(t.text_secondary).truncate())
                                .child(text(meta).font(t.caption())
                                    .color(if active { t.text_secondary } else { t.text_muted }).truncate())
                        },
                    ),
            )
    };

    let mut heading = row().w_full().items_center().gap(6.0).child(
        text(format!("{} ({count})", if semantic { "语义结果" } else { "笔记库" }))
            .font(t.section_title()).color(t.text).grow(1.0));
    if !semantic {
        heading = heading.child(theme::choice(t, "library-fav-filter", "仅收藏", fav_only,
            |s: &mut AppState, _| {
                s.library.favorite_only = !s.library.favorite_only;
                s.refresh_library_now();
            }));
    }
    let toggle = theme::action_btn(t, "library-semantic-toggle",
        if semantic { "切换到全文" } else { "语义" }, false,
        !vector_ready && !semantic,
        |s: &mut AppState, _| {
            s.library.semantic_mode = !s.library.semantic_mode;
            s.library.reset_semantic();
            if !s.library.semantic_mode {
                s.refresh_library_now();
            }
        });
    let mut controls = row().w_full().items_center().gap(5.0).flex_wrap();
    if !semantic { controls = controls.child(sort_tabs); }
    controls = controls.child(toggle);
    let mut header_controls = col().w_full().padding(t.s3()).gap(7.0)
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .child(heading).child(search_box).child(controls);
    if !semantic && (!all_tags.is_empty() || selected.is_some()) {
        let label = selected.map(|tag| format!("#{tag}  ×")).unwrap_or_else(|| "所有标签".into());
        let clear = theme::choice(t, "lib-tag-filter-all", &label, true,
            |s: &mut AppState, _| {
                s.library.tag_filter = None;
                s.refresh_library_now();
            }).max_w(196.0).help(&label);
        header_controls = header_controls.child(row().w_full().items_center().gap(6.0)
            .child(clear)
            .child(text(format!("{} 个", all_tags.len())).font(t.caption()).color(t.text_muted)));
        header_controls = header_controls.child(col().w_full().max_h(64.0)
            .scroll(ScrollSpec::default()).child(filter_bar));
    }

    let left_pane = crate::glass::panel(col(), t)
        .key("library-list-pane")
        .w(if single_column { (workspace - 4.0).max(0.0) } else { list_width }).shrink_by(0.0)
        .h_full()
        .min_h(0.0)
        .radius(t.r_lg())
        .child(header_controls)
        .child(list_col);

    let show_reader = s.library.focus_mode || !single_column || s.library.reader_focus;
    let mut layout = row().key("view-library").w_full().h_full().min_h(0.0);
    let show_list = !s.library.focus_mode && (!single_column || !show_reader);
    if show_list {
        layout = layout.child(left_pane);
    }
    if show_reader {
        let width = if show_list { workspace - list_width } else { workspace };
        let mut reader = col().key("reader-column").grow(1.0).min_w(0.0).h_full().min_h(0.0);
        if single_column && !s.library.focus_mode {
            reader = reader.child(row().w_full().px(t.s4()).pt(6.0)
                .child(theme::icon_label_btn(t, "library-reader-toggle", &crate::icons::ARROW_LEFT,
                    "返回列表", false, false, |s: &mut AppState, tx| back_to_list(s, tx))));
        }
        layout = layout.child(reader.child(build_reader(s, t, width)));
    }
    layout
}

fn restore_list(s: &AppState, tx: &mut rune::Tx) {
    let semantic = s.library.semantic_mode;
    let key = if semantic { "library-semantic-results" } else { "library-scroll" };
    tx.scroll_to_instant(key, 0.0, s.library.list_offset);
    if let Some(id) = s.library.selected_id {
        let item = if semantic {
            s.library.semantic_hits.iter().position(|h| h.id == id.to_string())
                .map(|idx| format!("sem-hit-{idx}"))
        } else {
            Some(format!("lib-row-{id}"))
        };
        if let Some(key) = item {
            tx.focus_when_shown(key, true);
        }
    }
}

fn back_to_list(s: &mut AppState, tx: &mut rune::Tx) {
    s.nav.reader_more_menu_open = false;
    s.library.reader_focus = false;
    s.library.renaming = false;
    s.library.editing_tags = false;
    restore_list(s, tx);
}

pub(crate) fn toggle_focus(s: &mut AppState, tx: &mut rune::Tx) {
    tx.instant();
    s.library.toggle_focus();
    s.nav.reader_more_menu_open = false;
    if !s.library.focus_mode {
        let key = if s.library.semantic_mode { "library-semantic-results" } else { "library-scroll" };
        tx.scroll_to_instant(key, 0.0, s.library.list_offset);
    }
}

fn entry_by_id(s: &AppState, id: i64) -> Option<&vedionotes_core::history_store::LibraryEntry> {
    s.library.entries.iter().find(|e| e.id == id)
        .or_else(|| s.library.opened_entry.as_ref().filter(|entry| entry.id == id))
        .or_else(|| s.home.as_ref()?.recent_notes.iter().find(|e| e.id == id))
}

pub(crate) fn select_library_note(s: &mut AppState, id: i64) {
    if s.library.selected_id != Some(id) {
        s.library.reader_fraction = 0.0;
        s.library.opened_entry = None;
    }
    s.library.restore_reader = true;
    s.library.selected_id = Some(id);
    s.library.pending_delete_id = None;
    s.library.selected_error = None;
    s.library.renaming = false;
    s.library.editing_tags = false;
    s.library.reader_focus = true;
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

fn build_reader(s: &AppState, t: Tokens, width: f32) -> El {
    let Some(entry) = s.library.selected_id.and_then(|id| entry_by_id(s, id)) else {
        return col()
            .grow(1.0)
            .h_full()
            .center()
            .gap(10.0)
            .child(
                text("请从列表选择一篇笔记")
                    .font(t.section_title())
                    .color(t.text_muted),
            )
            .child(theme::action_btn(t, "lib-return-empty", "返回列表", false, false,
                |s: &mut AppState, tx| {
                    s.library.focus_mode = false;
                    back_to_list(s, tx);
                }));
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
    let screenshot_paths = &entry.screenshot_paths;

    let md_src = s.library.selected_markdown.as_deref().unwrap_or_default();
    let has_body = !s.library.selected_loading && s.library.selected_error.is_none() && !md_src.trim().is_empty();
    let md_for_export = md_src.to_string();
    let md_for_index = md_src.to_string();
    let md_for_copy = md_src.to_string();

    let vector_ready = s
        .settings
        .capability_status
        .as_ref()
        .map(|c| c.vector.enabled && c.vector.configured && c.vector.credential_ready)
        .unwrap_or(false);

    let md_display = super::strip_leading_h1(md_src, &entry.title);
    let margin = if width < 420.0 { t.s4() } else { t.s6() };
    let md_style = theme::notion_markdown_style(t)
        .text_width((width - 2.0 * margin).clamp(1.0, theme::PROSE_WIDTH));
    let md = if s.library.selected_loading {
        theme::skeleton(t, "reader-skeleton", "正在读取笔记…", 7)
    } else if let Some(err) = &s.library.selected_error {
        col().w_full().gap(t.s2())
            .child(text(format!("读取失败 · {} {}", err.message, err.recovery)).font(t.body()).color(t.err).wrap())
            .child(theme::action_btn(t, "lib-read-retry", "重新读取", false, false,
                move |s: &mut AppState, _| select_library_note(s, id)))
    } else if !has_body {
        text("暂无正文，请检查导出目录中的 Markdown 文件。").font(t.body()).color(t.text_secondary).wrap()
    } else {
        rune_kit::Markdown::new(md_display)
        .scroll_wide(true).wrap_anywhere(true)
        .key(format!("library-md-{id}"))
        .selectable(true)
        .on_link_tx(|s: &mut AppState, url, tx| open_external_url(s, url, tx))
        .render(&md_style)
    };

    let mut chrome = t;
    crate::glass::adapt_contrast(&mut chrome);
    let title_block = if s.library.renaming {
        let input = t.field(rune_kit::TextInput::new(&s.library.rename_input)
            .width(None)
            .placeholder("输入新标题…")
            .on_edit(|s: &mut AppState| &mut s.library.rename_input));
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
        row()
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(8.0)
            .child(
                text(format!(
                    "{}  ·  修订 v{}",
                    entry.updated_at, entry.revision
                ))
                .font(t.caption())
                .color(chrome.text_muted)
                .truncate(),
            )
    };

    let more_open = !s.library.focus_mode && s.nav.reader_more_menu_open;
    let header = row()
        .px(t.s3())
        .py(8.0)
        .items_center()
        .gap(4.0)
        .child(theme::icon_btn(
            chrome,
            "lib-focus-toggle",
            &crate::icons::PANEL_LEFT_OPEN,
            if s.library.focus_mode { "退出专注阅读" } else { "专注阅读" },
            s.library.focus_mode,
            false,
            |s: &mut AppState, tx| toggle_focus(s, tx),
        ))
        .child(title_block)
        .child(theme::icon_btn(
            chrome,
            "lib-copy-btn",
            &crate::icons::COPY,
            "复制正文",
            false,
            !has_body,
            move |s: &mut AppState, tx: &mut rune::Tx| {
                tx.copy(md_for_copy.clone());
                s.push_toast("已复制正文到剪贴板", false);
            },
        ))
        .child(theme::icon_btn(
            chrome,
            "lib-fav-btn",
            if current_fav {
                &crate::icons::STAR_FILLED
            } else {
                &crate::icons::STAR
            },
            if current_fav { "取消收藏" } else { "收藏笔记" },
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
        .child(theme::icon_btn(
            chrome,
            "lib-chat-toggle",
            &crate::icons::MESSAGE_SQUARE,
            "同篇问答",
            s.library.drawer_chat_open,
            false,
            move |s: &mut AppState, _| {
                s.nav.reader_more_menu_open = false;
                s.qa.note_id = Some(id);
                if let Some(d) = s.dispatcher() {
                    d.load_history_conversation(id);
                }
                s.nav.route = Route::Qa;
            },
        ))
        .child(theme::icon_btn(
            chrome,
            "lib-more-btn",
            &crate::icons::MORE_H,
            "更多操作",
            more_open,
            false,
            |s: &mut AppState, _| {
                s.nav.reader_more_menu_open = !s.nav.reader_more_menu_open;
            },
        ));

    // Inline tags editor only appears when actively editing tags or when tags exist.
    let mut tags_row = row()
        .w_full()
        .max_w(theme::PROSE_WIDTH)
        .items_center()
        .gap(6.0)
        .flex_wrap();
    if s.library.editing_tags {
        tags_row = tags_row
            .child(
                col().grow(1.0).min_w(180.0).child(
                    t.field(rune_kit::TextInput::new(&s.library.tags_input)
                        .width(None)
                        .placeholder("输入标签，使用逗号分隔（如：Rust, 架构, 会议）")
                        .on_edit(|s: &mut AppState| &mut s.library.tags_input)),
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
    } else if !current_tags.is_empty() {
        tags_row = tags_row.child(crate::icons::ic(&crate::icons::TAG, 13.0, t.text_muted));
        for tg in &current_tags {
            tags_row = tags_row.child(theme::pill(
                t,
                &format!("#{tg}"),
                t.accent_text,
                t.accent_soft,
            ));
        }
    }

    let mut prose = col()
        .w_full()
        .max_w(theme::PROSE_WIDTH)
        .gap(t.s4())
        .child(theme::article_title(t, &entry.title));
    if !s.library.focus_mode {
        prose = prose.child(
            row().key("lib-article-meta").w_full().gap(8.0).items_center()
                .child(theme::pill(t, theme::note_style_label(entry.note_style.as_str()),
                    t.text_secondary, t.bg_active))
                .child(text(format!("{} · {}", entry.source, entry.created_at))
                    .font(t.caption()).color(t.text_muted).grow(1.0).min_w(0.0)
                    .truncate().help(&entry.source)),
        );
    }

    if !s.library.focus_mode && (s.library.editing_tags || !current_tags.is_empty()) {
        prose = prose.child(tags_row);
    }

    if let Some(task) = s.tasks.iter().chain(s.home.iter().flat_map(|h| &h.recent_tasks))
        .find(|task| !s.library.focus_mode && task.note_id == Some(id))
    {
        if let Some(bar) = super::result::attachments(s, t, &task.task_id, None) {
            prose = prose.child(bar);
        }
    }
    prose = prose.child(col().w_full().child(md));

    if !s.library.focus_mode && !screenshot_paths.is_empty() {
        let mut shot_row = row().w_full().gap(10.0).flex_wrap();
        for (idx, p) in screenshot_paths.iter().enumerate() {
            let p_open = p.clone();
            let thumb = if let Some(img) = s.library.decoded_images.get(p) {
                rune::el()
                    .w(220.0)
                    .h(124.0)
                    .radius(t.r_sm())
                    .clip_rounded(t.r_sm())
                    .pixels_fit(img.pixels(), SurfaceFit::Fill)
            } else {
                col()
                    .w(220.0)
                    .h(124.0)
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
        prose = prose
            .child(theme::divider(t))
            .child(
                col()
                    .w_full()
                    .gap(t.s3())
                    .child(
                        text(format!("关键截图 ({})", screenshot_paths.len()))
                            .font(t.section_title())
                            .color(t.text),
                    )
                    .child(shot_row),
            );
    }

    let focus = s.library.focus_mode;
    let header = if focus {
        row().w_full().justify_end().px(t.s4()).py(8.0)
            .child(theme::action_btn(t, "lib-focus-toggle", "退出专注阅读", false, false,
                |s: &mut AppState, tx| toggle_focus(s, tx)))
    } else { header };
    // Store progress relative to the scrollable range, since reflow changes line count.
    let body_col = col()
        .key(format!("lib-reading-{id}-{focus}"))
        .on_scroll_offset_state(move |s: &mut AppState, pos, tx| {
            if has_body && s.library.selected_id == Some(id) && s.library.focus_mode == focus {
                if s.library.restore_reader {
                    s.library.restore_reader = false;
                    let y = s.library.reader_fraction * pos.max[1];
                    tx.scroll_to_instant(format!("lib-reading-{id}-{focus}"), 0.0, y);
                } else if pos.max[1] > 0.0 {
                    s.library.reader_fraction = (pos.offset[1] / pos.max[1]).clamp(0.0, 1.0);
                }
            }
            tx.live_only();
        })
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .padding(margin)
        .items_center()
        .child(prose)
        .child(rune::el().h(t.s6()));

    let mut pane = col()
        .key("library-reader-pane")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(t.bg_reader);
    if focus || !t.glass.active() {
        pane = pane.child(header).child(body_col);
    } else {
        // The scroll range includes the safe area. Preserve the same keyed
        // viewport and reading-position callback across both layouts.
        let bar = crate::glass::toolbar(header.key("reading-tools"), t)
            .radius(t.r_lg()).pin(Some(10.), Some(8.), Some(10.), None);
        pane = pane.child(body_col.pt(margin + 56.0).scroll_margin(56.0)).child(bar);
    }

    if more_open {
        let t = chrome;
        let mut menu = crate::glass::popover(col(), t)
            .key("lib-more-menu")
            .role("menu")
            .pin(None, Some(58.), Some(16.), None)
            .w(196.0)
            .padding(6.0)
            .gap(2.0)
            .child(theme::menu_row(
                t,
                "lib-rename-btn",
                &crate::icons::EDIT,
                "重命名笔记",
                false,
                move |s: &mut AppState, _| {
                    s.nav.reader_more_menu_open = false;
                    s.library.rename_input.replace_text(&title_for_rename);
                    s.library.renaming = true;
                },
            ))
            .child(theme::menu_row(
                t,
                "lib-tags-edit",
                &crate::icons::TAG,
                "编辑标签",
                false,
                move |s: &mut AppState, _| {
                    s.nav.reader_more_menu_open = false;
                    s.library.tags_input.replace_text(&tags_for_edit);
                    s.library.editing_tags = true;
                },
            ));
        if has_body || std::path::Path::new(&md_path).is_file() {
            menu = menu.child(theme::menu_row(
                t,
                "lib-export-btn",
                &crate::icons::DOWNLOAD,
                "导出 / 另存为",
                false,
                move |s: &mut AppState, tx: &mut rune::Tx| {
                    s.nav.reader_more_menu_open = false;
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
                        } else if has_body {
                            d.export_note(title, md_body, s.settings.export_format);
                        } else {
                            s.push_toast("源文件不可用，请重新读取", true);
                        }
                    } else {
                        s.push_toast("演示模式下已模拟导出", false);
                    }
                },
            ));

        }
        if vector_ready && has_body {
            menu = menu.child(theme::menu_row(
                t,
                "lib-index-btn",
                &crate::icons::LAYERS,
                if s.library.indexing_note_id == Some(id) {
                    "正在建立索引…"
                } else {
                    "建立向量索引"
                },
                false,
                move |s: &mut AppState, _| {
                    s.nav.reader_more_menu_open = false;
                    if s.library.indexing_note_id != Some(id) {
                        if let Some(d) = s.dispatcher() {
                            s.library.indexing_note_id = Some(id);
                            d.index_note(id.to_string(), md_for_index.clone());
                        }
                    }
                },
            ));
        }

        menu = menu.child(theme::divider(t)).child(theme::menu_row(
            t,
            "lib-del-btn",
            &crate::icons::TRASH,
            "删除笔记",
            true,
            move |s: &mut AppState, _| {
                s.nav.reader_more_menu_open = false;
                s.request_confirm(ConfirmAction::DeleteNote {
                    id,
                    title: title_for_delete.clone(),
                });
            },
        ));

        pane = pane.child(menu);
    }

    pane
}
