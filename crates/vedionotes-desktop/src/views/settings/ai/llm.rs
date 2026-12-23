//! LLM summary provider catalog (116 providers / 3,926 searchable models),
//! saved summary profile manager, custom profile editor, base URL override,
//! discovered model picker, and explicit transient credential reveal.

use rune::{El, ScrollSpec, col, row, text};
use vedionotes_core::domain::SecretInput;
use vedionotes_core::profiles::{SummaryProfile, SummaryProviderKind};

use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let search = s.settings.catalog_search.text.trim().to_lowercase();
    let matched_providers: Vec<_> = s
        .settings
        .catalog
        .iter()
        .filter(|p| {
            search.is_empty()
                || p.display_name.to_lowercase().contains(&search)
                || p.id.to_lowercase().contains(&search)
        })
        .collect();

    let total_providers = s.settings.catalog.len();
    let total_models: usize = s.settings.catalog.iter().map(|p| p.models.len()).sum();
    let matched_prov_count = matched_providers.len();
    let search_for_prov = search.clone();

    let list_col = if matched_prov_count == 0 {
        col().w_full().padding(8.0).child(
            text(if s.settings.catalog.is_empty() {
                "目录正在后台解压加载（116 家服务商 / 3,926 个模型）。"
            } else {
                "无匹配的服务商，请调整搜索关键词。"
            })
            .font(t.caption())
            .color(t.text_muted)
            .wrap(),
        )
    } else {
        col()
            .key("catalog-provider-virtual-list")
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                matched_prov_count,
                40.0,
                move |st: &AppState, idx| {
                    let q = search_for_prov.as_str();
                    let id = st
                        .settings
                        .catalog
                        .iter()
                        .filter(|p| {
                            q.is_empty()
                                || p.display_name.to_lowercase().contains(q)
                                || p.id.to_lowercase().contains(q)
                        })
                        .nth(idx)
                        .map(|p| p.id.as_str())
                        .unwrap_or("missing");
                    format!("cat-prov-{id}").into()
                },
                {
                    let q_owned = search.clone();
                    move |st: &AppState, idx| {
                        let q = q_owned.as_str();
                        let Some(p) = st
                            .settings
                            .catalog
                            .iter()
                            .filter(|p| {
                                q.is_empty()
                                    || p.display_name.to_lowercase().contains(q)
                                    || p.id.to_lowercase().contains(q)
                            })
                            .nth(idx)
                        else {
                            return row().h(40.0);
                        };
                        let selected =
                            st.settings.selected_catalog_provider.as_deref() == Some(&p.id);
                        let pid = p.id.clone();
                        let first_model = p.models.first().map(|m| m.id.clone());
                        row()
                            .w_full()
                            .h(36.0)
                            .px(10.0)
                            .radius(t.r_sm())
                            .fill(if selected {
                                t.accent_soft
                            } else {
                                rune::Color::TRANSPARENT
                            })
                            .border(
                                t.hair,
                                if selected {
                                    t.accent.alpha(0.6)
                                } else {
                                    rune::Color::TRANSPARENT
                                },
                            )
                            .hover_fill(if selected { t.accent_soft } else { t.bg_hover })
                            .focusable(true)
                            .on_press(move |s: &mut AppState| {
                                s.settings.selected_catalog_provider = Some(pid.clone());
                                s.settings.selected_catalog_model = first_model.clone();
                                s.settings.catalog_model_search.clear();
                                s.settings.catalog_base_url_override.clear();
                                s.settings.custom_model_input.clear();
                            })
                            .items_center()
                            .gap(8.0)
                            .child(
                                text(&p.display_name)
                                    .font(t.body_medium())
                                    .color(if selected { t.accent } else { t.text })
                                    .truncate()
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(theme::pill(
                                t,
                                &format!("{}", p.models.len()),
                                t.text_muted,
                                t.bg_active,
                            ))
                    }
                },
            )
    };

    let detail = if let Some(pid) = &s.settings.selected_catalog_provider {
        if let Some(prov) = s.settings.catalog.iter().find(|p| &p.id == pid) {
            let model_q = s.settings.catalog_model_search.text.trim().to_lowercase();
            let matched_count = prov
                .models
                .iter()
                .filter(|m| {
                    model_q.is_empty()
                        || m.id.to_lowercase().contains(&model_q)
                        || m.name.to_lowercase().contains(&model_q)
                })
                .count();

            let pid_key = prov.id.clone();
            let mq_key = model_q.clone();
            let pid_row = prov.id.clone();
            let mq_row = model_q.clone();
            let model_list = if matched_count == 0 {
                col().w_full().padding(10.0).child(
                    text("无匹配模型，可调整筛选关键词或直接输入自定义模型 ID。")
                        .font(t.caption())
                        .color(t.text_muted),
                )
            } else {
                col()
                    .key("catalog-model-virtual-list")
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        matched_count,
                        32.0,
                        move |st: &AppState, idx| {
                            let id = st
                                .settings
                                .catalog
                                .iter()
                                .find(|p| p.id == pid_key)
                                .and_then(|p| {
                                    p.models
                                        .iter()
                                        .filter(|m| {
                                            mq_key.is_empty()
                                                || m.id.to_lowercase().contains(&mq_key)
                                                || m.name.to_lowercase().contains(&mq_key)
                                        })
                                        .nth(idx)
                                })
                                .map(|m| m.id.as_str())
                                .unwrap_or("missing");
                            format!("cat-model-{id}").into()
                        },
                        move |st: &AppState, idx| {
                            let Some(m) = st
                                .settings
                                .catalog
                                .iter()
                                .find(|p| p.id == pid_row)
                                .and_then(|p| {
                                    p.models
                                        .iter()
                                        .filter(|m| {
                                            mq_row.is_empty()
                                                || m.id.to_lowercase().contains(&mq_row)
                                                || m.name.to_lowercase().contains(&mq_row)
                                        })
                                        .nth(idx)
                                })
                            else {
                                return row().h(32.0);
                            };
                            let mid = m.id.clone();
                            let active_m =
                                st.settings.selected_catalog_model.as_deref() == Some(&m.id);
                            row()
                                .role("button")
                                .label(&m.id)
                                .w_full()
                                .h(28.0)
                                .px(10.0)
                                .radius(t.r_sm())
                                .items_center()
                                .gap(8.0)
                                .fill(if active_m {
                                    t.accent_soft
                                } else {
                                    rune::Color::TRANSPARENT
                                })
                                .border(
                                    t.hair,
                                    if active_m {
                                        t.accent.alpha(0.6)
                                    } else {
                                        rune::Color::TRANSPARENT
                                    },
                                )
                                .hover_fill(if active_m { t.accent_soft } else { t.bg_hover })
                                .focusable(true)
                                .on_press(move |s: &mut AppState| {
                                    s.settings.selected_catalog_model = Some(mid.clone());
                                })
                                .child(
                                    text(&m.id)
                                        .font(t.mono())
                                        .color(if active_m { t.accent } else { t.text })
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(
                                    text(&m.name)
                                        .font(t.caption())
                                        .color(t.text_muted)
                                        .truncate(),
                                )
                        },
                    )
            };

            let active_profile_id = s.active_summary_profile().map(|p| p.id.clone());
            let test_btn_disabled = active_profile_id.is_none();
            let pid_save = prov.id.clone();
            let active_id_test = active_profile_id.clone();
            let active_id_disc = active_profile_id.clone();

            let mut card = theme::card(t)
                .grow(1.0)
                .min_w(0.0)
                .child(text(&prov.display_name).font(t.section_title()).color(t.text))
                .child(theme::kv_row(
                    t,
                    "协议类型",
                    theme::protocol_label(prov.protocol),
                    false,
                ))
                .child(theme::kv_row(t, "默认端点", &prov.base_url, true))
                .child(theme::kv_row(
                    t,
                    "当前模型",
                    s.settings
                        .selected_catalog_model
                        .as_deref()
                        .unwrap_or("请选择模型"),
                    true,
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            col().grow(1.0).min_w(0.0).child(
                                rune_kit::TextInput::new(&s.settings.catalog_model_search)
                                    .width(None)
                                    .placeholder("筛选该服务商下的全部模型…")
                                    .on_edit(|s: &mut AppState| &mut s.settings.catalog_model_search)
                                    .build(t.kit),
                            ),
                        )
                        .child(theme::pill(
                            t,
                            &format!("共 {matched_count} 模型"),
                            t.text_muted,
                            t.bg_active,
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .h(184.0)
                        .min_h(0.0)
                        .radius(t.r_sm())
                        .border(t.hair, t.border_subtle)
                        .fill(t.bg_input)
                        .clip_rounded(t.r_sm())
                        .padding(4.0)
                        .scroll(ScrollSpec::default())
                        .child(model_list),
                )
                .child(
                    rune_kit::TextInput::new(&s.settings.catalog_base_url_override)
                        .width(None)
                        .placeholder("可选：自定义 Base URL 覆盖默认端点（留空使用官方地址）")
                        .on_edit(|s: &mut AppState| &mut s.settings.catalog_base_url_override)
                        .build(t.kit),
                )
                .child(
                    rune_kit::TextInput::new(&s.settings.custom_model_input)
                        .width(None)
                        .placeholder("可选：覆盖为自定义模型 ID")
                        .on_edit(|s: &mut AppState| &mut s.settings.custom_model_input)
                        .build(t.kit),
                )
                .child(
                    rune_kit::TextInput::new(&s.settings.catalog_api_key)
                        .width(None)
                        .secure()
                        .placeholder("API Key（保存时原子写入系统凭据库）")
                        .on_edit(|s: &mut AppState| &mut s.settings.catalog_api_key)
                        .build(t.kit),
                );

            if let Some(msg) = &s.settings.profile_test_status {
                let ok = s.settings.profile_test_ok.unwrap_or(false);
                card = card.child(
                    text(msg)
                        .font(t.caption())
                        .color(if ok { t.ok } else { t.err })
                        .wrap(),
                );
            }

            if !s.settings.discovered_models.is_empty() {
                let disc_count = s.settings.discovered_models.len();
                let disc_vlist = col()
                    .key("discovered-models-virtual-list")
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        disc_count,
                        30.0,
                        |st: &AppState, idx| {
                            let dm = st
                                .settings
                                .discovered_models
                                .get(idx)
                                .map(String::as_str)
                                .unwrap_or("missing");
                            format!("disc-model-{dm}").into()
                        },
                        move |st: &AppState, idx| {
                            let Some(dm) = st.settings.discovered_models.get(idx) else {
                                return row().h(30.0);
                            };
                            let dm_id = dm.clone();
                            let active = st.settings.custom_model_input.text == *dm;
                            row()
                                .role("button")
                                .label(dm)
                                .w_full()
                                .h(26.0)
                                .px(10.0)
                                .radius(t.r_sm())
                                .items_center()
                                .fill(if active {
                                    t.accent_soft
                                } else {
                                    rune::Color::TRANSPARENT
                                })
                                .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                                .focusable(true)
                                .on_press(move |s: &mut AppState| {
                                    s.settings.custom_model_input.replace_text(&dm_id);
                                    s.settings.selected_catalog_model = Some(dm_id.clone());
                                })
                                .child(
                                    text(dm)
                                        .font(t.mono())
                                        .color(if active { t.accent } else { t.text })
                                        .truncate(),
                                )
                        },
                    );
                card = card.child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(format!("已发现 {disc_count} 个可用模型（点击填入）："))
                                .font(t.caption())
                                .color(t.text_secondary),
                        )
                        .child(
                            col()
                                .w_full()
                                .h(120.0)
                                .min_h(0.0)
                                .radius(t.r_sm())
                                .border(t.hair, t.border_subtle)
                                .fill(t.bg_input)
                                .clip_rounded(t.r_sm())
                                .padding(4.0)
                                .scroll(ScrollSpec::default())
                                .child(disc_vlist),
                        ),
                );
            }

            card.child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(theme::action_btn(
                        t,
                        "ai-discover-models",
                        "发现模型",
                        false,
                        test_btn_disabled,
                        move |s: &mut AppState, _| {
                            if let (Some(id), Some(d)) = (active_id_disc.clone(), s.dispatcher()) {
                                d.discover_models(id);
                            }
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        "ai-test-profile",
                        "连接测试",
                        false,
                        test_btn_disabled,
                        move |s: &mut AppState, _| {
                            if let (Some(id), Some(d)) = (active_id_test.clone(), s.dispatcher()) {
                                d.test_profile("summary", id);
                            }
                        },
                    ))
                    .child(theme::action_btn(
                        t,
                        "ai-save-activate",
                        "保存并启用",
                        true,
                        false,
                        move |s: &mut AppState, _| {
                            let custom = s.settings.custom_model_input.text.trim().to_string();
                            let model = if !custom.is_empty() {
                                custom
                            } else {
                                s.settings
                                    .selected_catalog_model
                                    .clone()
                                    .unwrap_or_default()
                            };
                            if model.is_empty() {
                                s.push_toast("请先选择或输入模型 ID", true);
                                return;
                            }
                            let url_override = {
                                let v = s.settings.catalog_base_url_override.text.trim();
                                (!v.is_empty()).then(|| v.to_string())
                            };
                            let key = s.settings.catalog_api_key.text.trim().to_string();
                            if let Some(d) = s.dispatcher() {
                                d.save_and_activate_catalog(
                                    pid_save.clone(),
                                    model,
                                    url_override,
                                    key,
                                );
                                s.settings.catalog_api_key.clear();
                            } else {
                                s.push_toast("配置已保存并切换为当前总结服务", false);
                            }
                        },
                    )),
            )
        } else {
            theme::card(t)
                .grow(1.0)
                .child(text("请选择左侧服务商").font(t.caption()).color(t.text_muted))
        }
    } else {
        theme::card(t)
            .grow(1.0)
            .child(text("请选择左侧服务商").font(t.caption()).color(t.text_muted))
    };

    let mut saved_card = theme::card(t)
        .w_full()
        .child(text("已保存的总结配置档").font(t.section_title()).color(t.text));
    if let Some(profs) = &s.settings.profiles {
        if profs.summary_profiles.is_empty() {
            saved_card = saved_card.child(
                text("尚未保存任何总结配置档，可在上方目录或下方自定义表单中创建。")
                    .font(t.caption())
                    .color(t.text_muted),
            );
        } else {
            for sp in &profs.summary_profiles {
                let is_active = profs.active_summary_profile_id.as_deref() == Some(&sp.id);
                let sp_edit = sp.clone();
                let sp_act = sp.id.clone();
                let sp_rev = sp.id.clone();
                let sp_rev_name = sp.name.clone();
                let sp_del = sp.id.clone();
                let sp_del_name = sp.name.clone();
                let is_revealed = s.settings.revealed_secret_label.as_deref()
                    == Some(&format!("{} API Key", sp.name));
                saved_card = saved_card.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .radius(t.r_sm())
                        .fill(if is_active {
                            t.accent_soft
                        } else {
                            t.bg_elevated
                        })
                        .border(t.hair, if is_active { t.accent } else { t.border_subtle })
                        .items_center()
                        .gap(6.0)
                        .flex_wrap()
                        .child(theme::status_dot(
                            if is_active { t.ok } else { t.text_muted },
                            6.0,
                        ))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(160.0)
                                .child(text(&sp.name).font(t.body_medium()).color(t.text))
                                .child(
                                    text(format!("{} · {}", sp.model, sp.base_url))
                                        .font(t.mono())
                                        .color(t.text_muted)
                                        .truncate(),
                                ),
                        )
                        .child(theme::action_btn(
                            t,
                            &format!("sum-reveal-{}", sp.id),
                            if is_revealed { "隐藏密钥" } else { "显示密钥" },
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                if is_revealed {
                                    s.settings.clear_revealed_secret();
                                } else if let Some(d) = s.dispatcher() {
                                    d.reveal_summary_credential(
                                        sp_rev.clone(),
                                        format!("{sp_rev_name} API Key"),
                                    );
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("sum-edit-{}", sp.id),
                            "编辑",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                s.settings.editing_summary_id = Some(sp_edit.id.clone());
                                s.settings.summary_provider_kind = match sp_edit.provider {
                                    SummaryProviderKind::OpenAiCompatible => 0,
                                    SummaryProviderKind::DeepSeek => 1,
                                    SummaryProviderKind::Mimo => 2,
                                    SummaryProviderKind::OpenAiResponses => 3,
                                    SummaryProviderKind::Anthropic => 4,
                                    SummaryProviderKind::Google => 5,
                                };
                                s.settings.summary_name_input.replace_text(&sp_edit.name);
                                s.settings
                                    .summary_base_url_input
                                    .replace_text(&sp_edit.base_url);
                                s.settings.summary_model_input.replace_text(&sp_edit.model);
                                s.settings.summary_api_key_input.clear();
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("sum-use-{}", sp.id),
                            if is_active { "使用中" } else { "启用" },
                            is_active,
                            is_active,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.set_active_profile("summary", sp_act.clone());
                                }
                            },
                        ))
                        .child(theme::danger_btn(
                            t,
                            &format!("sum-del-{}", sp.id),
                            "删除",
                            move |s: &mut AppState, _| {
                                s.request_confirm(ConfirmAction::DeleteProfile {
                                    profile_type: "summary",
                                    profile_id: sp_del.clone(),
                                    name: sp_del_name.clone(),
                                });
                            },
                        )),
                );
            }
        }
    }

    if let (Some(lbl), Some(val)) = (
        &s.settings.revealed_secret_label,
        &s.settings.revealed_secret_value,
    ) {
        let val_copy = val.clone();
        saved_card = saved_card.child(
            row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(t.warn_soft)
                .border(t.hair, t.warn.alpha(0.4))
                .items_center()
                .gap(8.0)
                .child(text(format!("{lbl}（仅当前内存临时显示）：")).font(t.caption()).color(t.warn))
                .child(text(val).font(t.mono()).color(t.text).grow(1.0).truncate())
                .child(theme::action_btn(
                    t,
                    "secret-copy-btn",
                    "复制(30s清空)",
                    false,
                    false,
                    move |s: &mut AppState, tx: &mut rune::Tx| {
                        let _ = tx.copy_secret(
                            val_copy.clone(),
                            std::time::Duration::from_secs(30),
                        );
                        s.push_toast("密钥已复制，将在 30 秒后自动清除剪贴板", false);
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "secret-hide-btn",
                    "隐藏",
                    false,
                    false,
                    |s: &mut AppState, _| s.settings.clear_revealed_secret(),
                )),
        );
    }

    let kind_labels = ["OpenAI 兼容", "DeepSeek", "MiMo", "Responses", "Anthropic", "Google"];
    let editing_sum = s.settings.editing_summary_id.is_some();
    let mut custom_editor = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(
                    text(if editing_sum {
                        "编辑总结配置档"
                    } else {
                        "自定义总结服务配置档"
                    })
                    .font(t.section_title())
                    .color(t.text)
                    .grow(1.0),
                )
                .child(theme::segmented_tabs(
                    t,
                    "sum-kind-picker",
                    &kind_labels,
                    s.settings.summary_provider_kind.min(5),
                    |s: &mut AppState, idx, _| s.settings.summary_provider_kind = idx,
                )),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.summary_name_input)
                .width(None)
                .placeholder("配置档名称（如：本地 Ollama / 内网代理）")
                .on_edit(|s: &mut AppState| &mut s.settings.summary_name_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.summary_base_url_input)
                .width(None)
                .placeholder("Base URL（如 https://api.openai.com/v1 或 http://127.0.0.1:11434/v1）")
                .on_edit(|s: &mut AppState| &mut s.settings.summary_base_url_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.summary_model_input)
                .width(None)
                .placeholder("模型 ID（如 deepseek-chat / qwen2.5:14b）")
                .on_edit(|s: &mut AppState| &mut s.settings.summary_model_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.summary_api_key_input)
                .width(None)
                .secure()
                .placeholder("API Key（留空则保持原凭据不变）")
                .on_edit(|s: &mut AppState| &mut s.settings.summary_api_key_input)
                .build(t.kit),
        );

    let mut editor_btns = row().w_full().justify_end().gap(8.0);
    if editing_sum {
        editor_btns = editor_btns.child(theme::action_btn(
            t,
            "sum-cancel-edit",
            "取消编辑",
            false,
            false,
            |s: &mut AppState, _| s.settings.clear_summary_editor(),
        ));
    }
    editor_btns = editor_btns.child(theme::action_btn(
        t,
        "sum-save-btn",
        if editing_sum { "保存修改" } else { "创建并保存" },
        true,
        false,
        |s: &mut AppState, _| {
            let name = s.settings.summary_name_input.text.trim().to_string();
            let base_url = s.settings.summary_base_url_input.text.trim().to_string();
            let model = s.settings.summary_model_input.text.trim().to_string();
            if name.is_empty() || base_url.is_empty() || model.is_empty() {
                s.push_toast("请完整填写配置档名称、Base URL 与模型 ID", true);
                return;
            }
            let provider = match s.settings.summary_provider_kind {
                1 => SummaryProviderKind::DeepSeek,
                2 => SummaryProviderKind::Mimo,
                3 => SummaryProviderKind::OpenAiResponses,
                4 => SummaryProviderKind::Anthropic,
                5 => SummaryProviderKind::Google,
                _ => SummaryProviderKind::OpenAiCompatible,
            };
            let key = s.settings.summary_api_key_input.text.trim().to_string();
            let cred = (!key.is_empty()).then_some(SecretInput::Bearer { api_key: key });
            let id = s
                .settings
                .editing_summary_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            let profile = SummaryProfile {
                id,
                name,
                provider,
                catalog_provider_id: None,
                base_url,
                model,
                enabled: true,
                built_in: false,
            };
            if let Some(d) = s.dispatcher() {
                d.save_summary_profile(profile, cred);
                s.settings.clear_summary_editor();
            } else {
                s.push_toast("演示模式下跳过保存自定义总结配置档", false);
            }
        },
    ));
    custom_editor = custom_editor.child(editor_btns);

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
                        .child(text("内置标准协议模型目录").font(t.section_title()).color(t.text).grow(1.0))
                        .child(theme::pill(
                            t,
                            &format!("{total_providers} 服务商 · {total_models} 模型"),
                            t.accent,
                            t.accent_soft,
                        )),
                )
                .child(
                    rune_kit::TextInput::new(&s.settings.catalog_search)
                        .width(None)
                        .placeholder("搜索服务商名称或 ID…")
                        .on_edit(|s: &mut AppState| &mut s.settings.catalog_search)
                        .build(t.kit),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(t.s4())
                .child(
                    theme::card(t)
                        .w(280.0)
                        .h(460.0)
                        .padding(t.s2())
                        .child(
                            col()
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .clip_rounded(t.r_sm())
                                .scroll(ScrollSpec::default())
                                .child(list_col),
                        ),
                )
                .child(detail),
        )
        .child(saved_card)
        .child(custom_editor)
}
