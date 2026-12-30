//! Virtualized task history view with text search, state filtering, and retry controls.

use rune::{El, GrowthSpec, ScrollSpec, col, row, text};
use vedionotes_core::task_store::TaskState as TS;

use crate::state::{AppState, Route};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens, workspace: f32) -> El {
    let narrow = workspace < 800.0;
    let filter_labels = ["全部", "进行中", "成功", "失败 / 取消"];
    let tabs = theme::segmented_tabs(
        t,
        "tasks-filter-tabs",
        &filter_labels,
        s.task_filter_idx,
        |s: &mut AppState, idx, _| s.task_filter_idx = idx,
    );

    let search_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            col().grow(1.0).min_w(0.0).child(
                rune_kit::TextInput::new(&s.task_search_input)
                    .width(None).leading_icon(&crate::icons::SEARCH).leading_icon_size(14.0)
                    .placeholder("检索任务标题、来源链接或模型名称…")
                    .on_edit(|s: &mut AppState| &mut s.task_search_input)
                    .on_submit(|s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.refresh_tasks();
                        }
                    })
                    .build(t.kit),
            ),
        )
        .child(theme::icon_label_btn(
            t,
            "tasks-refresh-btn",
            &crate::icons::REFRESH,
            "刷新",
            false,
            false,
            |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.refresh_tasks();
                }
            },
        ));

    let filtered_ids: Vec<i64> = s.filtered_tasks().iter().map(|r| r.id).collect();
    let count = filtered_ids.len();

    let table_head = row()
        .w_full()
        .px(t.s4())
        .py(8.0)
        .fill(t.bg_sidebar)
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .gap(12.0)
        .child(text("状态").font(t.caption()).color(t.text_muted).w(68.0))
        .child(
            text("任务 / 来源")
                .font(t.caption())
                .color(t.text_muted)
                .grow(1.0)
                .min_w(0.0),
        );
    let table_head = if narrow { table_head } else {
        table_head.child(
            text("转写 / 总结模型")
                .font(t.caption())
                .color(t.text_muted)
                .w(190.0),
        )
        .child(text("计算").font(t.caption()).color(t.text_muted).w(62.0))
    };
    let table_head = table_head.child(text("耗时").font(t.caption()).color(t.text_muted).w(62.0))
        .child(text("操作").font(t.caption()).color(t.text_muted).w(64.0));

    let body = if s.home.is_none() && s.home_error.is_none() && s.tasks.is_empty() {
        theme::skeleton(t, "tasks-skeleton", "正在读取任务…", 5)
    } else if count == 0 {
        let filtered = s.task_filter_idx != 0 || !s.task_search_input.text.trim().is_empty();
        let empty = col().grow(1.0).min_h(0.0).center().gap(t.s2());
        if filtered {
            empty.child(text("没有匹配的任务").font(t.body()).color(t.text_secondary))
                .child(theme::action_btn(t, "tasks-reset", "清除筛选", false, false,
                    |s: &mut AppState, _| {
                        s.task_search_input.clear();
                        s.task_filter_idx = 0;
                        if let Some(d) = s.dispatcher() { d.refresh_tasks(); }
                    }))
        } else {
            empty.child(text("暂无任务记录").font(t.body()).color(t.text_secondary))
                .child(theme::icon_label_btn(t, "tasks-create", &crate::icons::PLUS, "新建提炼",
                    true, false, |s: &mut AppState, _| s.nav.route = Route::Create))
        }
    } else {
        col()
            .key("tasks-scroll")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key("tasks-virtual-list")
                    .w_full()
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        54.0,
                        |st: &AppState, idx| {
                            let id = st.filtered_tasks().get(idx).map(|r| r.id).unwrap_or(0);
                            format!("task-row-{id}").into()
                        },
                        move |st: &AppState, idx| {
                            let Some(rec) = st.filtered_tasks().get(idx).copied() else {
                                return row().h(54.0);
                            };
                            let id = rec.id;
                            let (st_label, st_color, st_bg) = theme::task_status(t, rec.state);
                            let dur = rec
                                .duration_ms
                                .map(|ms| format!("{:.1}s", ms as f64 / 1000.0))
                                .unwrap_or_else(|| "-".into());
                            let note_id = rec.note_id;
                            let can_retry = matches!(rec.state, TS::Failed | TS::Cancelled);
                            let action_cell = if can_retry {
                                theme::action_btn(
                                    t,
                                    &format!("task-retry-{id}"),
                                    "重试",
                                    false,
                                    false,
                                    move |s: &mut AppState, _| {
                                        if let Some(d) = s.dispatcher() {
                                            d.retry_task_record(id);
                                        } else {
                                            s.nav.route = Route::Create;
                                            s.push_toast("已跳转新建页准备重试", false);
                                        }
                                    },
                                )
                            } else if let Some(nid) = note_id {
                                theme::action_btn(
                                    t,
                                    &format!("task-open-{id}"),
                                    "查看",
                                    false,
                                    false,
                                    move |s: &mut AppState, _| {
                                        s.library.selected_id = Some(nid);
                                        s.nav.route = Route::Library;
                                        if let Some(d) = s.dispatcher() {
                                            s.library.selected_loading = true;
                                            d.load_history_markdown(nid);
                                        }
                                    },
                                )
                            } else {
                                rune::el().w(56.0)
                            };
                            let compute = match rec.compute.as_str() {
                                "Online" | "online" | "Cloud" | "cloud" => "云端",
                                other => other,
                            };
                            let details = format!("{compute} · {} / {} · {}", rec.transcription_model,
                                rec.summary_model, rec.source_label);
                            let line = row()
                                .key(format!("task-item-{id}"))
                                .w_full()
                                .h(54.0)
                                .px(t.s4())
                                .items_center()
                                .gap(12.0)
                                .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
                                .help(&details)
                                .child(
                                    row().w(68.0).child(theme::pill(
                                        t,
                                        st_label,
                                        st_color,
                                        st_bg,
                                    )),
                                )
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(2.0)
                                        .child(
                                            text(&rec.title)
                                                .font(t.body_medium())
                                                .color(t.text)
                                                .truncate(),
                                        )
                                        .child(
                                            text(if narrow { &details } else { &rec.source_label })
                                                .font(t.caption())
                                                .color(t.text_muted)
                                                .truncate(),
                                        ),
                                );
                            let line = if narrow { line } else {
                                line.child(
                                    col()
                                        .w(190.0)
                                        .gap(2.0)
                                        .child(
                                            text(&rec.transcription_model)
                                                .font(t.mono())
                                                .color(t.text_secondary)
                                                .truncate(),
                                        )
                                        .child(
                                            text(&rec.summary_model)
                                                .font(t.mono())
                                                .color(t.text_muted)
                                                .truncate(),
                                        ),
                                )
                                .child(
                                    text(compute)
                                    .font(t.caption())
                                    .color(t.text_secondary)
                                    .w(62.0)
                                    .truncate(),
                                )
                            };
                            line.child(text(&dur).font(t.mono()).color(t.text_secondary).w(62.0))
                                .child(row().w(64.0).justify_end().child(action_cell))
                        },
                    ),
            )
    };

    col()
        .key("view-tasks")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(if narrow { t.s4() } else { t.s6() })
        .gap(t.s4())
        .child(theme::page_header(
            t,
            "任务记录",
            &format!("共 {count} 条"),
            Some(tabs),
        ))
        .child(search_bar)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .fill(t.bg_card)
                .border(t.hair, t.border)
                .radius(t.r_lg())
                .clip_rounded(t.r_lg())
                .child(table_head)
                .child(body),
        )
}
