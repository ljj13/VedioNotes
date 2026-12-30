//! Cherry Studio-inspired AI Model Services manager ("模型服务").
//!
//! - Uses lightweight provider presets (protocol + default Base URL) plus user custom providers.
//! - Zero dependency on the removed 3,926-model static catalog as model list source.
//! - Auto-loads 24h isolated persistent cache on selection; background-refreshes when expired.
//! - Allows saving API Key + Base URL and fetching models WITHOUT pre-selecting a model.
//! - Supports manual model IDs (preserved across refreshes), capability filtering/overrides,
//!   incompatibility warnings (e.g. `mimo-v2-tts` cannot be used for summarization),
//!   search, favorites, sorting, enable/disable, and virtualized scrolling.

use std::sync::atomic::Ordering;

use rune::{El, ScrollSpec, col, row, text};
use vedionotes_core::model_services::{
    self, DiscoveredModel, ModelCapability, ModelSource, ProviderPreset,
};
use vedionotes_core::provider_catalog::SummaryProtocolKind;

use crate::brand_icons;
use crate::icons;
use crate::state::{AppState, ConfirmAction};
use crate::theme::{self, ControlFeedback, Tokens};

fn provider_status_label_and_color(
    s: &AppState,
    t: Tokens,
    preset: &ProviderPreset,
) -> (&'static str, rune::Color, rune::Color) {
    let svc_st = s.settings.model_service_prefs.settings.get(&preset.id);
    let enabled = svc_st.map(|x| x.enabled).unwrap_or(true);
    let has_cred = s.settings.provider_has_cred.contains(&preset.id);
    let active_summary_id = s
        .settings
        .profiles
        .as_ref()
        .and_then(|p| p.active_summary_profile_id.as_deref());
    let is_in_use = active_summary_id.is_some_and(|aid| {
        aid == format!("catalog-{}", preset.id)
            || s.settings
                .model_service_prefs
                .profiles
                .get(aid)
                .is_some_and(|pe| model_services::canonical_provider_id(&pe.provider_id) == preset.id)
            || (preset.id == "deepseek" && aid == "deepseek-main")
            || (preset.id == "xiaomi" && aid == "mimo-summary")
    });
    if is_in_use && enabled {
        ("当前使用中", t.accent_text, t.accent_soft)
    } else if let Some(ok) = svc_st.and_then(|x| x.last_test_ok) {
        if ok {
            ("连接正常", t.ok, t.ok_soft)
        } else {
            ("连接失败", t.err, t.err_soft)
        }
    } else if has_cred && enabled {
        ("已启用", t.ok, t.ok_soft)
    } else if has_cred || !preset.requires_api_key {
        ("已保存", t.info, t.info_soft)
    } else {
        ("未配置", t.text_muted, t.bg_elevated)
    }
}

fn sorted_filtered_providers(s: &AppState) -> Vec<ProviderPreset> {
    let q = s.settings.catalog_search.text.trim().to_lowercase();
    let mut list: Vec<ProviderPreset> = s
        .settings
        .model_service_prefs
        .all_providers()
        .into_iter()
        .filter(|p| {
            q.is_empty()
                || p.display_name.to_lowercase().contains(&q)
                || p.id.to_lowercase().contains(&q)
        })
        .collect();

    list.sort_by(|a, b| {
        let sa = s.settings.model_service_prefs.settings.get(&a.id);
        let sb = s.settings.model_service_prefs.settings.get(&b.id);
        let ca = s.settings.provider_has_cred.contains(&a.id);
        let cb = s.settings.provider_has_cred.contains(&b.id);
        let fa = sa.map(|x| x.favorite).unwrap_or(false);
        let fb = sb.map(|x| x.favorite).unwrap_or(false);
        match s.settings.provider_sort_idx {
            1 => fb
                .cmp(&fa)
                .then(cb.cmp(&ca))
                .then(a.display_name.cmp(&b.display_name)),
            2 => a.display_name.cmp(&b.display_name),
            _ => cb
                .cmp(&ca)
                .then(fb.cmp(&fa))
                .then(a.display_name.cmp(&b.display_name)),
        }
    });
    list
}

fn format_cache_age(fetched_at: u64, stale: bool) -> String {
    if fetched_at == 0 {
        return "尚未拉取".into();
    }
    let now = model_services::now_epoch_secs();
    let diff = now.saturating_sub(fetched_at);
    let age = if diff < 60 {
        "刚刚更新".into()
    } else if diff < 3600 {
        format!("{} 分钟前更新", diff / 60)
    } else if diff < 86_400 {
        format!("{} 小时前更新", diff / 3600)
    } else {
        format!("{} 天前更新", diff / 86_400)
    };
    if stale {
        format!("{age}（已过期）")
    } else {
        age
    }
}

fn trigger_provider_select(s: &mut AppState, preset: ProviderPreset) {
    let profile = preferred_profile(s, &preset);
    trigger_profile_select(s, preset, profile);
}

fn preferred_profile(s: &AppState, preset: &ProviderPreset) -> Option<model_services::ProviderProfileEntry> {
    let profiles = s.settings.model_service_prefs.profiles_for(&preset.id);
    let active = s.active_summary_profile();
    profiles.iter().find(|p| active.is_some_and(|a| a.id == p.profile_id))
        .or_else(|| profiles.first()).cloned()
}

/// Populate the form once from the local snapshot. Background updates must not
/// discard unsaved edits or initiate a network request on application startup.
pub(crate) fn restore_provider_form(s: &mut AppState) {
    let all = s.settings.model_service_prefs.all_providers();
    let active = s.active_summary_profile();
    let provider_id = active.and_then(|p| p.catalog_provider_id.as_deref().or_else(||
        s.settings.model_service_prefs.profiles.get(&p.id).map(|p| p.provider_id.as_str())));
    let preset = all.iter().find(|p| Some(p.id.as_str()) == provider_id)
        .or_else(|| all.iter().find(|p| s.settings.provider_has_cred.contains(&p.id)))
        .or_else(|| all.first());
    if let Some(preset) = preset {
        let profile = preferred_profile(s, preset);
        load_profile_form(s, preset.clone(), profile, false);
    }
}

fn trigger_profile_select(
    s: &mut AppState,
    preset: ProviderPreset,
    profile: Option<model_services::ProviderProfileEntry>,
) {
    load_profile_form(s, preset, profile, true);
}

fn load_profile_form(
    s: &mut AppState,
    preset: ProviderPreset,
    profile: Option<model_services::ProviderProfileEntry>,
    discover: bool,
) {
    s.settings.discovery_cancel.store(true, Ordering::SeqCst);
    s.settings.discovery_cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    s.settings.discovery_request_id = s.settings.discovery_request_id.wrapping_add(1);
    let req_id = s.settings.discovery_request_id;
    let cancel = s.settings.discovery_cancel.clone();

    let eff_profile_id = profile.as_ref().map(|p| p.profile_id.clone());
    s.settings.selected_catalog_provider = Some(preset.id.clone());
    s.settings.selected_profile_id = eff_profile_id.clone();
    s.settings.adding_profile_open = false;
    s.settings.catalog_model_search.clear();
    s.settings.provider_cap_filter = None;
    s.settings.catalog_api_key.clear();
    s.settings.reset_connection_test();
    s.settings.connection_status = profile.as_ref().and_then(|p| Some((p.last_test_ok?, p.last_test_message.clone()?)));
    s.settings.model_filter = 0;
    s.settings.provider_picker_open = false;
    s.settings.provider_advanced_open = false;
    s.settings.manual_model_input.clear();

    let saved_setting = s.settings.model_service_prefs.settings.get(&preset.id).cloned();
    let eff_proto = profile
        .as_ref()
        .map(|p| p.protocol)
        .unwrap_or_else(|| s.settings.model_service_prefs.effective_protocol(&preset));
    let base_override = profile
        .as_ref()
        .map(|p| p.base_url.clone())
        .or_else(|| saved_setting.as_ref().and_then(|st| st.custom_base_url.clone()))
        .unwrap_or_default();
    let base_for_input = if model_services::normalize_base_url(&base_override)
        == model_services::normalize_base_url(&preset.default_base_url)
    {
        String::new()
    } else {
        base_override.clone()
    };
    s.settings
        .catalog_base_url_override
        .replace_text(&base_for_input);
    s.settings.selected_catalog_model = profile
        .as_ref()
        .and_then(|p| p.selected_model.clone())
        .or_else(|| saved_setting.as_ref().and_then(|st| st.selected_model.clone()));

    let eff_base = if base_override.trim().is_empty() {
        preset.default_base_url.clone()
    } else {
        base_override
    };

    // Single source of truth: use backend-resolved cache/scope keys (never guess with empty key!).
    let lookup_key = eff_profile_id.as_deref().unwrap_or(&preset.id);
    let scope = s
        .settings
        .resolved_scope_keys
        .get(lookup_key)
        .or_else(|| s.settings.resolved_scope_keys.get(&preset.id))
        .cloned()
        .unwrap_or_else(|| model_services::manual_scope_key(&preset.id, &eff_base));
    let key = s
        .settings
        .resolved_cache_keys
        .get(lookup_key)
        .or_else(|| s.settings.resolved_cache_keys.get(&preset.id))
        .cloned()
        .unwrap_or_default();
    let existing = s.settings.model_cache.entries.get(&key).cloned();
    let now = model_services::now_epoch_secs();
    let stale = existing
        .as_ref()
        .map(|e| e.is_expired(now, s.settings.model_cache.ttl_secs))
        .unwrap_or(true);
    let merged = s.settings.model_cache.merged_models(&key, &scope);

    s.settings.provider_live_models = merged;
    s.settings.provider_last_fetched_secs = existing
        .as_ref()
        .map(|e| e.fetched_at_epoch_secs)
        .unwrap_or(0);
    s.settings.provider_cache_from_disk = existing.is_some();
    s.settings.provider_cache_stale = stale;
    s.settings.provider_discovery_unsupported = existing
        .as_ref()
        .map(|e| e.unsupported)
        .unwrap_or(false);
    s.settings.provider_discovery_error = existing.and_then(|e| e.last_error);

    let has_cred = s.settings.provider_has_cred.contains(lookup_key) || !preset.requires_api_key;
    if discover && has_cred && stale && preset.supports_model_discovery {
        if let Some(d) = s.dispatcher() {
            s.settings.provider_models_loading = true;
            d.discover_provider_models(
                preset.id,
                eff_profile_id,
                eff_proto,
                eff_base,
                None,
                false,
                req_id,
                cancel,
            );
        } else {
            s.settings.provider_models_loading = false;
        }
    } else {
        s.settings.provider_models_loading = false;
    }
}

fn filtered_models(s: &AppState) -> Vec<DiscoveredModel> {
    let q = s.settings.catalog_model_search.text.trim().to_lowercase();
    let cap_filter = s.settings.provider_cap_filter;
    let prefs = s.settings.selected_catalog_provider.as_ref()
        .and_then(|pid| s.settings.model_service_prefs.settings.get(pid));
    let recent = prefs.map(|p| p.recent_models.as_slice()).unwrap_or_default();
    let mut models: Vec<_> = s.settings
        .provider_live_models
        .iter()
        .filter(|m| {
            if s.settings.model_filter == 1 && !prefs.is_some_and(|p| p.favorite_models.contains(&m.id)) {
                return false;
            }
            if s.settings.model_filter == 2 && !recent.contains(&m.id) {
                return false;
            }
            if let Some(cf) = cap_filter {
                if m.effective_capability() != cf {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            m.id.to_lowercase().contains(&q)
                || m.display_name
                    .as_deref()
                    .map(|n| n.to_lowercase().contains(&q))
                    .unwrap_or(false)
        })
        .cloned()
        .collect();
    if s.settings.model_filter == 2 {
        models.sort_by_key(|m| recent.iter().position(|id| id == &m.id));
    }
    models
}

pub fn view(s: &AppState, t: Tokens, width: f32) -> El {
    let stacked = width < 700.0;
    let providers = sorted_filtered_providers(s);
    let prov_count = providers.len();
    let selected_id = s
        .settings
        .selected_catalog_provider
        .clone()
        .or_else(|| providers.first().map(|p| p.id.clone()));

    let sort_tabs = theme::segmented_tabs(
        t,
        "provider-sort-tabs",
        &["已配置", "收藏", "名称"],
        s.settings.provider_sort_idx,
        |s: &mut AppState, idx, _| s.settings.provider_sort_idx = idx,
    );

    let list_col = if prov_count == 0 {
        col().w_full().padding(10.0).child(
            text("无匹配服务商，可调整关键词或点击右上角「+ 自定义」。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
    } else {
        col()
            .key("provider-virtual-list")
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                prov_count,
                44.0,
                |st: &AppState, idx| {
                    let list = sorted_filtered_providers(st);
                    let id = list.get(idx).map(|p| p.id.as_str()).unwrap_or("missing");
                    format!("prov-row-{id}").into()
                },
                move |st: &AppState, idx| {
                    let list = sorted_filtered_providers(st);
                    let Some(p) = list.get(idx).cloned() else {
                        return row().h(44.0);
                    };
                    let active = st.settings.selected_catalog_provider.as_deref() == Some(&p.id);
                    let has_cred = st.settings.provider_has_cred.contains(&p.id);
                    let svc_st = st.settings.model_service_prefs.settings.get(&p.id);
                    let fav = svc_st.map(|x| x.favorite).unwrap_or(false);
                    let enabled = svc_st.map(|x| x.enabled).unwrap_or(true);
                    let p_pick = p.clone();
                    row()
                        .key(format!("prov-item-{}", p.id))
                        .role("button")
                        .label(&p.display_name)
                        .w_full()
                        .h(40.0)
                        .px(8.0)
                        .radius(t.r_sm())
                        .fill(if active {
                            t.accent_soft
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .border(
                            t.hair,
                            if active {
                                t.accent.alpha(0.55)
                            } else {
                                rune::Color::TRANSPARENT
                            },
                        )
                        .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                        .control_feedback(t)
                        .focusable(true)
                        .on_press(move |s: &mut AppState| trigger_provider_select(s, p_pick.clone()))
                        .items_center()
                        .gap(8.0)
                        .child(brand_icons::provider_badge(
                            t,
                            &p.id,
                            p.custom_icon.as_deref(),
                            26.0,
                            16.0,
                        ))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(4.0)
                                        .child(
                                            text(&p.display_name)
                                                .font(t.body_medium())
                                                .color(if !enabled {
                                                    t.text_muted
                                                } else if active {
                                                    t.accent
                                                } else {
                                                    t.text
                                                })
                                                .truncate(),
                                        ),
                                )
                                .child({
                                    let (st_label, st_fg, _) =
                                        provider_status_label_and_color(st, t, &p);
                                    text(st_label).font(t.caption()).color(st_fg)
                                }),
                        )
                        .child(if fav {
                            icons::ic(&icons::STAR_FILLED, 12.0, t.warn)
                        } else {
                            theme::status_dot(
                                if has_cred && enabled {
                                    t.ok
                                } else {
                                    rune::Color::TRANSPARENT
                                },
                                6.0,
                            )
                        })
                },
            )
    };

    let left_pane = if stacked { col().w_full() } else { col().w(232.0) };
    let left_pane = left_pane
        .shrink_by(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.catalog_search)
                            .width(None)
                            .leading_icon(&icons::SEARCH).leading_icon_size(14.0)
                            .placeholder("搜索服务商…")
                            .on_edit(|s: &mut AppState| &mut s.settings.catalog_search)
                            .build(t.kit),
                    ),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(sort_tabs)
                .child(rune::el().grow(1.0))
                .child(theme::icon_btn(
                    t,
                    "provider-add-open",
                    &icons::PLUS,
                    "添加自定义服务商",
                    s.settings.add_provider_open,
                    false,
                    |s: &mut AppState, _| s.settings.add_provider_open = !s.settings.add_provider_open,
                )),
        )
        .child(
            col()
                .w_full()
                .h(if stacked { 140.0 } else { 468.0 })
                .min_h(0.0)
                .radius(t.r_md())
                .border(t.hair, t.border_subtle)
                .fill(t.bg_input)
                .clip_rounded(t.r_md())
                .padding(4.0)
                .scroll(ScrollSpec::default())
                .child(list_col),
        );

    let left_pane = if stacked && !s.settings.provider_picker_open {
        let selected = selected_id.as_ref().and_then(|id| s.settings.model_service_prefs
            .all_providers().into_iter().find(|p| &p.id == id)).map(|p| p.display_name);
        row().w_full().items_center().gap(8.0)
            .child(text(selected.as_deref().unwrap_or("服务商")).font(t.body_medium())
                .color(t.text).grow(1.0).min_w(0.0).truncate())
            .child(theme::action_btn(t, "provider-picker-toggle", "切换服务商", false, false,
                |s: &mut AppState, _| s.settings.provider_picker_open = true))
            .child(theme::icon_btn(t, "provider-add-open", &icons::PLUS, "添加自定义服务商",
                s.settings.add_provider_open, false, |s: &mut AppState, _| {
                    s.settings.add_provider_open = !s.settings.add_provider_open;
                }))
    } else if stacked {
        crate::glass::popover(left_pane.key("provider-picker").padding(t.s2()), t)
            .child(theme::action_btn(t, "provider-picker-toggle", "收起服务商列表", false, false,
            |s: &mut AppState, _| s.settings.provider_picker_open = false))
    } else { left_pane };
    let right_pane = if s.settings.add_provider_open {
        build_add_provider_card(s, t)
    } else if let Some(preset) = selected_id.and_then(|id| {
        s.settings
            .model_service_prefs
            .all_providers()
            .into_iter()
            .find(|p| p.id == id)
    }) {
        build_provider_detail(s, t, preset)
    } else {
        theme::card(t)
            .grow(1.0)
            .center()
            .child(text("请选择服务商或点击「+」添加自定义服务商").font(t.body()).color(t.text_muted))
    };

    let saved_card = build_saved_profiles_card(s, t);
    let panes = if stacked {
        col().w_full().gap(t.s4()).child(left_pane).child(right_pane.w_full())
    } else {
        row().w_full().items_start().gap(t.s4()).child(left_pane).child(right_pane)
    };

    col()
        .w_full()
        .gap(t.s4())
        .child(panes)
        .child(saved_card)
}

fn build_add_provider_card(s: &AppState, t: Tokens) -> El {
    let proto_tabs = theme::choice_group(
        t,
        "new-provider-proto",
        &["OpenAI 兼容", "Responses", "Anthropic", "Gemini"],
        s.settings.new_provider_protocol_idx,
        |s: &mut AppState, idx, _| s.settings.new_provider_protocol_idx = idx,
    );
    theme::card(t)
        .key("add-custom-provider-card")
        .grow(1.0)
        .min_w(0.0)
        .child(text("添加自定义模型服务商").font(t.section_title()).color(t.text))
        .child(
            text("仅需填写名称、协议与 Base URL；API Key 可选填写，保存后可直接获取实时模型列表。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.new_provider_name)
                .width(None)
                .placeholder("服务商名称（例如：中转站 / 公司内网网关）")
                .on_edit(|s: &mut AppState| &mut s.settings.new_provider_name)
                .build(t.kit),
        )
        .child(proto_tabs)
        .child(
            rune_kit::TextInput::new(&s.settings.new_provider_url)
                .width(None)
                .placeholder("Base URL（例如：https://api.example.com/v1）")
                .on_edit(|s: &mut AppState| &mut s.settings.new_provider_url)
                .build(t.kit),
        )
        .child(
            rune_kit::TextInput::new(&s.settings.new_provider_key)
                .width(None)
                .secure()
                .placeholder("可选：API Key（原子写入系统凭据库）")
                .on_edit(|s: &mut AppState| &mut s.settings.new_provider_key)
                .build(t.kit),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(theme::action_btn(
                    t,
                    "new-provider-cancel",
                    "取消",
                    false,
                    false,
                    |s: &mut AppState, _| s.settings.add_provider_open = false,
                ))
                .child(theme::action_btn(
                    t,
                    "new-provider-save",
                    "添加服务商",
                    true,
                    false,
                    |s: &mut AppState, _| {
                        let name = s.settings.new_provider_name.text.trim().to_string();
                        let url = s.settings.new_provider_url.text.trim().to_string();
                        let key = s.settings.new_provider_key.text.trim().to_string();
                        if name.is_empty() || url.is_empty() {
                            s.push_toast("请填写服务商名称与 Base URL", true);
                            return;
                        }
                        let protocol = match s.settings.new_provider_protocol_idx {
                            1 => SummaryProtocolKind::OpenAiResponses,
                            2 => SummaryProtocolKind::Anthropic,
                            3 => SummaryProtocolKind::Google,
                            _ => SummaryProtocolKind::OpenAiCompatible,
                        };
                        let id = format!("custom-{}", model_services::now_epoch_secs());
                        let badge: String = name.chars().take(2).collect::<String>().to_ascii_uppercase();
                        let preset = ProviderPreset {
                            id: id.clone(),
                            display_name: name,
                            short_badge: if badge.is_empty() { "AI".into() } else { badge },
                            description: "用户自定义模型服务商".into(),
                            protocol,
                            default_base_url: url.clone(),
                            supports_model_discovery: true,
                            requires_api_key: true,
                            supports_protocol_switch: matches!(
                                protocol,
                                SummaryProtocolKind::OpenAiCompatible
                                    | SummaryProtocolKind::OpenAiResponses
                            ),
                            custom_icon: None,
                            documentation_url: None,
                            is_custom: true,
                        };
                        s.settings.model_service_prefs.custom_providers.push(preset.clone());
                        s.settings.add_provider_open = false;
                        s.settings.new_provider_name.clear();
                        s.settings.new_provider_url.clear();
                        s.settings.new_provider_key.clear();
                        if let Some(d) = s.dispatcher() {
                            let prefs = s.settings.model_service_prefs.clone();
                            if key.is_empty() {
                                d.save_provider_service_prefs(prefs);
                            } else {
                                s.settings.summary_saves += 1;
                                d.save_provider_profile_key_only(
                                    id, None, Some(prefs), Some(protocol), Some(url), key,
                                );
                            }
                        }
                        trigger_provider_select(s, preset);
                        s.push_toast("已添加自定义服务商", false);
                    },
                )),
        )
}

fn build_provider_detail(s: &AppState, t: Tokens, preset: ProviderPreset) -> El {
    let pid = preset.id.clone();
    let svc_st = s.settings.model_service_prefs.settings.get(&pid).cloned().unwrap_or_default();
    let has_cred = s.settings.provider_has_cred.contains(
        s.settings.selected_profile_id.as_ref().unwrap_or(&pid)
    );
    let url_override = s.settings.catalog_base_url_override.text.trim().to_string();
    // Empty is the preset default for testing, discovery and activation alike.
    let eff_base = if url_override.is_empty() {
        preset.default_base_url.clone()
    } else {
        url_override
    };
    let models = filtered_models(s);
    let model_count = models.len();
    let model_ids: Vec<_> = models.iter().map(|m| m.id.clone()).collect();
    let total_model_count = s.settings.provider_live_models.len();
    let selected_model = s.settings.selected_catalog_model.clone();
    let loading = s.settings.provider_models_loading;

    // Capability warning if user picked an incompatible model (e.g. mimo-v2-tts).
    let selected_incompat_warning = selected_model.as_deref().and_then(|mid| {
        let cap = s
            .settings
            .provider_live_models
            .iter()
            .find(|m| m.id == mid)
            .map(|m| m.effective_capability())
            .unwrap_or_else(|| model_services::classify_model(mid, None));
        if !cap.is_summary_compatible() {
            Some(format!(
                "警告：当前模型「{mid}」识别为 {}，不能用于笔记总结或问答（如识别有误可点击模型行右侧能力标签修正）。",
                cap.label_zh()
            ))
        } else {
            None
        }
    });

    // Status line (loading / unconfigured / failed / expired / unsupported / empty / updated)
    let status_el = if loading {
        row().gap(6.0).items_center().child(theme::status_dot(t.accent, 6.0)).child(
            text("正在向服务商请求实时模型列表…").font(t.caption()).color(t.accent_text),
        )
    } else if s.settings.provider_discovery_unsupported {
        row().gap(6.0).items_center().child(theme::status_dot(t.warn, 6.0)).child(
            text("该服务商不支持模型枚举，请在下方手动添加模型 ID。")
                .font(t.caption())
                .color(t.warn)
                .wrap(),
        )
    } else if let Some(err) = &s.settings.provider_discovery_error {
        let prefix = if total_model_count > 0 {
            "刷新失败（已保留上次缓存）："
        } else {
            "获取失败："
        };
        row().gap(6.0).items_center().child(theme::status_dot(t.err, 6.0)).child(
            text(format!("{prefix}{err}")).font(t.caption()).color(t.err).wrap(),
        )
    } else if !has_cred && preset.requires_api_key && total_model_count == 0 {
        row().gap(6.0).items_center().child(theme::status_dot(t.warn, 6.0)).child(
            text("尚未配置 API Key：填写上方密钥与地址后，可直接点击「获取模型」，无需先选模型。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
    } else if total_model_count == 0 {
        row().gap(6.0).items_center().child(theme::status_dot(t.text_muted, 6.0)).child(
            text("暂无缓存模型，点击「获取模型」拉取实时列表，或手动添加模型 ID。")
                .font(t.caption())
                .color(t.text_muted),
        )
    } else {
        let age = format_cache_age(
            s.settings.provider_last_fetched_secs,
            s.settings.provider_cache_stale,
        );
        row().gap(6.0).items_center().child(
            theme::status_dot(if s.settings.provider_cache_stale { t.warn } else { t.ok }, 6.0),
        ).child(
            text(format!("共 {total_model_count} 个模型 · 缓存 {age}"))
                .font(t.caption())
                .color(if s.settings.provider_cache_stale { t.warn } else { t.text_muted }),
        )
    };

    // Capability filter bar
    let mut cap_bar = row().w_full().gap(4.0).flex_wrap().items_center();
    let all_active = s.settings.provider_cap_filter.is_none();
    cap_bar = cap_bar.child(theme::choice(
        t,
        "cap-filter-all",
        "全部",
        all_active,
        |s: &mut AppState, _| s.settings.provider_cap_filter = None,
    ));
    for cap in [
        ModelCapability::Chat,
        ModelCapability::Multimodal,
        ModelCapability::Embedding,
        ModelCapability::Rerank,
        ModelCapability::Tts,
        ModelCapability::Asr,
        ModelCapability::ImageGen,
        ModelCapability::Unknown,
    ] {
        let active = s.settings.provider_cap_filter == Some(cap);
        cap_bar = cap_bar.child(theme::choice(
            t,
            &format!("cap-filter-{}", cap.short_label()),
            cap.short_label(),
            active,
            move |s: &mut AppState, _| {
                s.settings.provider_cap_filter = if active { None } else { Some(cap) };
            },
        ));
    }

    // Virtualized model list
    let pid_ov = pid.clone();
    let base_ov = eff_base.clone();
    let model_list = if loading && model_count == 0 {
        theme::skeleton(t, "models-skeleton", "正在获取模型…", 4).padding(12.0)
    } else if model_count == 0 {
        col().w_full().padding(12.0).child(
            text("当前筛选条件下无可用模型，可调整筛选或手动添加。")
                .font(t.caption()).color(t.text_muted).wrap(),
        )
    } else {
        col()
            .key("provider-model-virtual-list")
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                model_count,
                34.0,
                move |_: &AppState, idx| {
                    let id = model_ids.get(idx).map(String::as_str).unwrap_or("missing");
                    format!("pm-{id}").into()
                },
                move |st: &AppState, idx| {
                    let Some(m) = models.get(idx) else {
                        return row().h(34.0);
                    };
                    let active_m = st.settings.selected_catalog_model.as_deref() == Some(&m.id);
                    let cap = m.effective_capability();
                    let compatible = cap.is_summary_compatible();
                    let mid_pick = m.id.clone();
                    let mid_cap = m.id.clone();
                    let pid_cap = pid_ov.clone();
                    let base_cap = base_ov.clone();
                    let mid_del = m.id.clone();
                    let pid_del = pid_ov.clone();
                    let base_del = base_ov.clone();
                    let is_manual = m.source == ModelSource::Manual;

                    let mut r = row()
                        .role("button")
                        .label(&m.id)
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .radius(t.r_sm())
                        .items_center()
                        .gap(6.0)
                        .fill(if active_m { t.accent_soft } else { rune::Color::TRANSPARENT })
                        .border(
                            t.hair,
                            if active_m { t.accent.alpha(0.55) } else { rune::Color::TRANSPARENT },
                        )
                        .hover_fill(if active_m { t.accent_soft } else { t.bg_hover })
                        .control_feedback(t)
                        .focusable(true)
                        .on_press(move |s: &mut AppState| {
                            s.settings.selected_catalog_model = Some(mid_pick.clone());
                        })
                        .child(brand_icons::model_badge(t, &m.id, &pid_ov, 18.0, 12.0))
                        .child(
                            text(&m.id)
                                .font(t.mono())
                                .color(if active_m {
                                    t.accent_text
                                } else if !compatible {
                                    t.text_muted
                                } else {
                                    t.text
                                })
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        );
                    let pid = pid_ov.clone();
                    let mid = m.id.clone();
                    let favorite = st.settings.model_service_prefs.settings.get(&pid)
                        .is_some_and(|p| p.favorite_models.contains(&mid));
                    r = r.child(theme::icon_btn(t, &format!("pm-star-{mid}"),
                        if favorite { &icons::STAR_FILLED } else { &icons::STAR },
                        if favorite { "取消收藏模型" } else { "收藏模型" }, favorite, false,
                        move |s: &mut AppState, _| {
                            let prefs = s.settings.model_service_prefs.settings.entry(pid.clone()).or_default();
                            if !prefs.favorite_models.remove(&mid) {
                                prefs.favorite_models.insert(mid.clone());
                            }
                            if let Some(d) = s.dispatcher() {
                                d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                            }
                        }));
                    if is_manual {
                        r = r.child(theme::pill(t, "手动", t.info, t.info_soft));
                    }
                    // Clickable capability pill lets user manually override unknown/misclassified models.
                    r = r.child(
                        row()
                            .role("button")
                            .label(format!("切换能力分类：{}", cap.label_zh()))
                            .help("点击手动切换该模型能力分类")
                            .key(format!("pm-cap-{}", m.id))
                            .focusable(true)
                            .hover_fill(t.bg_hover)
                            .control_feedback(t)
                            .h(24.0)
                            .px(7.0)
                            .radius(t.r_sm())
                            .center()
                            .fill(if compatible { t.ok_soft } else { t.warn_soft })
                            .on_press(move |s: &mut AppState| {
                                let next = cap.next_manual();
                                if let Some(d) = s.dispatcher() {
                                    d.set_model_capability_override(
                                        pid_cap.clone(),
                                        base_cap.clone(),
                                        mid_cap.clone(),
                                        Some(next),
                                    );
                                }
                            })
                            .child(
                                text(format!("{} ↻", cap.short_label()))
                                    .font(t.caption())
                                    .color(if compatible { t.ok } else { t.warn }),
                            ),
                    );
                    if is_manual {
                        r = r.child(theme::icon_btn(
                            t,
                            &format!("pm-del-{}", m.id),
                            &icons::TRASH,
                            "移除手动模型",
                            false,
                            false,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    d.remove_manual_model(
                                        pid_del.clone(),
                                        base_del.clone(),
                                        mid_del.clone(),
                                    );
                                }
                            },
                        ));
                    }
                    r
                },
            )
    };

    let active_prof_id = s.settings.selected_profile_id.clone();
    let provider_profiles = s.settings.model_service_prefs.profiles_for(&pid);
    let active_prof_entry = active_prof_id
        .as_deref()
        .and_then(|aid| provider_profiles.iter().find(|p| p.profile_id == aid).cloned());
    let eff_proto = active_prof_entry
        .as_ref()
        .map(|p| p.protocol)
        .unwrap_or_else(|| s.settings.model_service_prefs.effective_protocol(&preset));
    let (st_label, st_fg, st_bg) = provider_status_label_and_color(s, t, &preset);

    let pid_fav = pid.clone();
    let pid_en = pid.clone();
    let pid_del_custom = pid.clone();
    let pid_key_save = pid.clone();
    let pid_fetch = pid.clone();
    let pid_test = pid.clone();
    let pid_manual = pid.clone();
    let base_fetch = eff_base.clone();
    let base_test = eff_base.clone();
    let base_manual = eff_base.clone();
    let proto_fetch = eff_proto;
    let proto_test = eff_proto;
    let proto_save = eff_proto;
    let prof_key_save = active_prof_id.clone();
    let prof_fetch = active_prof_id.clone();
    let prof_test = active_prof_id.clone();

    let mut header_actions = row().items_center().gap(4.0);
    header_actions = header_actions
        .child(theme::icon_btn(
            t,
            "provider-fav-btn",
            if svc_st.favorite { &icons::STAR_FILLED } else { &icons::STAR },
            if svc_st.favorite { "取消收藏" } else { "收藏服务商" },
            svc_st.favorite,
            false,
            move |s: &mut AppState, _| {
                let entry = s.settings.model_service_prefs.settings.entry(pid_fav.clone()).or_default();
                entry.favorite = !entry.favorite;
                if let Some(d) = s.dispatcher() {
                    d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                }
            },
        ))
        .child(theme::choice(
            t,
            "provider-enable-toggle",
            if svc_st.enabled { "已启用" } else { "已停用" },
            svc_st.enabled,
            move |s: &mut AppState, _| {
                let entry = s.settings.model_service_prefs.settings.entry(pid_en.clone()).or_default();
                entry.enabled = !entry.enabled;
                if let Some(d) = s.dispatcher() {
                    d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                }
            },
        ));
    if preset.is_custom {
        header_actions = header_actions.child(theme::icon_btn(
            t,
            "provider-delete-custom",
            &icons::TRASH,
            "删除自定义服务商",
            false,
            false,
            move |s: &mut AppState, _| {
                s.settings
                    .model_service_prefs
                    .custom_providers
                    .retain(|p| p.id != pid_del_custom);
                s.settings.selected_catalog_provider = None;
                if let Some(d) = s.dispatcher() {
                    d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                }
                s.push_toast("已移除自定义服务商", false);
            },
        ));
    }

    // Protocol toggle bar for OpenAI & multi-protocol gateways (avoids duplicate OpenAI entries).
    let protocol_bar = if preset.supports_protocol_switch || preset.is_custom {
        let pid_compat = pid.clone();
        let pid_resp = pid.clone();
        let prof_compat = active_prof_id.clone();
        let prof_resp = active_prof_id.clone();
        let is_resp = eff_proto == SummaryProtocolKind::OpenAiResponses;
        Some(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .flex_wrap()
                .child(text("接口协议：").font(t.caption()).color(t.text_secondary))
                .child(theme::choice(
                    t,
                    "provider-proto-compat",
                    "OpenAI Compatible",
                    !is_resp,
                    move |s: &mut AppState, _| {
                        s.settings.reset_connection_test();
                        let st = s.settings.model_service_prefs.settings.entry(pid_compat.clone()).or_default();
                        st.protocol_override = Some(SummaryProtocolKind::OpenAiCompatible);
                        if let Some(aid) = &prof_compat {
                            if let Some(pe) = s.settings.model_service_prefs.profiles.get_mut(aid) {
                                pe.protocol = SummaryProtocolKind::OpenAiCompatible;
                            }
                        }
                        if let Some(d) = s.dispatcher() {
                            d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                        }
                    },
                ))
                .child(theme::choice(
                    t,
                    "provider-proto-responses",
                    "OpenAI Responses",
                    is_resp,
                    move |s: &mut AppState, _| {
                        s.settings.reset_connection_test();
                        let st = s.settings.model_service_prefs.settings.entry(pid_resp.clone()).or_default();
                        st.protocol_override = Some(SummaryProtocolKind::OpenAiResponses);
                        if let Some(aid) = &prof_resp {
                            if let Some(pe) = s.settings.model_service_prefs.profiles.get_mut(aid) {
                                pe.protocol = SummaryProtocolKind::OpenAiResponses;
                            }
                        }
                        if let Some(d) = s.dispatcher() {
                            d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                        }
                    },
                )),
        )
    } else {
        None
    };

    // Multi-profile switcher bar (supports multiple independent keys/endpoints/caches per provider).
    let mut profile_bar = row()
        .w_full()
        .items_center()
        .gap(6.0)
        .flex_wrap()
        .child(text("配置档：").font(t.caption()).color(t.text_secondary));
    for pe in &provider_profiles {
        let is_sel = active_prof_id.as_deref() == Some(pe.profile_id.as_str());
        let preset_cp = preset.clone();
        let pe_cp = pe.clone();
        profile_bar = profile_bar.child(theme::choice(
            t,
            &format!("prof-tab-{}", pe.profile_id),
            &pe.display_name,
            is_sel,
            move |s: &mut AppState, _| {
                trigger_profile_select(s, preset_cp.clone(), Some(pe_cp.clone()));
            },
        ).max_w(230.0).help(&pe.display_name));
    }
    let default_prof_id = model_services::ProviderProfileEntry::default_profile_id(&pid);
    if let Some(aid) = active_prof_id.as_deref() {
        if aid != default_prof_id && provider_profiles.len() > 1 {
            let aid_del = aid.to_string();
            profile_bar = profile_bar.child(theme::icon_btn(
                t,
                "prof-delete-btn",
                &icons::TRASH,
                "删除当前副配置档",
                false,
                false,
                move |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.delete_provider_profile(aid_del.clone());
                    }
                },
            ));
        }
    }
    profile_bar = profile_bar.child(theme::icon_label_btn(
        t,
        "prof-add-btn",
        &icons::PLUS,
        "新建配置档",
        false,
        false,
        |s: &mut AppState, _| {
            s.settings.adding_profile_open = !s.settings.adding_profile_open;
            s.settings.new_profile_name.clear();
        },
    ));

    let mut card = theme::card(t)
        .grow(1.0)
        .min_w(0.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(brand_icons::provider_badge(
                    t,
                    &preset.id,
                    preset.custom_icon.as_deref(),
                    34.0,
                    20.0,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            row()
                                .items_center()
                                .gap(6.0)
                                .w_full().flex_wrap()
                                .child(text(&preset.display_name).wrap().font(t.section_title()).color(t.text))
                                .child(theme::pill(t, st_label, st_fg, st_bg))
                                .child(theme::pill(
                                    t,
                                    theme::protocol_label(eff_proto),
                                    t.text_muted,
                                    t.bg_active,
                                )),
                        )
                        .child(text(&preset.description).font(t.caption()).color(t.text_muted).truncate()),
                )
                .child(header_actions),
        )
        .child(text("连接信息").font(t.section_title()).color(t.text))
        .child(profile_bar);

    if s.settings.adding_profile_open {
        let pid_newp = pid.clone();
        let base_newp = eff_base.clone();
        let proto_newp = eff_proto;
        let preset_newp = preset.clone();
        card = card.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.new_profile_name)
                            .width(None)
                            .placeholder("新配置档名称（例如：工作账号 / 备用中转）")
                            .on_edit(|s: &mut AppState| &mut s.settings.new_profile_name)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    "prof-create-confirm",
                    "创建",
                    false,
                    false,
                    move |s: &mut AppState, _| {
                        let name = s.settings.new_profile_name.text.trim().to_string();
                        if name.is_empty() {
                            s.push_toast("请输入新配置档名称", true);
                            return;
                        }
                        let new_id = format!("catalog-{pid_newp}-{}", model_services::now_epoch_secs());
                        let entry = model_services::ProviderProfileEntry {
                            profile_id: new_id.clone(),
                            provider_id: pid_newp.clone(),
                            display_name: name,
                            protocol: proto_newp,
                            base_url: base_newp.clone(),
                            selected_model: None,
                            enabled: true,
                            last_used_at: None,
                            last_test_ok: None,
                            last_test_message: None,
                        };
                        s.settings.model_service_prefs.upsert_profile(entry.clone());
                        s.settings.adding_profile_open = false;
                        s.settings.new_profile_name.clear();
                        if let Some(d) = s.dispatcher() {
                            d.save_provider_service_prefs(s.settings.model_service_prefs.clone());
                        }
                        trigger_profile_select(s, preset_newp.clone(), Some(entry));
                        s.push_toast("已创建独立配置档，请填写对应 API Key", false);
                    },
                )),
        );
    }

    if let Some(pb) = protocol_bar {
        let open = s.settings.provider_advanced_open;
        card = card.child(theme::action_btn(t, "provider-advanced-toggle",
            if open { "收起高级参数" } else { "高级参数 · 接口协议" }, false, false,
            |s: &mut AppState, _| s.settings.provider_advanced_open = !s.settings.provider_advanced_open));
        if open {
            card = card.child(pb);
        }
    }

    card = card
        .child(text("接口地址").font(t.label()).color(t.text_secondary))
        .child(
            rune_kit::TextInput::new(&s.settings.catalog_base_url_override)
                .width(None)
                .placeholder(&format!("Base URL（留空使用默认：{}）", preset.default_base_url))
                .on_edit(|s: &mut AppState| &mut s.settings.catalog_base_url_override)
                .on_change(|s: &mut AppState, _| s.settings.reset_connection_test())
                .build(t.kit),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.catalog_api_key)
                            .width(None)
                            .secure()
                            .placeholder(if has_cred {
                                "API Key 已安全保存（留空保持不变，输入可更新）"
                            } else {
                                "API Key（输入后可直接保存或获取模型）"
                            })
                            .on_edit(|s: &mut AppState| &mut s.settings.catalog_api_key)
                            .on_change(|s: &mut AppState, _| s.settings.reset_connection_test())
                            .build(t.kit).key("provider-credential-input"),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    "provider-save-key-btn",
                    "仅保存凭据",
                    false,
                    s.settings.summary_saves > 0,
                    move |s: &mut AppState, _| {
                        let key = s.settings.catalog_api_key.text.trim().to_string();
                        let url = s.settings.catalog_base_url_override.text.trim().to_string();
                        if let Some(d) = s.dispatcher() {
                            s.settings.summary_saves += 1;
                            d.save_provider_profile_key_only(
                                pid_key_save.clone(),
                                prof_key_save.clone(),
                                None,
                                Some(proto_save),
                                Some(url),
                                key,
                            );
                            s.settings.catalog_api_key.clear();
                        } else {
                            s.push_toast("演示模式：已保存凭据", false);
                        }
                    },
                )),
        );
    if let Some((ok, msg)) = &s.settings.connection_status {
        card = card.child(text(msg).key("provider-inline-connection-status")
            .font(t.caption()).color(if *ok { t.ok } else { t.err }).wrap());
    }
    card = card.child(text("获取与测试").font(t.section_title()).color(t.text))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(status_el)
                .child(rune::el().grow(1.0))
                .child(if loading {
                    theme::danger_btn(t, "provider-cancel-fetch", "取消", |s: &mut AppState, _| {
                        s.settings.discovery_cancel.store(true, Ordering::SeqCst);
                        s.settings.provider_models_loading = false;
                    })
                } else {
                    theme::icon_label_btn(
                        t,
                        "provider-refresh-models",
                        &icons::REFRESH,
                        if total_model_count == 0 { "获取模型" } else { "刷新模型" },
                        false,
                        false,
                        move |s: &mut AppState, _| {
                            s.settings.discovery_cancel.store(true, Ordering::SeqCst);
                            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                            s.settings.discovery_cancel = cancel.clone();
                            s.settings.discovery_request_id = s.settings.discovery_request_id.wrapping_add(1);
                            let req_id = s.settings.discovery_request_id;
                            let key = s.settings.catalog_api_key.text.trim().to_string();
                            if let Some(d) = s.dispatcher() {
                                s.settings.provider_models_loading = true;
                                s.settings.provider_discovery_error = None;
                                d.discover_provider_models(
                                    pid_fetch.clone(),
                                    prof_fetch.clone(),
                                    proto_fetch,
                                    base_fetch.clone(),
                                    (!key.is_empty()).then_some(key),
                                    true,
                                    req_id,
                                    cancel,
                                );
                            } else {
                                s.push_toast("演示模式下不发起外网模型枚举", false);
                            }
                        },
                    )
                })
                .child(theme::action_btn(
                    t,
                    "catalog-test-btn",
                    if s.settings.connection_testing { "正在测试…" } else { "测试连接" },
                    false,
                    s.settings.connection_testing,
                    move |s: &mut AppState, _| {
                        let key = s.settings.catalog_api_key.text.trim().to_string();
                        if let Some(d) = s.dispatcher() {
                            s.settings.reset_connection_test();
                            s.settings.connection_testing = true;
                            d.test_provider_service_connection(
                                s.settings.connection_test_id, pid_test.clone(),
                                prof_test.clone(),
                                proto_test,
                                base_test.clone(),
                                (!key.is_empty()).then_some(key),
                            );
                        } else {
                            s.settings.connection_status = Some((true, "演示模式：连接正常".into()));
                        }
                    },
                )),
        );

    card = card
        .child(text("选择模型").font(t.section_title()).color(t.text))
        .child(text("按能力筛选模型，点击模型右侧的分类可切换能力。")
            .font(t.caption()).color(t.text_muted).wrap())
        .child(theme::segmented_tabs(t, "model-filter", &["全部模型", "收藏", "最近启用"],
            s.settings.model_filter, |s: &mut AppState, idx, _| s.settings.model_filter = idx))
        .child(cap_bar)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.catalog_model_search)
                            .width(None)
                            .placeholder("筛选当前服务商下的模型…")
                            .on_edit(|s: &mut AppState| &mut s.settings.catalog_model_search)
                            .build(t.kit),
                    ),
                )
                .child(theme::pill(
                    t,
                    &format!("{model_count} 项"),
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
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.manual_model_input)
                            .width(None)
                            .placeholder("手动添加模型 ID（刷新不会覆盖，如：deepseek-reasoner）")
                            .on_edit(|s: &mut AppState| &mut s.settings.manual_model_input)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    "provider-add-manual-model",
                    "添加模型",
                    false,
                    false,
                    move |s: &mut AppState, _| {
                        let mid = s.settings.manual_model_input.text.trim().to_string();
                        if mid.is_empty() {
                            s.push_toast("请输入模型 ID", true);
                            return;
                        }
                        s.settings.selected_catalog_model = Some(mid.clone());
                        s.settings.manual_model_input.clear();
                        if let Some(d) = s.dispatcher() {
                            d.add_manual_model(
                                pid_manual.clone(),
                                base_manual.clone(),
                                mid,
                                s.settings.manual_model_cap,
                            );
                        } else {
                            let scope = model_services::manual_scope_key(&pid_manual, &base_manual);
                            let added = s.settings.model_cache.add_manual_model(&scope, mid, None);
                            s.settings.provider_live_models.insert(0, added);
                            s.push_toast("演示模式：已添加手动模型", false);
                        }
                    },
                )),
        );
    if let Some(warn_msg) = selected_incompat_warning {
        card = card.child(
            row()
                .key("model-incompat-warning")
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(t.warn_soft)
                .border(t.hair, t.warn.alpha(0.45))
                .child(
                    text(warn_msg)
                        .font(t.caption())
                        .color(t.warn)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }

    card
}

/// Sibling of the settings viewport. The last form field can scroll fully above this row.
pub(crate) fn save_bar(s: &AppState, t: Tokens) -> Option<El> {
    if s.settings.add_provider_open { return None; }
    let pid = s.settings.selected_catalog_provider.clone()
        .or_else(|| sorted_filtered_providers(s).first().map(|p| p.id.clone()))?;
    let prefs = &s.settings.model_service_prefs;
    let preset = prefs.all_providers().into_iter().find(|p| p.id == pid)?;
    let profile_id = s.settings.selected_profile_id.clone();
    let profile = profile_id.as_ref().and_then(|id| prefs.profiles.get(id));
    let name = profile.map(|p| p.display_name.clone());
    let protocol = profile.map(|p| p.protocol).unwrap_or_else(|| prefs.effective_protocol(&preset));
    let selected = s.settings.selected_catalog_model.as_deref().unwrap_or_default();
    let compatible = s.settings.provider_live_models.iter().find(|m| m.id == selected)
        .map(|m| m.effective_capability()).unwrap_or_else(|| model_services::classify_model(selected, None))
        .is_summary_compatible();
    let base = s.settings.catalog_base_url_override.text.trim();
    let url = if base.is_empty() { &preset.default_base_url } else { base };
    let expected_id = profile_id.clone()
        .unwrap_or_else(|| model_services::ProviderProfileEntry::default_profile_id(&pid));
    let unchanged = s.active_summary_profile().is_some_and(|p| {
        p.id == expected_id && p.enabled && p.model == selected
            && model_services::normalize_base_url(url) == model_services::normalize_base_url(&p.base_url)
            && p.provider == model_services::protocol_to_summary_provider(protocol, &pid)
            && s.settings.catalog_api_key.text.trim().is_empty()
    });
    let saving = s.settings.summary_saves > 0;
    let status = if saving { "保存中…" } else if selected.is_empty() { "请选择模型" }
        else if !compatible { "不适用总结" } else if unchanged { "已启用" } else { "待保存" };
    let label = format!("{} · {}", preset.display_name, if selected.is_empty() { "未选择" } else { selected });
    Some(row().key("provider-fixed-save-bar").w_full().shrink_by(0.0)
        .items_center().gap(10.0).px(t.s5()).py(t.s3())
        .fill(t.bg_elevated).border_sides([t.hair, 0.0, 0.0, 0.0], t.border)
        .child(text(&label).font(t.body_medium()).color(t.text).grow(1.0).min_w(0.0).help(&label).truncate())
        .child(text(status).key(format!("model-save-status-{status}")).font(t.caption()).color(t.text_secondary))
        .child(theme::action_btn(t, "catalog-save-btn", "保存并启用", true,
            saving || selected.is_empty() || !compatible,
            move |s: &mut AppState, _| {
                let Some(model) = s.settings.selected_catalog_model.clone() else { return };
                let base = s.settings.catalog_base_url_override.text.trim().to_owned();
                if let Some(d) = s.dispatcher() {
                    s.settings.summary_saves += 1;
                    d.save_and_activate_provider_profile(
                        pid.clone(), profile_id.clone(), name.clone(), Some(protocol), model,
                        (!base.is_empty()).then_some(base), s.settings.catalog_api_key.text.trim().to_owned(),
                    );
                    s.settings.catalog_api_key.clear();
                } else {
                    s.push_toast("演示模式：已保存总结模型配置", false);
                }
            })))
}

fn build_saved_profiles_card(s: &AppState, t: Tokens) -> El {
    let mut saved_card = theme::card(t)
        .w_full()
        .child(text("已保存的总结配置档").font(t.section_title()).color(t.text));
    if let Some(p) = &s.settings.profiles {
        let active_id = p.active_summary_profile_id.as_deref();
        if p.summary_profiles.is_empty() {
            saved_card = saved_card.child(
                text("尚未保存任何总结配置档；请在上方配置并启用。")
                    .font(t.caption())
                    .color(t.text_muted),
            );
        } else {
            for sp in &p.summary_profiles {
                let is_active = active_id == Some(sp.id.as_str());
                let sid_act = sp.id.clone();
                let sid_del = sp.id.clone();
                let sid_rev = sp.id.clone();
                let sname_del = sp.name.clone();
                saved_card = saved_card.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .radius(t.r_sm())
                        .fill(if is_active { t.accent_soft } else { t.bg_elevated })
                        .border(t.hair, if is_active { t.accent.alpha(0.55) } else { t.border_subtle })
                        .items_center()
                        .gap(8.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(6.0)
                                        .child(theme::status_dot(
                                            if is_active { t.ok } else { t.text_muted },
                                            6.0,
                                        ))
                                        .child(text(&sp.name).font(t.body_medium()).color(t.text).min_w(0.0).truncate().help(&sp.name)),
                                )
                                .child(
                                    text(format!("{} · {}", sp.model, sp.base_url))
                                        .font(t.mono())
                                        .color(t.text_muted)
                                        .truncate(),
                                ),
                        )
                        .child(theme::action_btn(
                            t,
                            &format!("sum-rev-{}", sp.id),
                            "凭据",
                            false,
                            false,
                            {
                                let sname_rev = sp.name.clone();
                                move |s: &mut AppState, _| {
                                    if let Some(d) = s.dispatcher() {
                                        d.reveal_summary_credential(
                                            sid_rev.clone(),
                                            sname_rev.clone(),
                                        );
                                    }
                                }
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            &format!("sum-act-{}", sp.id),
                            if is_active { "使用中" } else { "启用" },
                            is_active,
                            is_active,
                            move |s: &mut AppState, _| {
                                if let Some(d) = s.dispatcher() {
                                    s.settings.summary_saves += 1;
                                    d.set_active_profile("summary", sid_act.clone());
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
                                    profile_id: sid_del.clone(),
                                    name: sname_del.clone(),
                                });
                            },
                        )),
                );
            }
        }
    }
    if let (Some(lbl), Some(val)) = (
        s.settings.revealed_secret_label.as_deref(),
        s.settings.revealed_secret_value.as_deref(),
    ) {
        let copy_val = val.to_string();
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
                .child(text(format!("{lbl}：{val}")).font(t.mono()).color(t.warn).grow(1.0).truncate())
                .child(theme::action_btn(
                    t,
                    "sum-cred-copy",
                    "复制",
                    false,
                    false,
                    move |s: &mut AppState, tx: &mut rune::Tx| {
                        tx.copy(copy_val.clone());
                        s.push_toast("已复制凭据", false);
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "sum-cred-hide",
                    "隐藏",
                    false,
                    false,
                    |s: &mut AppState, _| s.settings.clear_revealed_secret(),
                )),
        );
    }
    saved_card
}
