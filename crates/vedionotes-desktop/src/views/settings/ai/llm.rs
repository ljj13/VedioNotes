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

    let mut list_col = col().w_full().gap(4.0);
    if matched_providers.is_empty() {
        list_col = list_col.child(
            text(if s.settings.catalog.is_empty() {
                "目录正在后台解压加载（models-dev-standard.json.gz，116 家服务商 / 3,926 个模型）。"
            } else {
                "无匹配的服务商，请调整搜索关键词。"
            })
            .font(t.caption())
            .color(t.text_muted)
            .wrap(),
        );
    } else {
        for p in matched_providers.into_iter().take(60) {
            let selected = s.settings.selected_catalog_provider.as_deref() == Some(&p.id);
            let pid = p.id.clone();
            let first_model = p.models.first().map(|m| m.id.clone());
            list_col = list_col.child(
                row()
                    .key(format!("cat-prov-{}", p.id))
                    .role("button")
                    .label(&p.display_name)
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(t.r_sm())
                    .fill(if selected {
                        t.accent_soft
                    } else {
                        t.bg_elevated
                    })
                    .border(t.hair, if selected { t.accent } else { t.border_subtle })
                    .hover_fill(if selected {
                        t.accent_soft
                    } else {
                        t.bg_hover
                    })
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
                            .truncate(),
                    )
                    .child(rune::el().grow(1.0))
                    .child(theme::pill(
                        t,
                        &format!("{} 模型", p.models.len()),
                        t.text_muted,
                        t.bg_active,
                    )),
            );
        }
    }

    let detail = if let Some(pid) = &s.settings.selected_catalog_provider {
        if let Some(prov) = s.settings.catalog.iter().find(|p| &p.id == pid) {
            let model_q = s.settings.catalog_model_search.text.trim().to_lowercase();
            let filtered_models: Vec<_> = prov
                .models
                .iter()
                .filter(|m| {
                    model_q.is_empty()
                        || m.id.to_lowercase().contains(&model_q)
                        || m.name.to_lowercase().contains(&model_q)
                })
                .collect();
            let matched_count = filtered_models.len();

            let mut model_chips = row().w_full().gap(6.0).flex_wrap();
            for m in filtered_models.into_iter().take(24) {
                let mid = m.id.clone();
                let active_m = s.settings.selected_catalog_model.as_deref() == Some(&m.id);
                model_chips = model_chips.child(theme::action_btn(
                    t,
                    &format!("cat-model-{}", m.id),
                    &m.id,
                    active_m,
                    false,
                    move |s: &mut AppState, _| {
                        s.settings.selected_catalog_model = Some(mid.clone());
                    },
                ));
            }

            let active_profile_id = s.active_summary_profile().map(|p| p.id.clone());
            let test_btn_disabled = active_profile_id.is_none();
            let pid_save = prov.id.clone();
            let active_id_test = active_profile_id.clone();
            let active_id_disc = active_profile_id.clone();

            let mut card = theme::card(t)
                .grow(1.0)
                .min_w(0.0)
                .child(text(&prov.display_name).font(t.section_title()).color(t.text))
                .child(theme::kv_row(t, "协议类型", &format!("{:?}", prov.protocol), true))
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
                                    .placeholder("筛选该服务商下的模型…")
                                    .on_edit(|s: &mut AppState| &mut s.settings.catalog_model_search)
                                    .build(t.kit),
                            ),
                        )
                        .child(theme::pill(
                            t,
                            &format!("显示 {}/{}", matched_count.min(24), matched_count),
                            t.text_muted,
                            t.bg_active,
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .h(148.0)
                        .min_h(0.0)
                        .clip_rounded(t.r_sm())
                        .scroll(ScrollSpec::default())
                        .child(model_chips),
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
                let mut disc_row = row().w_full().gap(6.0).flex_wrap();
                for dm in s.settings.discovered_models.iter().take(20) {
                    let dm_id = dm.clone();
                    disc_row = disc_row.child(theme::action_btn(
                        t,
                        &format!("disc-model-{dm}"),
                        dm,
                        s.settings.custom_model_input.text == *dm,
                        false,
                        move |s: &mut AppState, _| {
                            s.settings.custom_model_input.replace_text(&dm_id);
                            s.settings.selected_catalog_model = Some(dm_id.clone());
                        },
                    ));
                }
                card = card.child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(
                            text(format!(
                                "已发现 {} 个可用模型（点击填入）：",
                                s.settings.discovered_models.len()
                            ))
                            .font(t.caption())
                            .color(t.text_secondary),
                        )
                        .child(disc_row),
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
                        .w(300.0)
                        .max_h(440.0)
                        .child(
                            col()
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .scroll(ScrollSpec::default())
                                .child(list_col),
                        ),
                )
                .child(detail),
        )
        .child(saved_card)
        .child(custom_editor)
}
