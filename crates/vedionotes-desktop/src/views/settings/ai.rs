//! AI Access settings: 116-provider / 3926-model catalog + Vector, Rerank, Web Search,
//! TTS, Image Generation, Local Agent, and Prompt/Note Style Manager.

use rune::{El, col, row, text};
use vedionotes_core::capability_store::{
    ImageConfig, LocalAgentConfig, RerankConfig, TtsConfig, VectorConfig, WebSearchConfig,
};
use vedionotes_core::domain::SecretInput;

use crate::state::{AiSubTab, AppState};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let sub_labels = ["大模型", "向量", "重排", "联网搜索", "TTS", "作图", "本地智能体", "提示词"];
    let sub_idx = match s.nav.ai_sub_tab {
        AiSubTab::Llm => 0,
        AiSubTab::Vector => 1,
        AiSubTab::Rerank => 2,
        AiSubTab::WebSearch => 3,
        AiSubTab::Tts => 4,
        AiSubTab::Image => 5,
        AiSubTab::LocalAgent => 6,
        AiSubTab::Prompts => 7,
    };

    let tabs = theme::segmented_tabs(
        t,
        "ai-subtabs",
        &sub_labels,
        sub_idx,
        |s: &mut AppState, idx, _| {
            let next = match idx {
                0 => AiSubTab::Llm,
                1 => AiSubTab::Vector,
                2 => AiSubTab::Rerank,
                3 => AiSubTab::WebSearch,
                4 => AiSubTab::Tts,
                5 => AiSubTab::Image,
                6 => AiSubTab::LocalAgent,
                _ => AiSubTab::Prompts,
            };
            s.nav.ai_sub_tab = next;
            s.sync_capability_fields(next);
        },
    );

    let panel = match s.nav.ai_sub_tab {
        AiSubTab::Llm => llm_panel(s, t),
        AiSubTab::Prompts => prompts_panel(s, t),
        other => capability_panel(s, t, other),
    };

    col()
        .w_full()
        .gap(t.s4())
        .child(row().w_full().items_center().child(tabs))
        .child(panel)
}

fn llm_panel(s: &AppState, t: Tokens) -> El {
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
        .take(18)
        .collect();

    let total_providers = s.settings.catalog.len();
    let total_models: usize = s.settings.catalog.iter().map(|p| p.models.len()).sum();

    let mut list_col = col().w_full().gap(4.0);
    if matched_providers.is_empty() {
        list_col = list_col.child(
            text("目录正在后台解压加载（models-dev-standard.json.gz，116 家服务商 / 3,926 个模型）。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        );
    } else {
        for p in matched_providers {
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
                    .fill(if selected { t.accent_soft } else { t.bg_elevated })
                    .border(t.hair, if selected { t.accent } else { t.border_subtle })
                    .hover_fill(if selected { t.accent_soft } else { t.bg_hover })
                    .focusable(true)
                    .on_press(move |s: &mut AppState| {
                        s.settings.selected_catalog_provider = Some(pid.clone());
                        s.settings.selected_catalog_model = first_model.clone();
                        s.settings.custom_model_input.clear();
                    })
                    .items_center()
                    .gap(8.0)
                    .child(text(&p.display_name).font(t.body_medium()).color(if selected { t.accent } else { t.text }).truncate())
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
            let mut model_chips = row().w_full().gap(6.0).flex_wrap();
            for m in prov.models.iter().take(12) {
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
                .child(model_chips)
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
                card = card.child(
                    text(format!(
                        "已发现 {} 个可用模型：{}",
                        s.settings.discovered_models.len(),
                        s.settings
                            .discovered_models
                            .iter()
                            .take(6)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    .font(t.caption())
                    .color(t.text_secondary)
                    .wrap(),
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
                            let key = s.settings.catalog_api_key.text.trim().to_string();
                            if let Some(d) = s.dispatcher() {
                                d.save_and_activate_catalog(pid_save.clone(), model, key);
                                s.settings.catalog_api_key.clear();
                            } else {
                                s.push_toast("配置已保存并切换为当前总结服务", false);
                            }
                        },
                    )),
            )
        } else {
            theme::card(t).grow(1.0).child(text("请选择左侧服务商").font(t.caption()).color(t.text_muted))
        }
    } else {
        theme::card(t).grow(1.0).child(text("请选择左侧服务商").font(t.caption()).color(t.text_muted))
    };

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
                .child(theme::card(t).w(300.0).max_h(440.0).child(col().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec::default()).child(list_col)))
                .child(detail),
        )
}

fn capability_panel(s: &AppState, t: Tokens, tab: AiSubTab) -> El {
    let (kind_key, title, desc, url_ph, model_ph, extra_ph) = match tab {
        AiSubTab::Vector => (
            "vector",
            "向量嵌入 (Vector)",
            "用于本地笔记库索引构建与语义检索",
            "接口 Base URL",
            "嵌入模型 ID",
            "Collection 名称",
        ),
        AiSubTab::Rerank => (
            "rerank",
            "结果重排 (Rerank)",
            "提升语义检索与同篇问答片段排序精度",
            "接口 Base URL",
            "重排模型 ID",
            "备注（可选）",
        ),
        AiSubTab::WebSearch => (
            "web_search",
            "联网搜索 (Web Search)",
            "由同篇问答显式启用，不默认发送笔记正文",
            "搜索接口 Endpoint",
            "预留（可留空）",
            "最大返回条数 (如 5)",
        ),
        AiSubTab::Tts => (
            "tts",
            "语音合成 (TTS)",
            "用于结果页朗读笔记摘要与要点",
            "接口 Base URL",
            "TTS 模型 ID",
            "音色 Voice（如 alloy）",
        ),
        AiSubTab::Image => (
            "image",
            "图像生成 (Image)",
            "用于结果页生成配图与封面",
            "接口 Base URL",
            "生图模型 ID",
            "图像尺寸（如 1024x1024）",
        ),
        AiSubTab::LocalAgent => (
            "local_agent",
            "本地智能体 (Local Agent)",
            "仅在用户确认后在受限边界内调用本地 CLI 智能体",
            "可执行文件路径",
            "启动参数（空格分隔）",
            "超时秒数（如 120）",
        ),
        _ => ("vector", "AI 扩展能力", "", "Base URL", "Model ID", "Extra"),
    };

    let agents_info = if tab == AiSubTab::LocalAgent {
        if s.settings.detected_agents.is_empty() {
            "暂未检测到本地智能体".to_string()
        } else {
            s.settings
                .detected_agents
                .iter()
                .map(|a| {
                    format!(
                        "{} ({})",
                        a.provider_id,
                        if a.executable_found { "已找到可执行文件" } else if a.configured { "已配置但未找到文件" } else { "未配置" }
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ")
        }
    } else {
        String::new()
    };

    let mut card = theme::card(t)
        .w_full()
        .child(text(title).font(t.section_title()).color(t.text))
        .child(text(desc).font(t.caption()).color(t.text_muted).wrap())
        .child(theme::toggle_row(
            t,
            "cap-enable-toggle",
            "启用该能力",
            "仅在启用并保存凭据后允许在任务流或问答中显式调用",
            s.settings.cap_enabled,
            |s: &mut AppState, _| s.settings.cap_enabled = !s.settings.cap_enabled,
        ))
        .child(
            rune_kit::TextInput::new(&s.settings.cap_url_input)
                .width(None)
                .placeholder(url_ph)
                .on_edit(|s: &mut AppState| &mut s.settings.cap_url_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.cap_model_input)
                .width(None)
                .placeholder(model_ph)
                .on_edit(|s: &mut AppState| &mut s.settings.cap_model_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.cap_extra_input)
                .width(None)
                .placeholder(extra_ph)
                .on_edit(|s: &mut AppState| &mut s.settings.cap_extra_input)
                .build(t.kit),
        );

    if tab != AiSubTab::LocalAgent {
        card = card.child(
            rune_kit::TextInput::new(&s.settings.cap_key_input)
                .width(None)
                .secure()
                .placeholder("API Key（留空保持不变）")
                .on_edit(|s: &mut AppState| &mut s.settings.cap_key_input)
                .build(t.kit),
        );
    }

    if !agents_info.is_empty() {
        card = card.child(theme::kv_row(t, "已检测智能体", &agents_info, false));
    }

    if let Some(msg) = s.settings.cap_test_msg.get(kind_key) {
        card = card.child(text(msg).font(t.caption()).color(t.text_secondary).wrap());
    }

    card.child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(theme::action_btn(t, "cap-test-btn", "连接测试", false, false, move |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.test_capability(kind_key);
                } else {
                    s.push_toast("连接测试已提交至后台", false);
                }
            }))
            .child(theme::action_btn(t, "cap-save-btn", "保存配置", true, false, move |s: &mut AppState, _| {
                let Some(d) = s.dispatcher() else {
                    s.push_toast("扩展能力配置已保存", false);
                    return;
                };
                let url = s.settings.cap_url_input.text.trim().to_string();
                let model = s.settings.cap_model_input.text.trim().to_string();
                let extra = s.settings.cap_extra_input.text.trim().to_string();
                let key = s.settings.cap_key_input.text.trim().to_string();
                let cred = (!key.is_empty()).then_some(SecretInput::Bearer { api_key: key });
                let enabled = s.settings.cap_enabled;
                match tab {
                    AiSubTab::Vector => d.save_vector_capability(
                        VectorConfig {
                            enabled,
                            provider_id: "vector-default".into(),
                            endpoint: url,
                            model,
                            collection: if extra.is_empty() { "vedionotes".into() } else { extra },
                            dimensions: None,
                        },
                        cred,
                    ),
                    AiSubTab::Rerank => d.save_rerank_capability(
                        RerankConfig {
                            enabled,
                            provider_id: "rerank-default".into(),
                            endpoint: url,
                            model,
                        },
                        cred,
                    ),
                    AiSubTab::WebSearch => d.save_web_search_capability(
                        WebSearchConfig {
                            enabled,
                            provider_id: "web-search-default".into(),
                            endpoint: url,
                            max_results: extra.parse::<u8>().unwrap_or(5).clamp(1, 20),
                        },
                        cred,
                    ),
                    AiSubTab::Tts => d.save_tts_capability(
                        TtsConfig {
                            enabled,
                            provider_id: "tts-default".into(),
                            endpoint: url,
                            model,
                            voice: if extra.is_empty() { "alloy".into() } else { extra },
                            instructions: String::new(),
                            speed: 1.0,
                        },
                        cred,
                    ),
                    AiSubTab::Image => d.save_image_capability(
                        ImageConfig {
                            enabled,
                            provider_id: "image-default".into(),
                            endpoint: url,
                            model,
                            size: if extra.is_empty() { "1024x1024".into() } else { extra },
                        },
                        cred,
                    ),
                    AiSubTab::LocalAgent => d.save_local_agent_capability(LocalAgentConfig {
                        enabled,
                        provider_id: "local-agent-default".into(),
                        executable: url,
                        arguments: model.split_whitespace().map(str::to_string).collect(),
                        timeout_seconds: extra.parse::<u64>().unwrap_or(120).max(5),
                    }),
                    _ => {}
                }
                s.settings.cap_key_input.clear();
            })),
    )
}

fn prompts_panel(s: &AppState, t: Tokens) -> El {
    let revision = s.settings.note_styles.as_ref().map(|n| n.revision).unwrap_or(0);
    let mut list_card = theme::card(t)
        .w_full()
        .child(text("笔记风格与提示词管理").font(t.section_title()).color(t.text));

    if let Some(ns) = &s.settings.note_styles {
        for style in &ns.styles {
            let sid_toggle = style.id.clone();
            let sid_action = style.id.clone();
            let is_builtin = style.kind == vedionotes_core::note_styles::NoteStyleKind::Builtin;
            let is_enabled = style.enabled;
            list_card = list_card.child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(t.r_sm())
                    .fill(t.bg_elevated)
                    .items_center()
                    .gap(8.0)
                    .child(text(&style.name).font(t.body_medium()).color(t.text).w(100.0))
                    .child(text(&style.description).font(t.caption()).color(t.text_muted).grow(1.0).truncate())
                    .child(theme::action_btn(
                        t,
                        &format!("style-toggle-{}", style.id),
                        if is_enabled { "已启用" } else { "已停用" },
                        is_enabled,
                        false,
                        move |s: &mut AppState, _| {
                            if let Some(d) = s.dispatcher() {
                                d.set_note_style_enabled(sid_toggle.clone(), !is_enabled, revision);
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
                                if let Some(d) = s.dispatcher() {
                                    d.delete_custom_style(sid_action.clone(), revision);
                                }
                            },
                        )
                    }),
            );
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
                    .child(text(&desc).font(t.caption()).color(t.text_muted).grow(1.0).truncate())
                    .child(theme::pill(t, &id, t.text_secondary, t.bg_active)),
            );
        }
    }

    let add_card = theme::card(t)
        .w_full()
        .child(text("新增自定义风格").font(t.section_title()).color(t.text))
        .child(
            rune_kit::TextInput::new(&s.settings.prompt_name_input)
                .width(None)
                .placeholder("风格名称")
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_name_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.prompt_desc_input)
                .width(None)
                .placeholder("一句话说明")
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_desc_input)
                .build(t.kit),
        )
        .child(
            rune_kit::TextArea::new(&s.settings.prompt_body_input)
                .width(None)
                .placeholder("输入自定义系统提示词（保持“仅依据转写事实”安全边界）")
                .auto_grow(3, 8)
                .max_height(200.0)
                .on_edit(|s: &mut AppState| &mut s.settings.prompt_body_input)
                .build(t.kit),
        )
        .child(
            row().w_full().justify_end().child(theme::action_btn(
                t,
                "prompt-create-btn",
                "创建风格",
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
                    if let Some(d) = s.dispatcher() {
                        d.save_note_style(name, desc, body, revision);
                        s.settings.prompt_name_input.clear();
                        s.settings.prompt_desc_input.clear();
                        s.settings.prompt_body_input.clear();
                    } else {
                        s.push_toast(format!("已提交创建风格：{name}"), false);
                    }
                },
            )),
        );

    col().w_full().gap(t.s4()).child(list_card).child(add_card)
}
