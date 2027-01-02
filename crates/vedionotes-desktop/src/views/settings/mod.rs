//! Unified two-pane Settings shell with vertical grouped navigation rail
//! (eliminating nested multi-layer horizontal tabs).

pub mod about;
pub mod ai;
pub mod appearance;
pub mod data;
pub mod resource_widgets;
pub mod transcription;

use rune::{El, Icon, ScrollSpec, col, el, row, text};

use crate::icons;
use crate::state::{AiSubTab, AppState, SettingsTab, TranscriptionTab};
use crate::theme::{self, ControlFeedback, Tokens};

pub fn view(s: &AppState, t: Tokens, width: f32, cx: &rune::Cx<AppState>) -> El {
    // Leave 120 pt for the longest label, including the selected tab's heavier face.
    let rail_width = if width < 840.0 { 184.0 } else { 200.0 };
    let margin = if width < 840.0 { t.s4() } else { t.s6() };
    let nav_group = |label: &str| {
        text(label)
            .font(rune::TextStyle::new(12.0, 600.0).tracking(0.3))
            .color(t.text_muted)
            .px(10.0)
            .pt(10.0)
            .pb(3.0)
    };

    let nav_item = |key: &str,
                    label: &str,
                    ic: &'static Icon,
                    active: bool,
                    on_press: Box<dyn Fn(&mut AppState)>| {
        let fg = if active { t.text } else { t.text_secondary };
        let tint = match key {
            "settings-tabs-0" | "ai-subtabs-0" => rune::Color::srgb_u8(134, 104, 192),
            "settings-tabs-3" | "ai-subtabs-6" => rune::Color::srgb_u8(125, 131, 145),
            "transcription-subtabs-0" | "ai-subtabs-1" => rune::Color::srgb_u8(54, 147, 107),
            "transcription-subtabs-1" | "ai-subtabs-7" => rune::Color::srgb_u8(191, 128, 48),
            "transcription-subtabs-2" | "ai-subtabs-4" => rune::Color::srgb_u8(202, 91, 109),
            "ai-subtabs-3" | "ai-subtabs-5" => rune::Color::srgb_u8(57, 141, 164),
            _ => rune::Color::srgb_u8(63, 129, 198),
        };
        row()
            .key(key)
            .role("tab")
            .label(label)
            .a11y_selected(active)
            .w_full()
            .h(33.)
            .px(8.)
            .radius(t.r_sm())
            .items_center()
            .gap(8.0)
            .fill(if active { t.selection() } else { rune::Color::TRANSPARENT })
            .hover_fill(if active { t.selection() } else { t.bg_hover })
            .control_feedback(t)
            .focusable(true)
            .on_press(move |s: &mut AppState| on_press(s))
            .child(theme::glyph_tile(ic, tint, 20.0))
            .child(
                text(label)
                    .font(rune::TextStyle::new(12.5, if active { 600.0 } else { 450.0 }))
                    .color(fg)
                    .truncate(),
            )
    };

    let tab = s.nav.settings_tab;
    let ttab = s.nav.transcription_tab;
    let atab = s.nav.ai_sub_tab;

    let rail = crate::glass::rail(col(), t)
        .key("settings-nav-rail")
        .role("tablist")
        .w(rail_width).shrink_by(0.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .radius(t.r_lg())
        .px(10.0)
        .py(12.0)
        .gap(2.0)
        .child(
            row()
                .w_full()
                .px(8.0)
                .pb(8.0)
                .items_center()
                .gap(6.0)
                .child(text("设置").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::icon_btn(
                    t,
                    "settings-back-btn",
                    &icons::ARROW_LEFT,
                    "返回上一页",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        s.clear_transient_secrets();
                        s.nav.route = s.nav.return_route;
                    },
                )),
        )
        .child(nav_group("通用"))
        .child(nav_item(
            "settings-tabs-0",
            "外观与界面",
            &icons::PALETTE,
            tab == SettingsTab::Appearance,
            Box::new(|s| {
                if s.nav.settings_tab != SettingsTab::Appearance {
                    s.settings.clear_revealed_secret();
                    s.nav.settings_tab = SettingsTab::Appearance;
                }
            }),
        ))
        .child(nav_item(
            "settings-tabs-3",
            "数据与存储",
            &icons::DATABASE,
            tab == SettingsTab::Data,
            Box::new(|s| {
                if s.nav.settings_tab != SettingsTab::Data {
                    s.settings.clear_revealed_secret();
                    s.nav.settings_tab = SettingsTab::Data;
                    if let Some(d) = s.dispatcher() {
                        d.refresh_cache_and_logs();
                        d.load_local_resources();
                    }
                }
            }),
        ))
        .child(nav_item(
            "settings-tabs-4",
            "关于",
            &icons::INFO,
            tab == SettingsTab::About,
            Box::new(|s| {
                if s.nav.settings_tab != SettingsTab::About {
                    s.settings.clear_revealed_secret();
                    s.nav.settings_tab = SettingsTab::About;
                }
            }),
        ))
        .child(nav_group("语音转文字"))
        .child(nav_item(
            "transcription-subtabs-0",
            "本地 CPU 转写",
            &icons::CPU,
            tab == SettingsTab::Transcription && ttab == TranscriptionTab::Cpu,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Transcription;
                s.nav.transcription_tab = TranscriptionTab::Cpu;
                if let Some(d) = s.dispatcher() {
                    d.load_local_resources();
                }
            }),
        ))
        .child(nav_item(
            "transcription-subtabs-1",
            "GPU / CUDA 转写",
            &icons::ZAP,
            tab == SettingsTab::Transcription && ttab == TranscriptionTab::Gpu,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Transcription;
                s.nav.transcription_tab = TranscriptionTab::Gpu;
                if let Some(d) = s.dispatcher() {
                    d.load_local_resources();
                }
            }),
        ))
        .child(nav_item(
            "transcription-subtabs-2",
            "在线 ASR 配置",
            &icons::MIC,
            tab == SettingsTab::Transcription && ttab == TranscriptionTab::Online,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Transcription;
                s.nav.transcription_tab = TranscriptionTab::Online;
                if let Some(d) = s.dispatcher() {
                    d.load_local_resources();
                }
            }),
        ))
        .child(nav_group("AI 接入"))
        .child(nav_item(
            "ai-subtabs-0",
            "模型服务",
            &icons::SPARKLES,
            tab == SettingsTab::Ai && atab == AiSubTab::Llm,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Llm;
            }),
        ))
        .child(nav_item(
            "ai-subtabs-1",
            "向量检索",
            &icons::LAYERS,
            tab == SettingsTab::Ai && atab == AiSubTab::Vector,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Vector;
                s.sync_capability_fields(AiSubTab::Vector);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-2",
            "重排模型",
            &icons::LIST_FILTER,
            tab == SettingsTab::Ai && atab == AiSubTab::Rerank,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Rerank;
                s.sync_capability_fields(AiSubTab::Rerank);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-3",
            "联网检索",
            &icons::GLOBE,
            tab == SettingsTab::Ai && atab == AiSubTab::WebSearch,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::WebSearch;
                s.sync_capability_fields(AiSubTab::WebSearch);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-4",
            "语音合成 (TTS)",
            &icons::VOLUME,
            tab == SettingsTab::Ai && atab == AiSubTab::Tts,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Tts;
                s.sync_capability_fields(AiSubTab::Tts);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-5",
            "配图生成",
            &icons::IMAGE,
            tab == SettingsTab::Ai && atab == AiSubTab::Image,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Image;
                s.sync_capability_fields(AiSubTab::Image);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-6",
            "本地智能体",
            &icons::BOT,
            tab == SettingsTab::Ai && atab == AiSubTab::LocalAgent,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::LocalAgent;
                s.sync_capability_fields(AiSubTab::LocalAgent);
            }),
        ))
        .child(nav_item(
            "ai-subtabs-7",
            "提示词管理",
            &icons::FILE_TEXT,
            tab == SettingsTab::Ai && atab == AiSubTab::Prompts,
            Box::new(|s| {
                s.settings.clear_revealed_secret();
                s.nav.settings_tab = SettingsTab::Ai;
                s.nav.ai_sub_tab = AiSubTab::Prompts;
            }),
        ));

    let (section_title, section_desc) = match s.nav.settings_tab {
        SettingsTab::Appearance => ("外观与界面", "主题配色、信息密度、动态效果与侧边栏布局"),
        SettingsTab::Transcription => match s.nav.transcription_tab {
            TranscriptionTab::Cpu => ("本地 CPU 转写", "SenseVoice、faster-whisper、OpenAI Whisper 与 Python 环境"),
            TranscriptionTab::Gpu => ("GPU / CUDA 转写", "whisper.cpp 程序、CUDA 运行时与 GGML 模型"),
            TranscriptionTab::Online => ("在线 ASR 与本地 HTTP", "云端语音转写配置档（含 Groq Whisper）与本地 HTTP 服务"),
        },
        SettingsTab::Ai => match s.nav.ai_sub_tab {
            AiSubTab::Llm => ("模型服务", "选择服务商，测试连接后选择并启用模型"),
            AiSubTab::Vector => ("向量检索", "用于笔记语义索引与相似度搜索"),
            AiSubTab::Rerank => ("重排模型", "优化语义检索结果排序精度"),
            AiSubTab::WebSearch => ("联网检索", "供同篇笔记问答按需显式启用"),
            AiSubTab::Tts => ("语音合成 (TTS)", "为提炼结果生成摘要朗读音频"),
            AiSubTab::Image => ("配图生成", "为笔记生成封面配图"),
            AiSubTab::LocalAgent => ("本地智能体", "受控外部命令行工具配置与测试"),
            AiSubTab::Prompts => ("提示词管理", "编辑 9 种内置或自定义笔记风格的提示词正文"),
        },
        SettingsTab::Data => ("数据与存储", "媒体处理工具（FFmpeg / yt-dlp）、导出设置、Cookie、缓存与日志"),
        SettingsTab::About => ("关于 VedioNotes", "版本信息、组件清单与手动检查更新"),
    };

    let body = match s.nav.settings_tab {
        SettingsTab::Appearance => appearance::view(s, t, cx),
        SettingsTab::Transcription => transcription::view(s, t),
        SettingsTab::Ai => ai::view(s, t, width - rail_width - 2.0 * margin),
        SettingsTab::Data => data::view(s, t),
        SettingsTab::About => about::view(s, t),
    };

    let mut content = col()
        .w_full()
        .max_w(960.0)
        .gap(t.s4())
        .child(
            col()
                .w_full()
                .pb(t.s1()).gap(5.)
                .child(text(section_title).font(t.page_title()).color(t.text))
                .child(text(section_desc).font(t.caption()).color(t.text_muted).wrap()),
        );

    if s.settings.legacy_credential_migration_needed {
        content = content.child(
            row()
                .w_full()
                .px(12.0)
                .py(10.0)
                .radius(t.r_md())
                .fill(t.warn_soft).flex_wrap()
                .border(t.hair, t.warn.alpha(0.4))
                .items_center()
                .gap(8.0)
                .child(
                    text("检测到旧版单一 API Key 凭据，建议迁移到新的多配置档系统凭据库。")
                        .font(t.caption())
                        .color(t.warn)
                        .grow(1.0)
                        .wrap(),
                )
                .child(theme::action_btn(
                    t,
                    "legacy-cred-skip",
                    "暂不迁移",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.complete_legacy_migration(false);
                        }
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "legacy-cred-migrate",
                    "立即迁移",
                    true,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.complete_legacy_migration(true);
                        }
                    },
                )),
        );
    }

    content = content.child(body);

    let bar = if tab == SettingsTab::Ai && atab == AiSubTab::Llm {
        ai::llm::save_bar(s, t)
    } else { None };
    let bottom: f32 = if bar.is_some() && t.glass.active() { 78.0 } else { 0.0 };
    let top = crate::glass::top_inset(t);
    let scroll = col().key(format!("settings-scroll-{section_title}"))
        .w_full().grow(1.0).min_h(0.0)
        .scroll(ScrollSpec::default()).padding(margin).pt(margin + top)
        .scroll_margin(bottom.max(top)).items_center()
        .child(content).child(el().h(t.s6() + bottom).shrink_by(0.0));
    let mut pane = col().grow(1.0).min_w(0.0).h_full().min_h(0.0).child(scroll);
    if let Some(bar) = bar {
        pane = pane.child(if t.glass.active() {
            crate::glass::toolbar(bar, t).radius(t.r_lg()).pin(Some(margin), None, Some(margin), Some(12.))
        } else { bar });
    }
    let rail = col().w(rail_width).shrink_by(0.).h_full().pt(top + 10.).pb(10.).child(rail);
    row().key("view-settings").w_full().h_full().min_h(0.0).child(rail).child(pane)
}
