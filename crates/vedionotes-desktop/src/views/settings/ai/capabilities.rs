//! Extended AI capabilities panel (Vector, Rerank, Web Search, TTS with credential reveal,
//! Image Generation, and Local Agent with explicit run trigger).

use rune::{El, col, row, text};
use vedionotes_core::capability_store::{
    ImageConfig, LocalAgentConfig, RerankConfig, TtsConfig, VectorConfig, WebSearchConfig,
};
use vedionotes_core::domain::SecretInput;

use crate::state::{AiSubTab, AppState};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens, tab: AiSubTab) -> El {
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
                        if a.executable_found {
                            "已找到可执行文件"
                        } else if a.configured {
                            "已配置但未找到文件"
                        } else {
                            "未配置"
                        }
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
        .child(theme::toggle_row(
            t,
            "cap-enable-toggle",
            &format!("启用{title}"),
            desc,
            s.settings.cap_enabled,
            |s: &mut AppState, _| s.settings.cap_enabled = !s.settings.cap_enabled,
        ))
        .child(text(url_ph).font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.cap_url_input)
                .width(None)
                .placeholder("请输入…")
                .on_edit(|s: &mut AppState| &mut s.settings.cap_url_input)
                .build(t.kit),
        )
        .child(text(model_ph).font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.cap_model_input)
                .width(None)
                .placeholder("请输入…")
                .on_edit(|s: &mut AppState| &mut s.settings.cap_model_input)
                .build(t.kit),
        )
        .child(text(extra_ph).font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.cap_extra_input)
                .width(None)
                .placeholder("请输入…")
                .on_edit(|s: &mut AppState| &mut s.settings.cap_extra_input)
                .build(t.kit),
        );

    if tab != AiSubTab::LocalAgent {
        card = card.child(text("API Key").font(t.label()).color(t.text_secondary)).child(
            rune_kit::TextInput::new(&s.settings.cap_key_input)
                .width(None)
                .secure()
                .placeholder("API Key（留空保持不变）")
                .on_edit(|s: &mut AppState| &mut s.settings.cap_key_input)
                .build(t.kit),
        );
    }

    if tab == AiSubTab::Tts {
        let has_tts = s.settings.has_tts_cred.unwrap_or(false);
        let revealed = s.settings.revealed_secret_label.as_deref() == Some("TTS API Key");
        let tts_pid = s
            .settings
            .capabilities
            .as_ref()
            .map(|c| c.tts.provider_id.clone())
            .unwrap_or_else(|| "tts-default".into());
        card = card.child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(theme::pill(
                    t,
                    if has_tts {
                        "TTS 凭据已保存"
                    } else {
                        "TTS 凭据未配置"
                    },
                    if has_tts { t.ok } else { t.text_muted },
                    if has_tts { t.ok_soft } else { t.bg_elevated },
                ))
                .child(theme::action_btn(
                    t,
                    "tts-reveal-key",
                    if revealed { "隐藏密钥" } else { "显示已存密钥" },
                    false,
                    !has_tts && !revealed,
                    move |s: &mut AppState, _| {
                        if revealed {
                            s.settings.clear_revealed_secret();
                        } else if let Some(d) = s.dispatcher() {
                            d.reveal_tts_credential(tts_pid.clone());
                        }
                    },
                )),
        );
        if revealed {
            if let Some(val) = &s.settings.revealed_secret_value {
                card = card.child(
                    text(format!("当前内存显示：{val}"))
                        .font(t.mono())
                        .color(t.warn)
                        .wrap(),
                );
            }
        }
    }

    if !agents_info.is_empty() {
        card = card.child(theme::kv_row(t, "已检测智能体", &agents_info, false));
    }

    if let Some(msg) = s.settings.cap_test_msg.get(kind_key) {
        card = card.child(text(msg).font(t.caption()).color(t.text_secondary).wrap());
    }

    let main_card = card.child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(theme::action_btn(
                t,
                "cap-test-btn",
                "连接测试",
                false,
                false,
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.test_capability(kind_key);
                    } else {
                        s.push_toast("连接测试已提交至后台", false);
                    }
                },
            ))
            .child(theme::action_btn(
                t,
                "cap-save-btn",
                "保存配置",
                true,
                false,
                move |s: &mut AppState, _| {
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
                                collection: if extra.is_empty() {
                                    "vedionotes".into()
                                } else {
                                    extra
                                },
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
                                voice: if extra.is_empty() {
                                    "alloy".into()
                                } else {
                                    extra
                                },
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
                                size: if extra.is_empty() {
                                    "1024x1024".into()
                                } else {
                                    extra
                                },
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
                },
            )),
    );

    if tab != AiSubTab::LocalAgent {
        return main_card;
    }

    let mut runner_card = theme::card(t)
        .w_full()
        .child(text("受控本地智能体运行测试").font(t.section_title()).color(t.text))
        .child(
            rune_kit::TextArea::new(&s.settings.local_agent_prompt_input)
                .width(None)
                .placeholder("输入要交由本地 CLI 智能体执行的测试提示词…")
                .auto_grow(2, 5)
                .max_height(140.0)
                .on_edit(|s: &mut AppState| &mut s.settings.local_agent_prompt_input)
                .build(t.kit),
        )
        .child(
            row().w_full().justify_end().child(theme::action_btn(
                t,
                "local-agent-run-btn",
                if s.settings.local_agent_running {
                    "执行中…"
                } else {
                    "运行智能体"
                },
                false,
                s.settings.local_agent_running,
                |s: &mut AppState, _| {
                    let prompt = s.settings.local_agent_prompt_input.text.trim().to_string();
                    if prompt.is_empty() {
                        s.push_toast("请先输入提示词", true);
                        return;
                    }
                    if let Some(d) = s.dispatcher() {
                        s.settings.local_agent_running = true;
                        d.run_local_agent(prompt);
                    }
                },
            )),
        );
    if let Some(out) = &s.settings.local_agent_output {
        runner_card = runner_card.child(
            col()
                .w_full()
                .padding(10.0)
                .radius(t.r_md())
                .fill(t.bg_input)
                .border(t.hair, t.border_subtle)
                .child(text(out).font(t.mono()).color(t.text_secondary).wrap().selectable(true)),
        );
    }

    col().w_full().gap(t.s4()).child(main_card).child(runner_card)
}
