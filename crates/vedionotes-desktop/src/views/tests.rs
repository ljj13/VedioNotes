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
fn settings_stack_providers_above_configuration_and_preserve_edits() {
    let mut rt = runtime("settings-ai-openai-profiles", (860.0, 560.0), 1.0, 320.0);
    let (_, list_y) = visible(&rt, "provider-add-open", 860.0, 560.0);
    let (save_x, save_y) = rt.find("catalog-save-btn").unwrap();
    assert!((324.0..860.0).contains(&save_x) && save_y > list_y);
    rt.state.settings.catalog_base_url_override.replace_text("https://example.org");
    rt.state.nav.density = DensityMode::Compact;
    rt.invalidate();
    rt.frame(0.05);
    click(&mut rt, "provider-add-open", 860.0, 560.0);
    assert!(rt.state.settings.add_provider_open);
    assert_eq!(rt.state.settings.catalog_base_url_override.text, "https://example.org");
}

#[test]
fn check_narrow_scene_layouts() {
    let mut issues = Vec::new();
    for (name, _) in scenes::SCENES {
        let rt = runtime(name, (860.0, 560.0), 1.0, 320.0);
        for warning in rt.overflow_warnings() {
            issues.push(format!("{name} {}", warning.message));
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
