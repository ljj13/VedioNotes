//! Exercise actual pointer hits as well as layout at the supported window sizes.
use crate::{scenes, state::{AppState, Route}, theme::DensityMode};
use rune::Runtime;

fn runtime(scene: &str, size: (f32, f32), scale: f32, sidebar: f32) -> Runtime<AppState> {
    let mut s = AppState::default();
    let (_, init) = scenes::SCENES.iter().find(|(name, _)| *name == scene).unwrap();
    init(&mut s);
    s.nav.sidebar_width = sidebar;
    s.nav.reduce_motion = true;
    let mut rt = Runtime::new(s, super::root_view, size, rune::Env::new(true, scale));
    rt.frame(0.0);
    rt
}

fn visible(rt: &Runtime<AppState>, key: &str, width: f32, height: f32) -> (f32, f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    let ([left, top, w, h], _) = rt.presented(key).expect("presented element");
    assert!(left >= 0.0 && top >= 0.0 && left + w <= width + 0.5 && top + h <= height + 0.5,
        "{key} outside viewport at {left}, {top}, {w}, {h}");
    assert!(x >= 0.0 && x < width && y >= 0.0 && y < height, "{key} at {x}, {y}");
    (x, y)
}

fn click(rt: &mut Runtime<AppState>, key: &str, width: f32, height: f32) {
    visible(rt, key, width, height);
    rt.click(key);
}

#[test]
fn home_recent_notes_survive_library_filtering() {
    for scale in [1.0, 1.25, 2.0] {
        let mut rt = runtime("home-light", (960.0, 640.0), scale, 216.0);
        rt.state.library.entries.clear();
        rt.state.library.selected_id = None;
        rt.state.library.search_input.replace_text("未命中");
        rt.invalidate();
        rt.frame(0.05);
        for id in 1..=3 {
            visible(&rt, &format!("home-note-{id}"), 960.0, 640.0);
        }
        click(&mut rt, "home-note-3", 960.0, 640.0);
        assert_eq!(rt.state.nav.route, Route::Library);
        assert_eq!(rt.state.library.selected_id, Some(3));
        assert!(rt.find("library-reader-pane").is_some());
        assert_eq!(rt.state.library.search_input.text, "未命中");
    }
}

#[test]
fn minimum_window_task_and_recovery_actions_are_reachable() {
    let size = (860.0, 560.0);
    let mut rt = runtime("tasks-dark", size, 1.0, 320.0);
    let failed = rt.state.tasks.iter().find(|rec| {
        rec.state == vedionotes_core::task_store::TaskState::Failed
    }).unwrap().id;
    click(&mut rt, &format!("task-retry-{failed}"), size.0, size.1);
    assert_eq!(rt.state.nav.route, Route::Create);
    let mut rt = runtime("error-dark", size, 1.25, 320.0);
    click(&mut rt, "err-open-logs", size.0, size.1);
    assert_eq!(rt.state.nav.route, Route::Settings);
    assert_eq!(rt.state.nav.settings_tab, crate::state::SettingsTab::Data);
    let mut rt = runtime("create-local-narrow", size, 1.0, 320.0);
    click(&mut rt, "create-start-btn", size.0, size.1);
    assert_eq!(rt.state.nav.route, Route::Progress);
    click(&mut rt, "progress-bg-btn", size.0, size.1);
    assert_eq!(rt.state.nav.route, Route::Library);
}

#[test]
fn empty_results_never_fall_back_to_normal_rows() {
    let mut rt = runtime("library-semantic", (960.0, 640.0), 1.0, 216.0);
    for busy in [false, true, false] {
        rt.state.library.semantic_busy = busy;
        rt.invalidate();
        rt.frame(0.05);
        assert!(rt.find("library-semantic-results").is_some());
        assert!(rt.find("library-virtual-list").is_none());
    }
    let mut rt = runtime("library-filter-empty", (960.0, 640.0), 1.25, 216.0);
    click(&mut rt, "library-reset", 960.0, 640.0);
    assert!(rt.state.library.search_input.text.is_empty());
    assert!(rt.find("lib-row-1").is_some());
    let rt = runtime("library-read-error", (960.0, 640.0), 1.0, 216.0);
    visible(&rt, "lib-read-retry", 960.0, 640.0);
}

#[test]
fn narrow_provider_picker_and_add_form_preserve_edits() {
    let mut rt = runtime("settings-ai-openai-profiles", (860.0, 560.0), 1.0, 320.0);
    let (_, list_y) = visible(&rt, "provider-add-open", 860.0, 560.0);
    let (save_x, save_y) = rt.find("catalog-save-btn").unwrap();
    assert!((324.0..860.0).contains(&save_x) && save_y > list_y);
    rt.state.settings.catalog_base_url_override.replace_text("https://example.org");
    rt.state.nav.density = DensityMode::Compact;
    rt.invalidate();
    rt.frame(0.05);
    click(&mut rt, "provider-picker-toggle", 860.0, 560.0);
    assert!(rt.state.settings.provider_picker_open);
    click(&mut rt, "provider-picker-toggle", 860.0, 560.0);
    assert!(!rt.state.settings.provider_picker_open);
    click(&mut rt, "provider-add-open", 860.0, 560.0);
    assert!(rt.state.settings.add_provider_open);
    assert_eq!(rt.state.settings.catalog_base_url_override.text, "https://example.org");
}

#[test]
fn check_scene_layouts_at_supported_breakpoints() {
    let mut issues = Vec::new();
    for (w, h, scale, sidebar) in [
        (860., 560., 1., 320.), (960., 640., 1.25, 216.),
        (1280., 800., 2., 216.), (1440., 900., 1., 216.),
    ] {
        for (name, _) in scenes::SCENES {
            let rt = runtime(name, (w, h), scale, sidebar);
            for warning in rt.overflow_warnings() {
                issues.push(format!("{name} {w}×{h} {}", warning.message));
            }
        }
    }
    assert!(issues.is_empty(), "{}", issues.join("\n"));
}

#[test]
fn system_theme_and_keyboard_focus_follow_the_environment() {
    for dark in [true, false] {
        let mut rt = runtime("home-system-compact", (960.0, 640.0), 1.0, 216.0);
        assert_eq!(rt.state.is_dark(dark), dark);
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: Default::default() });
        rt.frame(0.05);
        let first = rt.presented_focus_key().unwrap().to_owned();
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: Default::default() });
        rt.frame(0.05);
        assert_ne!(rt.presented_focus_key().unwrap(), first);
    }
}

#[test]
fn first_note_repairs_summary_and_preserves_draft() {
    use crate::state::{AiSubTab, SettingsTab};
    let mut rt = runtime("home-first-use", (960.0, 640.0), 1.25, 216.0);
    rt.state.nav.ai_sub_tab = AiSubTab::Tts;
    rt.state.task.selected_style_id = "academic".into();
    rt.state.task.url_input.replace_text("https://www.bilibili.com/video/BV1xx411c7mD");
    rt.state.task.local_file = Some("demo/sample.mp4".into());
    rt.invalidate();
    rt.frame(0.05);
    click(&mut rt, "home-config-pipeline", 960.0, 640.0);
    assert_eq!(rt.state.nav.settings_tab, SettingsTab::Ai);
    assert_eq!(rt.state.nav.ai_sub_tab, AiSubTab::Llm);
    rt.state.settings.profiles.as_mut().unwrap().active_summary_profile_id = Some("sum-deepseek".into());
    click(&mut rt, "settings-back-btn", 960.0, 640.0);
    assert_eq!(rt.state.nav.route, Route::Home);
    assert_eq!(rt.state.task.selected_style_id, "academic");
    assert!(rt.state.task.url_input.text.ends_with("BV1xx411c7mD"));
    assert_eq!(rt.state.task.local_file.as_deref(), Some(std::path::Path::new("demo/sample.mp4")));
    click(&mut rt, "home-start-create", 960.0, 640.0);
    assert!(rt.state.task.running);
}

#[test]
fn start_and_enter_share_source_profile_style_and_save_guards() {
    use vedionotes_core::domain::TranscriptionMode;
    let mut rt = runtime("create-dark", (1280.0, 800.0), 1.0, 216.0);
    let valid = rt.state.task.url_input.text.clone();
    for case in 0..10 {
        let s = &mut rt.state;
        s.task.url_input.replace_text(&valid);
        s.settings.preferences.as_mut().unwrap().transcription_mode = TranscriptionMode::SensevoiceCpu;
        s.settings.has_active_summary_cred = Some(true);
        s.settings.sensevoice_saving = false;
        s.settings.summary_saves = 0;
        s.task.selected_style_id = "minimal".into();
        match case {
            0 => s.task.url_input.clear(),
            1 => s.task.url_input.replace_text("https://invalid.example.org"),
            2 => s.settings.has_active_summary_cred = Some(false),
            3 => s.settings.sensevoice_saving = true,
            4 => s.settings.summary_saves = 1,
            5 => s.task.selected_style_id = "deleted".into(),
            6 => {
                s.settings.preferences.as_mut().unwrap().transcription_mode = TranscriptionMode::OnlineProfile;
                s.settings.has_active_asr_cred = Some(false);
            }
            7 => s.settings.sensevoice_status.as_mut().unwrap().tokens_ready = false,
            8 => s.settings.sensevoice_status.as_mut().unwrap().tokens_ready = true,
            _ => s.settings.has_active_summary_cred = None,
        };
        assert_eq!(s.start_blocker().is_some(), case < 8, "case {case}");
        if case >= 8 { continue; }
        rt.invalidate();
        rt.frame(0.05);
        rt.click("create-start-btn");
        rt.click("create-url");
        rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: Default::default() });
        rt.frame(0.05);
        assert!(!rt.state.task.running && rt.state.task.active_task_id.is_none());
    }
    rt.invalidate();
    rt.frame(0.05);
    rt.click("create-url");
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: Default::default() });
    rt.frame(0.05);
    assert!(rt.state.task.running);
}

#[test]
fn late_attachment_follows_its_own_task_and_kind() {
    use crate::{events::CoreEvent, state::library::AttachmentKind::*, tick::apply_event};
    let mut rt = runtime("library-dark", (1280.0, 800.0), 1.0, 216.0);
    let speech = ("t-101".to_owned(), Speech);
    let image = ("t-101".to_owned(), Image);
    let item = rt.state.library.attachments.entry(speech.clone()).or_default();
    item.start();
    item.start();
    rt.state.library.attachments.entry(image.clone()).or_default().start();
    super::library::select_library_note(&mut rt.state, 2);
    for (kind, request_id, path) in [(Speech, 1, "old"), (Image, 1, "image"), (Speech, 2, "audio")] {
        apply_event(&mut rt.state, CoreEvent::AttachmentReady {
            task_id: "t-101".into(), kind, request_id, result: Ok(path.into()),
        });
        if request_id == 1 { assert!(rt.state.library.attachments[&speech].busy); }
    }
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("result-open-tts").is_none() && rt.find("result-open-image").is_none());
    super::library::select_library_note(&mut rt.state, 1);
    rt.invalidate();
    rt.frame(0.05);
    assert_eq!(rt.state.library.attachments[&speech].path.as_deref(), Some("audio"));
    assert_eq!(rt.state.library.attachments[&image].path.as_deref(), Some("image"));
    assert!(rt.find("result-open-tts").is_some() && rt.find("result-open-image").is_some());
}

#[test]
fn semantic_results_match_submission_and_late_failures_are_ignored() {
    use crate::{events::CoreEvent, tick::apply_event};
    use vedionotes_core::{ai_capabilities::SearchHit, domain::AppError};
    let mut rt = runtime("library-semantic", (960.0, 640.0), 1.0, 216.0);
    let mut ids = Vec::new();
    for query in ["A", "B", "A"] {
        rt.state.library.search_input.replace_text(query);
        super::library::submit_search(&mut rt.state);
        ids.push(rt.state.library.semantic_request_id);
    }
    apply_event(&mut rt.state, CoreEvent::SemanticSearchDoneTracked {
        request_id: ids[2], query: "A".into(),
        result: Ok(vec![SearchHit { id: "1".into(), text: "answer".into(), score: 0.9 }]),
    });
    apply_event(&mut rt.state, CoreEvent::SemanticSearchDoneTracked {
        request_id: ids[0], query: "A".into(), result: Err(AppError::new("old", "过期", "")),
    });
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("sem-hit-0").is_some());
    rt.state.library.search_input.replace_text("C");
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("sem-hit-0").is_none());
    super::library::submit_search(&mut rt.state);
    let request_id = rt.state.library.semantic_request_id;
    apply_event(&mut rt.state, CoreEvent::SemanticSearchDoneTracked {
        request_id, query: "C".into(), result: Err(AppError::new("test", "失败", "")),
    });
    rt.invalidate();
    rt.frame(0.05);
    rt.click("library-semantic-retry");
    assert!(rt.state.library.semantic_busy && rt.state.library.semantic_request_id > request_id);
    super::library::clear_filters(&mut rt.state);
    assert!(!rt.state.library.semantic_busy);
}

#[test]
fn model_save_bar_stays_outside_the_scrolling_form() {
    for (w, h, scale) in [(860., 560., 1.), (960., 640., 1.25), (1280., 800., 2.), (1440., 900., 1.)] {
        let mut rt = runtime("settings-ai-openai-profiles", (w, h), scale, 216.);
        let (_, before) = visible(&rt, "catalog-save-btn", w, h);
        assert!(before > h - 80.);
        let ([_, y, _, sh], _) = rt.presented("settings-scroll-模型服务").unwrap();
        let ([_, top, _, _], _) = rt.presented("provider-fixed-save-bar").unwrap();
        assert!(y + sh <= top + 0.5);
        rt.wheel(w - 24., h * 0.5, -380.);
        rt.frame(0.1);
        assert!(rt.scroll_offset_f64("settings-scroll-模型服务").unwrap().1 > 0.);
        let (_, after) = visible(&rt, "catalog-save-btn", w, h);
        assert!((before - after).abs() < 0.5);
        click(&mut rt, "catalog-save-btn", w, h);
        assert!(rt.state.toasts.iter().any(|toast| toast.message.contains("已保存总结模型")));
    }
}

#[test]
fn library_breakpoints_and_back_preserve_list_position() {
    for w in [960., 1279., 1280., 1440.] {
        let rt = runtime("library-light", (w, 800.), 1.25, 216.);
        let ([_, _, width, _], _) = rt.presented("sidebar").unwrap();
        assert_eq!(width, if w >= 1280. { 216. } else { 52. });
        assert_eq!(rt.find("sidebar-resizer").is_some(), w >= 1280.);
        assert!(rt.find("library-reader-pane").is_some() && rt.find("library-list-pane").is_some());
    }
    let mut rt = runtime("library-dark", (860., 560.), 1., 320.);
    let sample = rt.state.library.entries[0].clone();
    rt.state.library.entries = (1..60).map(|id| {
        let mut entry = sample.clone();
        entry.id = id;
        entry
    }).collect();
    rt.state.library.tag_filter = sample.tags.first().cloned();
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("library-reader-pane").is_none());
    rt.wheel(320., 430., -530.);
    rt.frame(0.1);
    let offset = rt.scroll_offset_f64("library-scroll").unwrap().1;
    assert!(offset > 0.);
    let id = (offset / 68.) as i64 + 2;
    let key = format!("lib-row-{id}");
    click(&mut rt, &key, 860., 560.);
    assert!(rt.find("library-list-pane").is_none());
    click(&mut rt, "library-reader-toggle", 860., 560.);
    rt.frame(0.1);
    assert_eq!(rt.state.library.selected_id, Some(id));
    assert_eq!(rt.state.library.tag_filter, sample.tags.first().cloned());
    assert!((rt.scroll_offset_f64("library-scroll").unwrap().1 - offset).abs() < 1.);
    assert_eq!(rt.presented_focus_key(), Some(key.as_str()));
}

#[test]
fn focus_reading_restores_scroll_after_reflow() {
    let mut rt = runtime("library-dark", (1280., 800.), 1., 216.);
    rt.state.library.selected_markdown = Some("长段落内容。".repeat(1200));
    rt.invalidate();
    rt.frame(0.05);
    rt.wheel(930., 600., -540.);
    rt.frame(0.1);
    let y = rt.scroll_offset_f64("lib-reading-1-false").unwrap().1;
    assert!(y > 0.);
    click(&mut rt, "lib-focus-toggle", 1280., 800.);
    rt.frame(0.1);
    assert!(rt.find("sidebar").is_none() && rt.find("library-list-pane").is_none());
    assert!(rt.find("lib-more-btn").is_none());
    assert!(rt.find("lib-article-meta").is_none());
    assert!(rt.find("lib-shot-0").is_none());
    assert!(rt.scroll_offset_f64("lib-reading-1-true").unwrap().1 > 0.);
    click(&mut rt, "lib-focus-toggle", 1280., 800.);
    rt.frame(0.1);
    assert!((rt.scroll_offset_f64("lib-reading-1-false").unwrap().1 - y).abs() < 2.);
}

#[test]
fn pending_saves_and_stale_credential_checks_do_not_enable_start() {
    use crate::{events::CoreEvent, state::SetupTarget, tick::apply_event};
    let mut rt = runtime("create-dark", (960., 640.), 1., 216.);
    let s = &mut rt.state;
    s.settings.credential_check = 4;
    s.settings.has_active_summary_cred = Some(false);
    for check in [3, 4] {
        apply_event(s, CoreEvent::CredentialPresence { check, summary: Some(true), asr: None });
        assert_eq!(s.summary_setup_check().ready, check == 4);
    }
    s.settings.asr_saves = 2;
    for pending in [1, 0] {
        apply_event(s, CoreEvent::SetupSaved(SetupTarget::Transcription));
        assert_eq!(s.settings.asr_saves, pending);
        assert_eq!(s.start_blocker().is_some(), pending > 0);
    }
    s.settings.style_saves = 1;
    s.task.selected_style_id = "academic".into();
    assert!(s.style_setup_check().blocking);
    let ns = vedionotes_core::note_styles::NoteStylesState {
        styles: vedionotes_core::note_styles::builtin_note_style_defaults(),
        selected_note_style_id: "minimal".into(),
        revision: 2,
    };
    apply_event(s, CoreEvent::NoteStylesLoaded(Ok(ns)));
    assert_eq!(s.task.selected_style_id, "academic");
    assert!(s.style_setup_check().ready);
}

#[test]
fn attachments_survive_task_filters_and_failed_retries_stay_local() {
    use crate::{events::CoreEvent, state::library::AttachmentKind::Speech, tick::apply_event};
    use vedionotes_core::domain::AppError;
    let mut rt = runtime("qa-websearch-dark", (1280., 800.), 1., 216.);
    rt.state.nav.route = Route::Library;
    rt.state.task_search_input.replace_text("不存在的任务");
    assert!(rt.state.filtered_tasks().is_empty());
    rt.state.home = None;
    let item = rt.state.library.attachments.entry(("t-101".into(), Speech)).or_default();
    item.retry_input = Some("合成示例".into());
    let request_id = item.start();
    apply_event(&mut rt.state, CoreEvent::AttachmentReady {
        task_id: "t-101".into(), kind: Speech, request_id,
        result: Err(AppError::new("test", "朗读失败", "")),
    });
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("result-tts-btn").is_some());
    assert!(rt.find("result-open-tts").is_none());
    super::library::select_library_note(&mut rt.state, 2);
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("result-tts-btn").is_none());
}

#[test]
fn model_favorites_recent_and_capability_filters_share_the_same_rows() {
    use vedionotes_core::model_services::ModelCapability;
    let mut rt = runtime("settings-ai", (1440., 1550.), 1., 216.);
    click(&mut rt, "pm-star-mimo-v2.5-flash", 1440., 1550.);
    click(&mut rt, "model-filter-1", 1440., 1550.);
    assert!(rt.find("pm-mimo-v2.5-flash").is_some());
    assert!(rt.find("pm-mimo-v2-tts").is_none());
    rt.state.settings.model_service_prefs.settings.get_mut("xiaomi").unwrap()
        .record_model_use("mimo-v2.5-pro");
    click(&mut rt, "model-filter-2", 1440., 1550.);
    assert!(rt.find("pm-mimo-v2.5-flash").is_none());
    assert!(rt.find("pm-mimo-v2.5-pro").is_some());
    let cap = format!("cap-filter-{}", ModelCapability::Chat.short_label());
    click(&mut rt, &cap, 1440., 1550.);
    assert!(rt.find("pm-mimo-v2.5-pro").is_none());
    assert!(rt.find("provider-fixed-save-bar").is_some());
}

#[test]
fn provider_form_restores_active_profile_and_ignores_old_connection_results() {
    use crate::{events::CoreEvent, tick::apply_event};
    use vedionotes_core::domain::ProfileTestResult;
    let mut rt = runtime("settings-ai-openai-profiles", (960., 900.), 1., 216.);
    let s = &mut rt.state;
    let profiles = s.settings.profiles.as_mut().unwrap();
    let active = &mut profiles.summary_profiles[0];
    active.id = "catalog-openai-team".into();
    active.catalog_provider_id = Some("openai".into());
    profiles.active_summary_profile_id = Some(active.id.clone());
    s.settings.selected_catalog_provider = None;
    s.settings.selected_profile_id = None;
    super::settings::ai::llm::restore_provider_form(s);
    assert_eq!(s.settings.selected_catalog_model.as_deref(), Some("gpt-4.1"));
    assert!(!s.settings.provider_models_loading);
    let old = s.settings.connection_test_id;
    s.settings.reset_connection_test();
    let new = s.settings.connection_test_id;
    for request_id in [new, old] {
        apply_event(s, CoreEvent::ConnectionTestDone {
            request_id, result: ProfileTestResult {
                success: request_id == old, message: "示例错误".into(), latency_ms: None,
            },
        });
    }
    assert_eq!(s.settings.connection_status, Some((false, "示例错误".into())));
    rt.invalidate();
    rt.frame(0.05);
    let (_, key_y) = visible(&rt, "provider-credential-input", 960., 900.);
    let (_, msg_y) = visible(&rt, "provider-inline-connection-status", 960., 900.);
    assert!(msg_y > key_y);
    assert!(rt.find("provider-proto-responses").is_none());
    click(&mut rt, "provider-advanced-toggle", 960., 900.);
    assert!(rt.find("provider-proto-responses").is_some());
    click(&mut rt, "provider-proto-compat", 960., 900.);
    assert!(rt.find("provider-inline-connection-status").is_none());
}

#[test]
fn whisper_readiness_uses_the_enabled_profile_and_verified_model() {
    use vedionotes_core::{domain::TranscriptionMode, local_models::{LocalModelStatus, LocalModelState},
        profiles::AppProfiles};
    let mut rt = runtime("settings-integrated-gpu-dark", (1280., 1200.), 1., 216.);
    let s = &mut rt.state;
    s.settings.preferences.as_mut().unwrap().transcription_mode = TranscriptionMode::WhisperLocal;
    let mut profile = AppProfiles::local_whisper_default();
    profile.enabled = true;
    profile.model = "small".into();
    s.settings.profiles.as_mut().unwrap().transcription_profiles = vec![profile];
    s.settings.local_models_loaded = true;
    s.settings.local_models = vec![LocalModelStatus {
        id: "small".into(), state: LocalModelState::Ready, downloaded_bytes: 300,
        total_bytes: 300, is_current: false,
    }];
    assert!(s.transcription_setup_check().ready);
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("whisper-status-small-当前启用").is_some());
    rt.state.settings.local_models[0].id = "other".into();
    assert!(rt.state.transcription_setup_check().blocking);
}

fn keyboard_runtime(scene: &str) -> Runtime<AppState> {
    let size = (960., 900.);
    let spec = rune::AppSpec::new("VedioNotes", size, AppState::default, super::root_view);
    let mut rt = rune::App::new(spec).on_key_capture(crate::on_key_capture)
        .headless_runtime(size, rune::Env::new(true, 1.));
    let (_, init) = scenes::SCENES.iter().find(|(name, _)| *name == scene).unwrap();
    init(&mut rt.state);
    rt.state.nav.reduce_motion = true;
    rt.frame(0.);
    rt
}

fn press(rt: &mut Runtime<AppState>, key: rune::Key) {
    let mut ev = rune::KeyEvent { key, mods: Default::default() };
    if matches!(ev.key, rune::Key::Command(_)) {
        ev.mods.cmd = true;
        ev.mods.ctrl = true;
    }
    rt.key(ev);
    rt.frame(0.05);
}

#[test]
fn native_commands_search_navigate_and_return_without_touching_draft() {
    use rune::Key::*;
    let mut rt = keyboard_runtime("create-dark");
    let draft = rt.state.task.url_input.text.clone();
    press(&mut rt, Command('k'));
    visible(&rt, "command-palette", 960., 900.);
    rt.ime(rune::Ime::Enabled);
    rt.ime(rune::Ime::Commit("设置".into()));
    rt.frame(0.05);
    assert_eq!(rt.state.command_palette_input.text, "设置");
    assert!(rt.find("command-palette-item-0").is_none());
    press(&mut rt, Enter);
    assert_eq!(rt.state.nav.route, Route::Settings);
    assert!(!rt.state.command_palette_open);
    click(&mut rt, "settings-back-btn", 960., 900.);
    assert_eq!(rt.state.nav.route, Route::Create);
    assert_eq!(rt.state.task.url_input.text, draft);
    press(&mut rt, Command('k'));
    press(&mut rt, Down);
    press(&mut rt, Down);
    press(&mut rt, Enter);
    assert_eq!(rt.state.nav.route, Route::Library);
    press(&mut rt, Command('k'));
    press(&mut rt, Escape);
    assert!(rt.find("command-palette").is_none());
    assert_eq!(rt.state.nav.route, Route::Library);
    press(&mut rt, Command(','));
    assert_eq!(rt.state.nav.route, Route::Settings);
    let collapsed = rt.state.nav.sidebar_collapsed;
    press(&mut rt, Command('b'));
    assert_ne!(rt.state.nav.sidebar_collapsed, collapsed);
}

#[test]
fn shortcut_recording_detects_conflicts_disables_and_resets_bindings() {
    use rune::Key::*;
    use crate::state::shortcuts::Shortcut;
    let desktop = runtime("shortcuts-light", (1280., 800.), 2., 216.);
    visible(&desktop, "shortcuts-reset", 1280., 800.);
    let mut rt = keyboard_runtime("settings-appearance");
    click(&mut rt, "shortcuts-toggle", 960., 900.);
    click(&mut rt, "shortcut-edit-palette", 960., 900.);
    press(&mut rt, Command('b'));
    assert!(rt.state.shortcuts.error.is_some());
    assert_eq!(rt.state.shortcuts.recording, Some(Shortcut::Palette));
    press(&mut rt, Command('p'));
    assert!(rt.state.shortcuts.recording.is_none());
    press(&mut rt, Command('k'));
    assert!(!rt.state.command_palette_open);
    press(&mut rt, Command('p'));
    assert!(rt.state.command_palette_open);
    press(&mut rt, Escape);
    click(&mut rt, "shortcut-disable-palette", 960., 900.);
    press(&mut rt, Command('p'));
    assert!(!rt.state.command_palette_open);
    click(&mut rt, "shortcuts-reset", 960., 900.);
    assert!(rt.state.shortcuts.overrides.is_empty());
    press(&mut rt, Command('k'));
    assert!(rt.state.command_palette_open);
}

#[test]
fn settings_exit_via_palette_and_modal_priority_match_sidebar_navigation() {
    use rune::Key::*;
    let mut rt = keyboard_runtime("confirm-modal-dark");
    press(&mut rt, Command('k'));
    assert!(!rt.state.command_palette_open && rt.state.confirm_modal.is_some());
    press(&mut rt, Escape);
    assert!(rt.state.confirm_modal.is_none());
    press(&mut rt, Command(','));
    rt.state.settings.catalog_api_key.replace_text("示例占位");
    click(&mut rt, "palette-open", 960., 900.);
    click(&mut rt, "command-palette-item-1", 960., 900.);
    assert_eq!(rt.state.nav.route, Route::Create);
    assert!(rt.state.settings.catalog_api_key.text.is_empty());
}

#[test]
fn loading_placeholders_yield_to_errors_results_and_content() {
    use crate::{events::CoreEvent, tick::apply_event};
    use vedionotes_core::domain::AppError;
    let mut rt = runtime("home-loading", (960., 640.), 1., 216.);
    visible(&rt, "home-skeleton", 960., 640.);
    assert!(rt.find("home-first-use-card").is_none());
    apply_event(&mut rt.state, CoreEvent::HomeAndTasksRefreshed {
        home: Err(AppError::new("test", "示例读取失败", "")), tasks: Ok(vec![]),
    });
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("home-load-error").is_some());
    assert!(rt.find("home-skeleton").is_none());
    let mut rt = runtime("library-loading", (1280., 800.), 1.25, 216.);
    visible(&rt, "reader-skeleton", 1280., 800.);
    apply_event(&mut rt.state, CoreEvent::HistoryMarkdownLoaded {
        id: 1, result: Ok("示例正文".into()),
    });
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("reader-skeleton").is_none());
    assert!(rt.find("library-md-1").is_some());
    let mut rt = runtime("library-semantic-busy", (960., 640.), 1., 216.);
    assert!(rt.find("semantic-skeleton").is_some());
    apply_event(&mut rt.state, CoreEvent::SemanticSearchDoneTracked {
        request_id: 0, query: "如何缓存".into(), result: Ok(vec![]),
    });
    rt.invalidate();
    rt.frame(0.05);
    assert!(rt.find("semantic-skeleton").is_none());
    assert!(rt.find("library-virtual-list").is_none());
}

#[test]
fn missing_transcription_routes_to_the_selected_engine_and_returns_to_draft() {
    use crate::state::{SettingsTab, TranscriptionTab};
    use vedionotes_core::domain::TranscriptionMode;
    for (mode, tab) in [
        (TranscriptionMode::OnlineProfile, TranscriptionTab::Online),
        (TranscriptionMode::SensevoiceCpu, TranscriptionTab::Cpu),
        (TranscriptionMode::WhisperLocal, TranscriptionTab::Gpu),
    ] {
        let mut rt = runtime("create-dark", (1280., 800.), 1., 216.);
        let draft = rt.state.task.url_input.text.clone();
        rt.state.settings.preferences.as_mut().unwrap().transcription_mode = mode;
        rt.state.settings.profiles.as_mut().unwrap().transcription_profiles.clear();
        rt.state.settings.sensevoice_status.as_mut().unwrap().runtime_ready = false;
        rt.state.task.selected_style_id = "academic".into();
        rt.state.task.local_file = Some("示例文件.mp4".into());
        rt.invalidate();
        rt.frame(0.05);
        click(&mut rt, "create-fix-0", 1280., 800.);
        assert_eq!(rt.state.nav.settings_tab, SettingsTab::Transcription);
        assert_eq!(rt.state.nav.transcription_tab, tab);
        click(&mut rt, "settings-back-btn", 1280., 800.);
        assert_eq!(rt.state.nav.route, Route::Create);
        assert_eq!(rt.state.task.url_input.text, draft);
        assert!(rt.state.task.local_file.is_some());
        assert_eq!(rt.state.task.selected_style_id, "academic");
    }
}

#[test]
fn narrow_reader_keeps_wide_table_inside_body() {
    let mut rt = runtime("library-light", (860., 560.), 1.25, 216.);
    let head = "| 支持的格式、示例与限制 ".repeat(12);
    let rule = "| --- ".repeat(12);
    let cells = "| `example-code-which-should-stay-in-the-cell` ".repeat(12);
    rt.state.library.selected_markdown = Some(format!("{head}|\n{rule}|\n{cells}|\n"));
    rt.state.library.reader_focus = true;
    rt.invalidate();
    rt.frame(0.05);
    visible(&rt, "library-reader-toggle", 860., 560.);
    assert!(rt.overflow_warnings().is_empty());
}

#[test]
fn legacy_styles_can_be_reused_and_missing_styles_can_be_repaired() {
    use vedionotes_core::note_styles::{builtin_note_style_defaults, NoteStylesState};
    let mut rt = runtime("create-dark", (1280., 800.), 1., 216.);
    rt.state.settings.note_styles = Some(NoteStylesState {
        styles: builtin_note_style_defaults(), selected_note_style_id: "concise".into(), revision: 1,
    });
    for (old, current) in [
        ("minimal", "concise"), ("life_journal", "lifestyle"),
        ("task_oriented", "task-oriented"), ("meeting_minutes", "meeting-minutes"),
    ] {
        rt.state.task.selected_style_id = old.into();
        assert!(rt.state.style_setup_check().ready);
        rt.state.choose_style(current);
        assert_eq!(rt.state.current_task_options().note_style.as_str(), old);
    }
    rt.state.task.selected_style_id = "retired".into();
    rt.invalidate();
    rt.frame(0.05);
    click(&mut rt, "create-fix-2", 1280., 800.);
    click(&mut rt, "style-use-concise", 1280., 800.);
    click(&mut rt, "settings-back-btn", 1280., 800.);
    assert_eq!(rt.state.nav.route, Route::Create);
    assert_eq!(rt.state.task.selected_style_id, "concise");
    assert!(rt.state.start_blocker().is_none());
}

#[test]
fn result_retains_the_style_chosen_when_starting() {
    use crate::{events::CoreEvent, tick::apply_event};
    let mut rt = runtime("create-dark", (1280., 800.), 1., 216.);
    rt.state.task.selected_style_id = "academic".into();
    super::create::trigger_start(&mut rt.state);
    let task_id = rt.state.task.active_task_id.clone().unwrap();
    rt.state.task.selected_style_id = "tutorial".into();
    let mut result = rt.state.task.last_result.take().unwrap();
    result.task_id = task_id.clone();
    apply_event(&mut rt.state, CoreEvent::TaskComplete { task_id, result });
    assert_eq!(rt.state.task.last_result_style, "academic");
    assert_eq!(rt.state.task.selected_style_id, "tutorial");
}
