//! VedioNotes — Native GPU-accelerated Rust desktop application powered by Rune.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod brand_icons;
mod events;
mod glass;
mod icons;
mod scenes;
mod state;
mod theme;
mod tick;
mod views;

use std::sync::mpsc;
use std::sync::Arc;

use rune::{App, AppSpec, CloseResponse, ColorScheme, CpuFirst, Key, KeyEvent, Titlebar, Tx, Waker};
use vedionotes_core::bootstrap_runtime;

use crate::actions::Dispatcher;
#[cfg(not(windows))]
use crate::events::RuneCredentialBackend;
use crate::events::RuneEventSink;
use crate::state::{AppState, ConfirmAction, Route, RuntimeHandle};

pub const TITLEBAR_HEIGHT: f32 = 38.0;

fn setup_backend(s: &mut AppState, waker: Waker) {
    if s.is_headless_scene {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let tokio_rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .build()
    {
        Ok(rt) => Arc::new(rt),
        Err(e) => {
            s.home_error = Some(format!("无法启动后台运行时：{e}"));
            return;
        }
    };

    let sink = RuneEventSink::new(tx.clone(), waker.clone());
    #[cfg(windows)]
    let creds: Box<dyn vedionotes_core::credential_store::CredentialBackend> =
        Box::new(vedionotes_core::credential_store::KeyringBackend);
    #[cfg(not(windows))]
    let creds: Box<dyn vedionotes_core::credential_store::CredentialBackend> =
        Box::new(RuneCredentialBackend::system());

    match bootstrap_runtime(creds, sink) {
        Ok(backend) => {
            let backend = Arc::new(backend);
            let dispatcher = Dispatcher {
                backend: backend.clone(),
                tokio: tokio_rt.clone(),
                tx,
                waker,
            };
            dispatcher.load_initial_snapshot();
            s.runtime = Some(RuntimeHandle {
                backend,
                tokio: tokio_rt,
                dispatcher,
                rx,
            });
        }
        Err(e) => {
            s.home_error = Some(format!("初始化存储失败：{e}"));
        }
    }
}

fn decide_close(s: &mut AppState) -> CloseResponse {
    if s.task.running {
        s.confirm_modal = Some(ConfirmAction::QuitWithRunningTask);
        CloseResponse::Defer
    } else {
        CloseResponse::Close
    }
}

fn on_close_request(s: &mut AppState, _tx: &mut Tx) -> CloseResponse {
    decide_close(s)
}

fn on_key_capture(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    use state::shortcuts::{Shortcut, Shortcuts};
    if s.confirm_modal.is_some() {
        if ev.key == Key::Escape {
            s.confirm_modal = None;
            return true;
        }
        return false;
    }
    if s.storage_setup_open {
        return false;
    }
    if let Some(action) = s.shortcuts.recording {
        if ev.key == Key::Escape {
            s.shortcuts.recording = None;
        } else if let Some(chord) = Shortcuts::chord(ev) {
            if s.shortcuts.bind(action, chord) {
                s.persist_appearance();
            }
        } else if ev.key == Key::Tab || ev.key == Key::Enter {
            return false;
        } else {
            s.shortcuts.error = Some("请使用可用的组合键，或按 Esc 取消。".into());
        }
        return true;
    }
    let action = Shortcuts::chord(ev).and_then(|key| s.shortcuts.lookup(&key));
    if action == Some(Shortcut::Palette) {
        views::palette::toggle(s, tx);
        return true;
    }
    if s.command_palette_open {
        return views::palette::handle_key(s, &ev.key, tx);
    }
    match action {
        Some(Shortcut::Sidebar) => {
            s.toggle_sidebar();
            if s.nav.reduce_motion {
                tx.instant();
            } else {
                tx.motion_curve(crate::theme::sidebar_anim(false));
            }
            return true;
        }
        Some(Shortcut::Settings) => {
            views::navigate(s, Route::Settings, tx);
            return true;
        }
        _ => {}
    }
    if ev.key == Key::Escape {
        if s.nav.reader_more_menu_open {
            s.nav.reader_more_menu_open = false;
            return true;
        }
        if s.nav.route == Route::Library && s.library.focus_mode {
            views::library::toggle_focus(s, tx);
            return true;
        }
        if s.library.editing_tags {
            s.library.editing_tags = false;
            return true;
        }
        if s.library.renaming {
            s.library.renaming = false;
            return true;
        }
    }
    false
}

fn initial_state() -> AppState {
    let mut s = AppState::default();
    if std::env::var_os("VEDIONOTES_GLASS_LAB").is_some() {
        glass::lab::Lab::open(&mut s);
    }
    s
}

fn main() {
    rune::set_app_id("com.local.videodistiller");

    let spec = AppSpec::<AppState> {
        min_size: Some((860.0, 560.0)),
        scenes: scenes::SCENES,
        fonts: rune_theme_opencode::FONTS,
        families: (theme::SANS_FAMILIES, theme::MONO_FAMILIES),
        setup: Some(setup_backend),
        poll: Some(tick::poll),
        ..AppSpec::new("VedioNotes", (1280.0, 800.0), initial_state, views::root_view)
    };

    App::new(spec)
        .compositor(glass::GlassRenderer::default())
        .blur_policy(rune::BlurPolicy::Auto)
        .titlebar(Titlebar::new(TITLEBAR_HEIGHT))
        .on_close_request(on_close_request)
        .on_key_capture(on_key_capture)
        .color_scheme(ColorScheme::System)
        .cpu_first(CpuFirst::Auto)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Route, SettingsTab};
    use std::path::PathBuf;

    fn make_runtime(scene: &str) -> rune::Runtime<AppState> {
        make_runtime_scaled(scene, (1280.0, 800.0), 2.0)
    }

    fn make_runtime_scaled(
        scene: &str,
        size: (f32, f32),
        scale: f32,
    ) -> rune::Runtime<AppState> {
        let mut s = AppState::default();
        if let Some((_, init)) = scenes::SCENES.iter().find(|(name, _)| *name == scene) {
            init(&mut s);
        }
        let mut rt = rune::Runtime::new(s, views::root_view, size, rune::Env::new(true, scale));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn sidebar_navigation_switches_all_primary_views() {
        let mut rt = make_runtime("default");
        assert_eq!(rt.state.nav.route, Route::Home);

        for (key, expected) in [
            ("nav-新建提炼", Route::Create),
            ("nav-笔记库", Route::Library),
            ("nav-同篇问答", Route::Qa),
            ("nav-任务记录", Route::Tasks),
            ("nav-settings", Route::Settings),
            ("nav-概览", Route::Home),
        ] {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing nav item {key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.1);
            assert_eq!(rt.state.nav.route, expected, "route mismatch after clicking {key}");
        }
    }

    #[test]
    fn create_view_selects_style_and_starts_task() {
        let mut rt = make_runtime("create-dark");
        let (sx, sy) = rt.find("style-chip-academic").expect("academic style chip");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.1);
        assert_eq!(rt.state.task.selected_style_id, "academic");

        let (bx, by) = rt.find("create-start-btn").expect("start button");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.1);
        assert_eq!(rt.state.nav.route, Route::Progress);
        assert!(rt.state.task.running);
    }

    #[test]
    fn create_view_rejects_unsupported_url_and_accepts_drop_file() {
        let mut rt = make_runtime("create-dark");
        rt.state.task.url_input.replace_text("https://invalid.example.com/v/1");
        rt.frame(0.05);
        let (bx, by) = rt.find("create-start-btn").expect("start button");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.1);
        assert_eq!(rt.state.nav.route, Route::Create);
        assert!(rt.state.toasts.iter().any(|t| t.is_error));

        // Simulate OS file drag-and-drop into the window.
        let path = PathBuf::from("/media/sample/中文视频演示.mp4");
        rt.state.task.local_file = Some(path.clone());
        rt.state.task.url_input.clear();
        let src = rt.state.resolve_input_source().expect("valid local file");
        assert!(matches!(
            src,
            Some(vedionotes_core::domain::InputSource::File { path: p }) if p.contains("中文视频演示.mp4")
        ));
    }

    #[test]
    fn library_virtual_list_search_and_two_step_delete() {
        let mut rt = make_runtime("library-dark");
        let initial = rt.state.library.entries.len();
        assert!(initial >= 4);

        // Drive Chinese IME composition & commit through the real TextInput on_edit path.
        let (sx, sy) = rt.find("library-search-box").expect("library search box");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.05);
        rt.ime(rune::Ime::Enabled);
        rt.ime(rune::Ime::Preedit("huiyi".into(), Some((0, 5)), vec![]));
        rt.frame(0.05);
        rt.ime(rune::Ime::Commit("会议纪要".into()));
        rt.frame(0.1);
        rt.frame(0.1);
        assert_eq!(rt.state.library.search_input.text, "会议纪要");
        assert!(rt.find("lib-row-3").is_some(), "expected filtered note #3");
        assert!(rt.find("lib-row-1").is_none(), "expected note #1 filtered out");

        // Select all & clear search via Backspace/Delete or state replace + reload.
        rt.ime(rune::Ime::Disabled);
        rt.state.library.search_input.clear();
        let (fbx, fby) = rt.find("library-fav-filter").expect("fav filter btn");
        rt.pointer_down(fbx, fby);
        rt.pointer_up(fbx, fby);
        rt.frame(0.05);
        rt.pointer_down(fbx, fby);
        rt.pointer_up(fbx, fby);
        rt.frame(0.1);
        rt.frame(0.1);

        let (mx, my) = rt.find("lib-more-btn").expect("more menu button");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.1);
        assert!(rt.find("lib-more-menu").is_some(), "more menu should open");

        let (dx, dy) = rt.find("lib-del-btn").expect("delete button in more menu");
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.1);
        assert!(rt.state.confirm_modal.is_some(), "confirm modal should open");
        assert_eq!(rt.state.library.entries.len(), initial);

        let (cx, cy) = rt.find("confirm-modal-ok").expect("confirm delete button");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.1);
        assert!(rt.state.confirm_modal.is_none());
        assert_eq!(rt.state.library.entries.len(), initial - 1);
    }

    #[test]
    fn prompt_editor_modifies_builtin_style_body_in_place() {
        let mut rt = make_runtime("settings-ai-prompts");
        rt.state.settings.prompt_body_input.replace_text("更新后的系统提示词正文：严格依据转写。");
        rt.frame(0.05);
        let (sx, sy) = rt.find("prompt-save-btn").expect("prompt save button");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.1);
        let ns = rt.state.settings.note_styles.as_ref().unwrap();
        let detailed = ns.styles.iter().find(|s| s.id == "detailed").unwrap();
        assert_eq!(detailed.prompt, "更新后的系统提示词正文：严格依据转写。");
        assert_eq!(ns.revision, 3);
        assert!(rt.state.settings.editing_prompt_id.is_none());
    }

    #[test]
    fn library_tags_editor_and_sort_tabs_update_state() {
        let mut rt = make_runtime("library-tags-dark");
        rt.state.library.tags_input.replace_text("Rust, 原生UI，桌面");
        rt.frame(0.05);
        let (bx, by) = rt.find("lib-tags-save").expect("save tags btn");
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.1);
        let entry = rt.state.selected_library_entry().unwrap();
        assert_eq!(entry.tags, vec!["Rust", "原生UI", "桌面"]);
        assert!(!rt.state.library.editing_tags);

        let (sx, sy) = rt.find("library-sort-tabs-2").expect("sort by title tab");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.1);
        assert_eq!(rt.state.library.sort, vedionotes_core::history_store::LibrarySort::Title);
    }

    #[test]
    fn online_asr_fallback_selector_clears_and_sets_fallback() {
        let mut rt = make_runtime("settings-transcription-online");
        assert_eq!(
            rt.state
                .settings
                .profiles
                .as_ref()
                .unwrap()
                .fallback_transcription_profile_id
                .as_deref(),
            Some("asr-mimo")
        );
        let (cx, cy) = rt.find("asr-fallback-clear").expect("clear fallback btn");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.1);
        assert!(
            rt.state
                .settings
                .profiles
                .as_ref()
                .unwrap()
                .fallback_transcription_profile_id
                .is_none()
        );
        let (fx, fy) = rt.find("asr-fallback-asr-mimo").expect("set fallback btn");
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(0.1);
        assert_eq!(
            rt.state
                .settings
                .profiles
                .as_ref()
                .unwrap()
                .fallback_transcription_profile_id
                .as_deref(),
            Some("asr-mimo")
        );
    }

    #[test]
    fn qa_web_search_results_and_unsafe_link_guard() {
        let mut rt = make_runtime("qa-websearch-dark");
        assert!(rt.find("qa-ws-0").is_some(), "expected web search result card");
        assert!(views::is_safe_external_url("https://github.com/anomalyco/rune"));
        assert!(views::is_safe_external_url("http://127.0.0.1:8080"));
        assert!(views::is_safe_external_url("mailto:user@example.com"));
        assert!(!views::is_safe_external_url("javascript:alert(1)"));
        assert!(!views::is_safe_external_url("file:///etc/passwd"));
        assert!(!views::is_safe_external_url("data:text/html,<script>alert(1)</script>"));
        let (cx, cy) = rt.find("qa-web-clear").expect("clear web search results");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.1);
        assert!(rt.state.qa.web_search_results.is_empty());
    }

    #[test]
    fn model_services_search_and_virtual_list_scale_beyond_old_caps() {
        use vedionotes_core::model_services::{DiscoveredModel, ModelCapability, ModelSource};
        let mut rt = make_runtime("settings-ai");
        rt.state.settings.provider_live_models = (0..120)
            .map(|i| DiscoveredModel {
                id: format!("dyn-model-{i:03}"),
                display_name: None,
                capability: ModelCapability::Chat,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            })
            .collect();
        rt.state
            .settings
            .catalog_model_search
            .replace_text("dyn-model-095");
        rt.frame(0.1);
        assert!(
            rt.find("pm-dyn-model-095").is_some(),
            "model beyond old take caps must be searchable and rendered"
        );
    }

    #[test]
    fn tasks_virtual_list_bounds_mounted_nodes_for_large_history() {
        let mut s = AppState::default();
        scenes::seed_demo_data(&mut s);
        s.nav.route = Route::Tasks;
        let base = s.tasks[0].clone();
        s.tasks = (0..1000)
            .map(|i| {
                let mut r = base.clone();
                r.id = i + 1;
                r.task_id = format!("t-{}", i + 1);
                r.title = format!("虚拟列表压测任务 #{i}");
                r
            })
            .collect();
        let mut rt = rune::Runtime::new(
            s,
            views::root_view,
            (1280.0, 800.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.05);
        let a11y = rt.accessibility_tree();
        assert!(rt.find("task-row-1").is_some(), "first task row should mount");
        assert!(rt.find("task-row-999").is_none(), "off-screen row 999 should stay virtualized");
        assert!(a11y.nodes.len() < 400, "unexpectedly large a11y tree: {}", a11y.nodes.len());
    }

    #[test]
    fn settings_appearance_switches_theme_and_density() {
        let mut rt = make_runtime("settings-appearance");
        let (x, y) = rt
            .find("appearance-reduce-motion-switch")
            .expect("reduce motion switch");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert!(rt.state.nav.reduce_motion);

        assert_eq!(rt.state.nav.settings_tab, SettingsTab::Appearance);
        let a11y = rt.accessibility_tree();
        assert!(!a11y.nodes.is_empty());
    }

    #[test]
    fn model_services_tts_warning_and_zero_static_dump() {
        let rt = make_runtime("settings-ai-tts-warning");
        assert!(
            rt.state.settings.catalog.iter().all(|p| p.models.is_empty()),
            "static 3,926-model list must not be loaded as model source"
        );
        assert!(
            rt.find("model-incompat-warning").is_some(),
            "selecting mimo-v2-tts for summary must display warning banner"
        );
    }

    #[test]
    fn result_markdown_renders_with_selectable_nodes() {
        let rt = make_runtime("result-dark");
        let tree = rt.accessibility_tree();
        assert!(
            tree.nodes.len() > 10,
            "expected rich rendered markdown a11y nodes, got {}",
            tree.nodes.len()
        );
    }

    #[test]
    fn hidpi_and_narrow_viewport_render_cleanly() {
        for (size, scale) in [((1280.0, 800.0), 1.0), ((1280.0, 800.0), 2.0), ((960.0, 640.0), 1.0)] {
            let mut rt = make_runtime_scaled("library-light", size, scale);
            rt.frame(0.05);
            assert!(rt.find("view-library").is_some());
            assert!(rt.find("sidebar").is_some());
            assert!(rt.find("titlebar").is_some());
            assert!(rt.find("titlebar-brand").is_some());
        }
    }

    #[test]
    fn sidebar_toggle_stays_at_fixed_coordinates_and_never_jumps() {
        let mut rt = make_runtime("default");
        rt.state.nav.reduce_motion = true;
        rt.frame(0.05);
        let (x1, y1) = rt
            .find("sidebar-toggle-btn")
            .expect("sidebar toggle button before collapse");
        rt.pointer_down(x1, y1);
        rt.pointer_up(x1, y1);
        rt.frame(0.1);
        assert!(rt.state.nav.sidebar_collapsed, "sidebar should collapse");
        let (x2, y2) = rt
            .find("sidebar-toggle-btn")
            .expect("sidebar toggle button after collapse");
        assert!(
            (x1 - x2).abs() < 0.5 && (y1 - y2).abs() < 0.5,
            "toggle button moved from ({x1}, {y1}) to ({x2}, {y2})"
        );
        rt.pointer_down(x2, y2);
        rt.pointer_up(x2, y2);
        rt.frame(0.1);
        assert!(!rt.state.nav.sidebar_collapsed, "sidebar should expand again");
    }

    #[test]
    fn close_guard_defers_exit_when_task_is_running() {
        let mut rt = make_runtime("progress-dark");
        assert!(rt.state.task.running);
        let resp = decide_close(&mut rt.state);
        assert_eq!(resp, CloseResponse::Defer);
        assert!(matches!(
            rt.state.confirm_modal,
            Some(ConfirmAction::QuitWithRunningTask)
        ));

        rt.state.task.running = false;
        rt.state.confirm_modal = None;
        let resp_idle = decide_close(&mut rt.state);
        assert_eq!(resp_idle, CloseResponse::Close);
    }

    #[test]
    fn settings_vertical_rail_switches_all_sections() {
        let mut rt = make_runtime("settings-appearance");
        assert!(rt.find("settings-nav-rail").is_some());
        for (key, expected_tab) in [
            ("transcription-subtabs-2", SettingsTab::Transcription),
            ("ai-subtabs-7", SettingsTab::Ai),
            ("settings-tabs-3", SettingsTab::Data),
            ("settings-tabs-4", SettingsTab::About),
            ("settings-tabs-0", SettingsTab::Appearance),
        ] {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing rail item {key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.05);
            assert_eq!(rt.state.nav.settings_tab, expected_tab);
        }
    }

    #[test]
    fn sensevoice_float32_preferred_but_not_enabled_when_missing() {
        use vedionotes_core::sensevoice_models::SenseVoiceModelId;
        let mut rt = make_runtime("settings-transcription-cpu-float32");
        // Click Int8 row then back to Float32 row — works even though Float32 is NOT installed.
        let (ix, iy) = rt.find("sv-row-int8").expect("Int8 row");
        rt.pointer_down(ix, iy);
        rt.pointer_up(ix, iy);
        rt.frame(0.05);
        assert_eq!(
            rt.state.settings.sensevoice_preferred_model,
            Some(SenseVoiceModelId::Int8)
        );
        let (fx, fy) = rt.find("sv-row-float32").expect("Float32 row");
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(0.05);
        assert_eq!(
            rt.state.settings.sensevoice_preferred_model,
            Some(SenseVoiceModelId::Float32)
        );
        assert_eq!(rt.state.current_sensevoice_model(), SenseVoiceModelId::Float32);
        assert!(!rt.state.sensevoice_ready());
        assert!(rt.find("sv-detail-float32").is_some());
        assert!(rt.find("sv-download-btn").is_some());
    }

    #[test]
    fn sensevoice_row_and_detail_require_verified_components_and_cpu_mode() {
        use vedionotes_core::artifact_download::ArtifactState;
        use vedionotes_core::domain::TranscriptionMode;
        use vedionotes_core::sensevoice_models::SenseVoiceModelId;

        let mut rt = make_runtime_scaled("settings-transcription-cpu-float32", (1280.0, 1200.0), 1.0);
        rt.state
            .settings
            .preferences
            .get_or_insert_with(Default::default)
            .transcription_mode = TranscriptionMode::SensevoiceCpu;
        rt.invalidate();
        rt.frame(0.05);
        assert!(rt.find("sv-row-status-float32-已选择 · 待下载").is_some());
        assert!(rt.find("sv-row-status-int8-已安装").is_some());
        assert!(rt.find("sv-row-status-int8-当前启用").is_none());
        let (x, y) = rt.find("sv-row-int8").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.05);
        assert!(rt.find("sv-row-status-int8-当前启用").is_some());

        let (x, y) = rt.find("sv-row-float32").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.05);
        assert_eq!(
            rt.state.current_task_options().sensevoice_model,
            SenseVoiceModelId::Float32
        );
        let mut status = rt.state.settings.sensevoice_status.clone().unwrap();
        status.selected_model = SenseVoiceModelId::Float32;
        status.models[1].state = ArtifactState::Ready;
        status.tokens_ready = false;
        tick::apply_event(
            &mut rt.state,
            events::CoreEvent::SenseVoiceStatusLoaded(Ok(status.clone())),
        );
        rt.invalidate();
        rt.frame(0.05);
        assert!(rt.find("sv-row-status-float32-已选择 · 缺少组件").is_some());
        assert!(!rt.state.sensevoice_ready());
        status.tokens_ready = true;
        tick::apply_event(
            &mut rt.state,
            events::CoreEvent::SenseVoiceStatusLoaded(Ok(status)),
        );
        rt.invalidate();
        rt.frame(0.05);
        assert!(rt.find("sv-detail-float32").is_some());
        assert!(rt.find("sv-row-status-float32-当前启用").is_some());
        assert!(rt.find("sv-row-status-int8-当前启用").is_none());
        rt.state.settings.preferences.as_mut().unwrap().transcription_mode = TranscriptionMode::OnlineProfile;
        rt.invalidate();
        rt.frame(0.05);
        assert!(rt.find("sv-row-status-float32-已选择 · 已就绪").is_some());
        assert!(rt.find("sv-row-status-float32-当前启用").is_none());
    }

    #[test]
    fn sensevoice_failed_save_restores_previous_task_model() {
        use vedionotes_core::sensevoice_models::SenseVoiceModelId;
        let mut rt = make_runtime("settings-transcription-cpu-float32");
        rt.state.settings.sensevoice_saving = true;
        tick::apply_event(
            &mut rt.state,
            events::CoreEvent::SenseVoiceSelectionSaved(
                SenseVoiceModelId::Float32,
                Err(vedionotes_core::domain::AppError::new("io", "写入失败", "重试")),
            ),
        );
        assert_eq!(rt.state.current_task_options().sensevoice_model, SenseVoiceModelId::Int8);
        assert!(!rt.state.settings.sensevoice_saving);
        assert!(rt.state.settings.sensevoice_error.is_some());
    }

    #[test]
    fn transition_curves_are_zero_overshoot_ease_out_with_exact_durations() {
        for (anim, expected_secs) in [
            (theme::sidebar_anim(false), 0.20),
            (theme::page_anim(false), 0.16),
            (theme::hover_anim(false), 0.12),
            (theme::modal_anim(false), 0.21),
            (theme::switch_anim(false), 0.12),
        ] {
            match anim.curve {
                rune::Curve::Tween { duration, easing } => {
                    assert!(
                        (duration - expected_secs).abs() < 1e-4,
                        "expected {expected_secs}s, got {duration}s"
                    );
                    assert_eq!(easing, rune::Easing::EASE_OUT);
                    // Verify strictly monotonic with zero overshoot across [0, 1].
                    let mut prev = -1.0_f32;
                    for i in 0..=20 {
                        let t = i as f32 / 20.0;
                        let y = easing.eval(t);
                        assert!(y >= prev - 1e-5, "non-monotonic curve at t={t}: {y} < {prev}");
                        assert!((0.0..=1.0001).contains(&y), "overshoot at t={t}: {y}");
                        prev = y;
                    }
                }
                other => panic!("expected zero-overshoot Tween, got {other:?}"),
            }
            assert_eq!(anim.blend, rune::Blend::Proportional);
        }
        assert!(theme::sidebar_anim(true).curve.is_instant());
        assert!(theme::page_anim(true).curve.is_instant());
        assert!(theme::hover_anim(true).curve.is_instant());
        assert!(theme::modal_anim(true).curve.is_instant());
        assert!(theme::switch_anim(true).curve.is_instant());
    }

    #[test]
    fn provider_discovery_discards_stale_responses_on_rapid_switch() {
        use vedionotes_core::commands::CachedDiscoveryResult;
        let mut s = AppState::default();
        scenes::seed_demo_data(&mut s);
        s.settings.selected_catalog_provider = Some("deepseek".into());
        s.settings.discovery_request_id = 5;
        let stale = CachedDiscoveryResult {
            provider_id: "xiaomi".into(),
            profile_id: "catalog-xiaomi".into(),
            request_id: 4,
            cache_key: "k".into(),
            scope_key: "sc".into(),
            models: Vec::new(),
            fetched_at_epoch_secs: 1,
            from_cache: false,
            stale: false,
            unsupported: false,
            error: Some("stale error".into()),
            deduplicated: false,
        };
        let before_count = s.settings.provider_live_models.len();
        tick::apply_event(&mut s, events::CoreEvent::ProviderModelsFetched(stale));
        assert_eq!(s.settings.provider_live_models.len(), before_count);
        assert!(s.settings.provider_discovery_error.is_none());
        assert_eq!(s.settings.selected_catalog_provider.as_deref(), Some("deepseek"));
    }

    #[test]
    fn duplicate_toasts_merge_with_count_badge() {
        let mut s = AppState::default();
        s.push_toast("已复制路径到剪贴板", false);
        s.push_toast("已复制路径到剪贴板", false);
        s.push_toast("已复制路径到剪贴板", false);
        s.push_toast("其他通知", false);
        assert_eq!(s.toasts.len(), 2);
        assert_eq!(s.toasts[0].message, "已复制路径到剪贴板");
        assert_eq!(s.toasts[0].count, 3);
        assert_eq!(s.toasts[1].count, 1);
    }

    #[test]
    fn middle_ellipsis_preserves_prefix_and_filename() {
        let long = r"C:\Users\Administrator\scoop\apps\ffmpeg-full\7.1.1-essentials_build\bin\ffmpeg.exe";
        let short = views::settings::resource_widgets::middle_ellipsis(long, 48);
        assert!(short.contains('…'));
        assert!(short.starts_with(r"C:\Users"));
        assert!(short.ends_with("ffmpeg.exe"));
        assert_eq!(
            views::settings::resource_widgets::middle_ellipsis("/usr/bin/ffmpeg", 48),
            "/usr/bin/ffmpeg"
        );
    }

    #[test]
    fn standalone_resources_page_is_removed_and_integrated_in_four_pages() {
        let rt = make_runtime("settings-integrated-cpu-dark");
        assert!(
            rt.find("transcription-subtabs-3").is_none(),
            "standalone 本地资源管理 tab must be removed"
        );
        assert!(rt.find("cpu-resources").is_some());
        // Missing executable PATH hint appears for SenseVoiceRuntime/OpenAiWhisperPython, NOT for model files.
        assert!(rt.find("cpu-resources-missing-SenseVoiceRuntime").is_some());
        assert!(rt.find("cpu-resources-missing-SenseVoiceModel").is_none());

        let rt_gpu = make_runtime("settings-integrated-gpu-dark");
        assert!(rt_gpu.find("gpu-resources").is_some());
        assert!(rt_gpu.find("gpu-resources-missing-WhisperCppCli").is_some());
        assert!(rt_gpu.find("gpu-resources-missing-WhisperCppModel").is_none());

        let rt_online = make_runtime("settings-integrated-online-dark");
        assert!(rt_online.find("online-local-http-card").is_some());

        let rt_data = make_runtime("settings-integrated-data-dark");
        assert!(rt_data.find("media-tools").is_some());
        assert!(rt_data.find("res-deref-demo-ffmpeg").is_some());
    }

    #[test]
    fn candidate_disappears_on_add_and_reenters_on_dereference() {
        let dir = std::env::temp_dir().join(format!("vn-cand-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake_bin = dir.join("ffmpeg");
        std::fs::write(&fake_bin, b"#!/bin/sh\necho ffmpeg\n").unwrap();

        let mut s = AppState::default();
        scenes::seed_demo_data(&mut s);
        s.nav.route = Route::Settings;
        s.nav.settings_tab = SettingsTab::Data;
        let canon = vedionotes_core::local_resources::canonical_resource_key(
            &fake_bin.to_string_lossy(),
            false,
        );
        s.settings.scanned_candidates = vec![
            vedionotes_core::local_resources::DiscoveredResourceCandidate {
                name: "ffmpeg".into(),
                kind: vedionotes_core::local_resources::ResourceKind::Ffmpeg,
                origin: vedionotes_core::local_resources::ResourceOrigin::ExternalEngine,
                format: vedionotes_core::local_resources::ResourceFormat::Executable,
                path: fake_bin.to_string_lossy().into_owned(),
                canonical_key: canon.clone(),
                version: None,
                size_bytes: Some(22),
                hardware_support: "本机".into(),
                compatible: true,
                compatibility_note: "test".into(),
                source_label: "PATH".into(),
                is_launcher_stub: false,
            },
        ];

        let mut rt = rune::Runtime::new(
            s,
            views::root_view,
            (1280.0, 800.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.05);

        let add_key = format!(
            "cand-add-{}",
            views::settings::resource_widgets::candidate_dom_id(
                vedionotes_core::local_resources::ResourceKind::Ffmpeg,
                &canon,
            )
        );
        let (ax, ay) = rt.find(&add_key).expect("candidate add button");
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(0.05);

        assert_eq!(rt.state.settings.local_resources.resources.len(), 1);
        assert!(rt.state.settings.scanned_candidates.is_empty());

        // Also test dereferencing via ordinary `解除引用` button doesn't delete original file.
        let id = rt.state.settings.local_resources.resources[0].id.clone();
        let (dx, dy) = rt.find(&format!("res-deref-{id}")).expect("ordinary deref button");
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.05);

        assert!(rt.state.settings.local_resources.resources.is_empty());
        assert!(fake_bin.is_file(), "dereference must NEVER delete external file");
        assert!(!rt.state.settings.local_resources.contains_equivalent(
            vedionotes_core::local_resources::ResourceKind::Ffmpeg,
            &fake_bin.to_string_lossy(),
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
