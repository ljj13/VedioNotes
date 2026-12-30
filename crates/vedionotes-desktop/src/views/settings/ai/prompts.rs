//! Note style & prompt manager supporting both creating custom styles and
//! editing existing builtin/custom prompt bodies (`update_note_style` +
//! `get_builtin_note_style_default`).

use rune::{El, col, row, text};
use vedionotes_core::note_styles::{NoteStyleKind, UpdateNoteStylePatch};

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let revision = s
        .settings
        .note_styles
        .as_ref()
        .map(|n| n.revision)
        .unwrap_or(0);
    let mut editor = Some(prompt_editor(s, t, revision));
    let mut list_card = col().w_full().gap(t.s2());
    let repair_style = s.settings.style_saves == 0 && s.style_setup_check().blocking;
    if let Some(ns) = &s.settings.note_styles {
        for style in &ns.styles {
            let sid_toggle = style.id.clone();
            let sid_choose = style.id.clone();
            let sid_action = style.id.clone();
            let sname_del = style.name.clone();
            let style_for_edit = style.clone();
            let is_builtin = style.kind == NoteStyleKind::Builtin;
            let is_enabled = style.enabled;
            let is_editing = s.settings.editing_prompt_id.as_deref() == Some(style.id.as_str());

            list_card = list_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(t.r_sm())
                    .fill(if is_editing {
                        t.accent_soft
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .border(t.hair, if is_editing { t.accent } else { rune::Color::TRANSPARENT })
                    .items_center()
                    .gap(6.0)
                    .flex_wrap()
                    .child(text(&style.name).font(t.body_medium()).color(t.text).w(100.0))
                    .child(
                        text(&style.description)
                            .font(t.caption())
                            .color(t.text_muted)
                            .grow(1.0)
                            .min_w(120.0)
                            .truncate(),
                    )
                    .child(theme::pill(
                        t,
                        if is_builtin { "内置" } else { "自定义" },
                        if is_builtin { t.info } else { t.accent_text },
                        if is_builtin { t.info_soft } else { t.accent_soft },
                    ))
                    .child(if repair_style && is_enabled {
                        theme::action_btn(t, &format!("style-use-{}", style.id), "用于提炼",
                            false, false, move |s: &mut AppState, _| s.choose_style(&sid_choose))
                    } else { rune::el().w(0.0) })
                    .child(theme::action_btn(
                        t,
                        &format!("style-edit-{}", style.id),
                        if is_editing { "编辑中" } else { "编辑" },
                        false,
                        false,
                        move |s: &mut AppState, _| {
                            s.settings.editing_prompt_id = Some(style_for_edit.id.clone());
                            s.settings.editing_prompt_is_builtin =
                                style_for_edit.kind == NoteStyleKind::Builtin;
                            s.settings
                                .prompt_name_input
                                .replace_text(&style_for_edit.name);
                            s.settings
                                .prompt_desc_input
                                .replace_text(&style_for_edit.description);
                            s.settings
                                .prompt_body_input
                                .replace_text(&style_for_edit.prompt);
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        &format!("style-toggle-{}", style.id),
                        if is_enabled { "已启用" } else { "已停用" },
                        false,
                        false,
                        move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                s.settings.style_saves += 1;
                                d.set_note_style_enabled(
                                    sid_toggle.clone(),
                                    !is_enabled,
                                    revision,
                                );
                            }
                        },
                    ))
                    .child(if is_builtin {
                        theme::action_btn(
                            t,
                            &format!("style-restore-{}", style.id),
                            "恢复默认",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    s.settings.style_saves += 1;
                                    d.restore_builtin_style(sid_action.clone(), revision);
                                }
                            },
                        )
                    } else {
                        theme::danger_btn(
                            t,
                            &format!("style-del-{}", style.id),
                            "删除",
                            move |s: &mut AppState, _| {
                                s.request_confirm(ConfirmAction::DeleteCustomStyle {
                                    id: sid_action.clone(),
                                    name: sname_del.clone(),
                                    revision,
                                });
                            },
                        )
                    }),
            );
            if is_editing {
                if let Some(panel) = editor.take() {
                    list_card = list_card.child(panel);
                }
            }
        }
    } else {
        for (id, name, desc) in s.available_note_styles() {
            list_card = list_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .child(text(&name).font(t.body_medium()).color(t.text).w(100.0))
                    .child(
                        text(&desc)
                            .font(t.caption())
                            .color(t.text_muted)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(theme::pill(t, &id, t.text_secondary, t.bg_active)),
            );
        }
    }

    if let Some(panel) = editor {
        list_card = list_card.child(panel);
    }
    list_card
}

fn prompt_editor(s: &AppState, t: Tokens, revision: u64) -> El {
    let editing_id = s.settings.editing_prompt_id.clone();
    let is_editing = editing_id.is_some();
    let is_editing_builtin = s.settings.editing_prompt_is_builtin;
    let edit_header = if is_editing {
        if is_editing_builtin {
            "编辑内置风格提示词"
        } else {
            "编辑自定义风格提示词"
        }
    } else {
        "新增自定义风格"
    };

    let mut editor_actions = row().w_full().flex_wrap().justify_end().gap(8.0);
    if is_editing {
        if is_editing_builtin {
            let id_def = editing_id.clone().unwrap_or_default();
            editor_actions = editor_actions.child(theme::action_btn(
                t,
                "prompt-load-default",
                "加载内置默认",
                false,
                false,
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.load_builtin_note_style_default(id_def.clone());
                    } else {
                        s.push_toast("演示模式下跳过读取默认模板", false);
                    }
                },
            ));
        }
        editor_actions = editor_actions.child(theme::action_btn(
            t,
            "prompt-cancel-edit",
            "取消编辑",
            false,
            false,
            |s: &mut AppState, _| s.settings.clear_prompt_editor(),
        ));
    }

    editor_actions = editor_actions.child(theme::action_btn(
        t,
        if is_editing {
            "prompt-save-btn"
        } else {
            "prompt-create-btn"
        },
        if is_editing {
            "保存修改"
        } else {
            "创建风格"
        },
        true,
        false,
        move |s: &mut AppState, _| {
            let name = s.settings.prompt_name_input.text.trim().to_string();
            let desc = s.settings.prompt_desc_input.text.trim().to_string();
            let body = s.settings.prompt_body_input.text.trim().to_string();
            if name.is_empty() || body.is_empty() {
                s.push_toast("请填写风格名称与提示词正文", true);
                return;
            }
            if let Some(id) = s.settings.editing_prompt_id.clone() {
                if let Some(d) = s.dispatcher() {
                    s.settings.style_saves += 1;
                    d.update_note_style(
                        id,
                        UpdateNoteStylePatch {
                            name: Some(name),
                            description: Some(desc),
                            prompt: Some(body),
                        },
                        revision,
                    );
                    s.settings.clear_prompt_editor();
                } else {
                    if let Some(ns) = &mut s.settings.note_styles {
                        if let Some(st) = ns.styles.iter_mut().find(|item| item.id == id) {
                            st.name = name;
                            st.description = desc;
                            st.prompt = body;
                            ns.revision += 1;
                        }
                    }
                    s.settings.clear_prompt_editor();
                    s.push_toast("已保存风格提示词修改", false);
                }
            } else if let Some(d) = s.dispatcher() {
                s.settings.style_saves += 1;
                d.save_note_style(name, desc, body, revision);
                s.settings.clear_prompt_editor();
            } else {
                s.push_toast(format!("已提交创建风格：{name}"), false);
            }
        },
    ));

    theme::card(t)
        .w_full()
        .child(text(edit_header).font(t.section_title()).color(t.text))
        .child(text("风格名称").font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.prompt_name_input)
                .width(None)
                .placeholder("风格名称")
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_name_input)
                .build(t.kit),
        )
        .child(text("说明").font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.prompt_desc_input)
                .width(None)
                .placeholder("一句话说明")
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_desc_input)
                .build(t.kit),
        )
        .child(text("系统提示词").font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextArea::new(&s.settings.prompt_body_input)
                .width(None)
                .placeholder("输入系统提示词正文（保持“仅依据转写事实”安全边界）")
                .auto_grow(4, 12)
                .max_height(280.0)
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_body_input)
                .build(t.kit),
        )
        .child(editor_actions)
}
