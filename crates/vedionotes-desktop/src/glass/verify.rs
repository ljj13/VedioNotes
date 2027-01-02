//! Opt-in hardware and software Vulkan acceptance. All readback is offline.
use super::{capabilities, lab::Lab, GlassQuality, GlassRenderer, Mode};
use crate::{scenes, state::AppState, theme, views};
use rune::{
    tooling::{HeadlessStepper, HeadlessStepperConfig},
    App, AppSpec, RenderTier,
};
use std::{io::Write, path::Path, time::Instant};

type Stepper = HeadlessStepper<AppState>;

fn init() -> AppState {
    let mut state = AppState::default();
    Lab::open(&mut state);
    state.nav.dark_override = Some(false);
    state.nav.reduce_motion = true;
    state
}

fn save(dir: &Path, name: &str, pixels: &[u8]) -> Result<(), String> {
    std::fs::write(dir.join(format!("{name}.rgba")), pixels).map_err(|e| e.to_string())
}

fn shot(rt: &mut Stepper, lab: Lab) -> Result<Vec<u8>, String> {
    rt.update(|s, _| s.glass_lab = Some(lab));
    rt.step_by(1. / 60.)?;
    let frame = rt.read_rgba_buffer()?;
    assert_eq!(frame.size(), (1280, 800));
    Ok(frame.bytes)
}

fn diff(a: &[u8], b: &[u8], x: usize, y: usize, w: usize, h: usize) -> f32 {
    let mut total = 0_u64;
    for j in y..y + h {
        for i in x..x + w {
            let start = (j * 1280 + i) * 4;
            for k in start..start + 3 {
                total += a[k].abs_diff(b[k]) as u64;
            }
        }
    }
    total as f32 / (w * h * 3) as f32
}

fn frequency(frame: &[u8]) -> f32 {
    // Second difference across the narrow vertical rules above the foreground.
    let mut score = 0.;
    for y in 359..378 {
        for x in 470..815 {
            let i = (y * 1280 + x) * 4;
            score += (frame[i - 4] as f32 - 2. * frame[i] as f32 + frame[i + 4] as f32).abs();
        }
    }
    score
}

// Match a row just inside the top bevel against successively deeper rows in
// the unbent panel. A colour change alone does not establish displacement.
fn rim_shift(flat: &[u8], bent: &[u8]) -> (usize, f32, f32) {
    let row = |y: usize| {
        let start = (1280 * y + 495) * 4;
        start..start + 290 * 4
    };
    let sample = &bent[row(342)];
    let error = |dy| {
        let reference = &flat[row(342 + dy)];
        let sum: u32 = sample.iter().zip(reference).map(|(a, b)| a.abs_diff(*b) as u32).sum();
        sum as f32 / (290. * 3.)
    };
    let best = (0..=10).min_by(|&i, &j| error(i).total_cmp(&error(j))).unwrap();
    (best, error(0), error(best))
}

#[test]
#[ignore = "captures GPU-only glass evidence and optional hardware timestamps"]
fn glass_lab_acceptance() -> Result<(), String> {
    acceptance(false)
}

#[test]
#[ignore = "requires a software Vulkan ICD, never reports hardware timings"]
fn glass_lab_software_vulkan() -> Result<(), String> {
    super::renderer::lens_probe(true)?;
    acceptance(true)
}

pub(super) fn check_device<S: 'static>(rt: &HeadlessStepper<S>, software: bool) -> Result<(), String> {
    let info = rt.gpu().adapter.get_info();
    eprintln!("adapter={} backend={} class={:?} driver={} info={}",
        info.name, info.backend, info.device_type, info.driver, info.driver_info);
    if software {
        if info.backend != rune_gpu::Backend::Vulkan || info.device_type != rune_gpu::DeviceType::Cpu {
            return Err("software Vulkan adapter required".into());
        }
    } else if !capabilities::native(info.backend, info.device_type) {
        return Err("hardware GPU required for glass evidence".into());
    }
    rune_fx::FxRenderer::supported(&rt.gpu().adapter, &rt.gpu().device).map_err(|e| e.to_string())
}

fn software_view(s: &AppState, cx: &mut rune::Cx<AppState>) -> rune::El {
    // Keep the real adapter and tier. Only this test requests the optical path
    // on a CPU device, without changing the application's normal Auto policy.
    match s.nav.glass_quality {
        GlassQuality::High => views::window_view(s, cx, Mode::High),
        GlassQuality::Balanced => views::window_view(s, cx, Mode::Balanced),
        _ => views::root_view(s, cx),
    }
}

fn acceptance(software: bool) -> Result<(), String> {
    let view = if software { software_view } else { views::root_view };
    let spec = AppSpec {
        fonts: rune_theme_opencode::FONTS,
        families: (theme::SANS_FAMILIES, theme::MONO_FAMILIES),
        ..AppSpec::new("Glass acceptance", (1280., 800.), init, view)
    };
    let renderer = if software { GlassRenderer::software_probe() } else { GlassRenderer::default() };
    let mut rt = HeadlessStepper::new(
        App::new(spec).compositor(renderer).blur_policy(rune::BlurPolicy::Auto),
        HeadlessStepperConfig::default().size(1280., 800.).scale(1.).gpu_timestamps(!software),
    )?;
    check_device(&rt, software)?;
    let info = rt.gpu().adapter.get_info();
    rt.runtime_mut().set_render_tier(Some(RenderTier::for_gpu(software)));
    rt.runtime_mut().core_mut().set_gpu_adapter_info(Some(std::sync::Arc::new(info)));
    rt.step_by(0.)?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/glass-evidence")
        .join(if software { "software-vulkan" } else { "hardware" });
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    compare(&mut rt, &dir)?;
    for (name, dark) in [("palette-dark", true), ("palette-light", false)] {
        rt.update(|s, _| {
            *s = init();
            s.glass_lab = None;
            scenes::seed_demo_data(s);
            s.command_palette_open = true;
            s.nav.dark_override = Some(dark);
        });
        rt.step_by(0.25)?;
        assert!(rt.runtime().effect_slots().count() >= 4);
        let glass = rt.read_rgba_buffer()?.bytes;
        save(&dir, name, &glass)?;
        rt.update(|s, _| s.nav.glass_quality = GlassQuality::Disabled);
        rt.step_by(0.25)?;
        assert_eq!(rt.runtime().effect_slots().count(), 0);
        let off = rt.read_rgba_buffer()?.bytes;
        assert!(diff(&glass, &off, 400, 62, 480, 300) > 1.);
        save(&dir, &format!("{name}-off"), &off)?;
        if software {
            // Use production policy (no test override) on the same adapter.
            rt.update(|s, _| s.nav.glass_quality = GlassQuality::Auto);
            rt.step_by(0.25)?;
            assert_eq!(rt.runtime().effect_slots().count(), 0);
            let fallback = rt.read_rgba_buffer()?.bytes;
            let delta = diff(&fallback, &off, 400, 62, 480, 300);
            eprintln!("{name} software Auto vs Disabled MAE={delta:.4}");
            assert!(delta < 0.15);
        }
    }

    rt.update(|s, _| *s = init());
    if std::env::var_os("VEDIONOTES_GLASS_RECORD").is_some() {
        let mut video = std::fs::File::create(dir.join("motion.rgba")).map_err(|e| e.to_string())?;
        for i in 0..7 * 24 {
            let pixels = shot(&mut rt, Lab::timeline(i as f64 / 24.))?;
            video.write_all(&pixels).map_err(|e| e.to_string())?;
            if i % 24 == 23 {
                eprintln!("recorded {}/7 seconds", (i + 1) / 24);
            }
        }
    }

    // Change logical size and scale on one device. End at native 1080p.
    for (size, scale) in [
        ((860., 560.), 1.), ((960., 640.), 1.25), ((1280., 800.), 1.5),
        ((1440., 900.), 2.), ((1920., 1080.), 1.),
    ] {
        rt.resize(size, scale)?;
        rt.step_by(0.1)?;
        assert_eq!(rt.runtime().effect_slots().count(), 1);
    }
    assert_eq!(rt.pixel_size(), (1920, 1080));
    rt.set_record_history(true);
    for stage in [0, 4] {
        measure(&mut rt, &dir, stage, software)?;
    }
    rt.finish()
}

fn compare(rt: &mut Stepper, dir: &Path) -> Result<(), String> {
    let mut frames = Vec::new();
    for stage in 0..5 {
        let image = shot(rt, Lab::stage(stage))?;
        assert_eq!(rt.runtime().effect_slots().count(), usize::from(stage >= 2));
        frames.push(image);
    }
    let [a, b, c, d, e]: &[_; 5] = frames.as_slice().try_into().unwrap();
    let moved = shot(rt, Lab { offset: 39., ..Lab::stage(4) })?;
    let restored = shot(rt, Lab::stage(0))?;
    let unbent = shot(rt, Lab { refraction: false, ..Lab::stage(3) })?;
    let mono = shot(rt, Lab { dispersion: false, ..Lab::stage(4) })?;
    let edge = |x: &[u8], y: &[u8]| diff(x, y, 475, 342, 320, 6);
    let changed = diff(e, &moved, 468, 352, 330, 26);
    let ca = edge(e, &mono);
    let (shift, original, aligned) = rim_shift(c, d);
    eprintln!("top bevel best inward shift={shift}px, MAE {original:.3} -> {aligned:.3}");
    let outside = diff(a, e, 930, 340, 200, 200);
    let ([x, y, w, h], _) = rt.runtime().presented("lab-foreground").unwrap();
    let (x, y) = ((x + w / 2.) as usize, (y + h / 2.) as usize);
    let logo = diff(e, &moved, x - 5, y - 5, 10, 10);
    eprintln!("frequency B={:.1} C={:.1} rim C/D={:.2} D/E={:.2} moved={changed:.2}",
        frequency(b), frequency(c), edge(c, d), edge(d, e));
    eprintln!("dispersion on/off MAE={ca:.4}, restored A={:.4}, disabled D vs C={:.4}, outside={outside:.4}, logo={logo:.4}",
        edge(a, &restored), edge(c, &unbent));
    assert!(frequency(c) < frequency(b) * 0.8, "blur should suppress fine detail");
    assert!(edge(c, d) > 1.0 && edge(d, e) > 0.2, "expected rim displacement and lighting");
    assert!(shift > 0 && aligned < original, "no measurable inward shift at the bevel");
    assert!(changed > 1.0, "stale backdrop after movement");
    assert!(ca > 0., "dispersion must change edge samples");
    assert!(edge(c, &unbent) < 0.15 && edge(a, &restored) < 0.15);
    assert!(outside < 0.15, "background outside glass changed");
    assert!(logo < 0.3, "foreground moved with backdrop");
    for (name, image) in [("A", a), ("B", b), ("C", c), ("D", d), ("E", e), ("E-moved", &moved)] {
        save(dir, name, image)?;
    }
    Ok(())
}

fn measure(rt: &mut Stepper, dir: &Path, stage: usize, software: bool) -> Result<(), String> {
    let (warm, count) = if software { (5, 24) } else { (30, 120) };
    let mut gpu = Vec::new();
    let mut start = Instant::now();
    for i in 0..warm + count {
        if i == warm {
            // Drain the warmup batch. No readback inside the measured loop.
            rt.read_rgba_buffer()?;
            rt.clear_timings_history();
            start = Instant::now();
        }
        rt.update(|s, _| {
            s.glass_lab = Some(Lab { offset: (i * 3 % 256) as f32, ..Lab::stage(stage) });
        });
        let t = rt.step_by(1. / 60.)?;
        if let Some(ms) = t.gpu_ms.filter(|_| i >= warm && !software) {
            gpu.push(ms);
        }
    }
    rt.read_rgba_buffer()?;
    let elapsed = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(rt.timings_history().len(), count);
    eprintln!("1080p stage {stage} frames={count} batch including final readback={elapsed:.2} ms");
    if !software {
        gpu.sort_by(f64::total_cmp);
        eprintln!("GPU ms median={:?} p95={:?}", gpu.get(gpu.len() / 2), gpu.get(gpu.len() * 95 / 100));
    }
    std::fs::write(dir.join(format!("timing-{stage}.json")), rt.export_timings_json())
        .map_err(|e| e.to_string())
}

// The visual matrix drives the same view tree and compositor as a real window.
// Only use built-in, offline fixtures. No user profile or application storage.
fn fixture(scene: &str, dark: bool) -> AppState {
    let mut state = AppState::default();
    scenes::SCENES.iter().find(|(key, _)| *key == scene).unwrap().1(&mut state);
    state.nav.glass_quality = GlassQuality::High;
    state.nav.dark_override = Some(dark);
    state.nav.appearance = if dark { rune::ColorScheme::Dark } else { rune::ColorScheme::Light };
    state.nav.reduce_motion = true;
    if scene == "confirm-modal-dark" {
        state.push_toast("笔记已保存", false);
    }
    if scene == "settings-integrated-gpu-dark" {
        // Use the shipped catalog with an empty offline model directory.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/v3/empty-models");
        state.settings.local_models = vedionotes_core::local_models::inspect_models(&root, None);
    }
    state
}

fn studio() -> Result<Stepper, String> {
    let spec = AppSpec {
        fonts: rune_theme_opencode::FONTS,
        families: (theme::SANS_FAMILIES, theme::MONO_FAMILIES),
        ..AppSpec::new("Glass studio", (1440., 900.), init, software_view)
    };
    let mut rt = HeadlessStepper::new(
        App::new(spec).on_key_capture(crate::on_key_capture).compositor(GlassRenderer::software_probe()).blur_policy(rune::BlurPolicy::Auto),
        HeadlessStepperConfig::default().size(1440., 900.).scale(1.),
    )?;
    check_device(&rt, true)?;
    let info = rt.gpu().adapter.get_info();
    rt.runtime_mut().set_render_tier(Some(RenderTier::for_gpu(true)));
    rt.runtime_mut().core_mut().set_gpu_adapter_info(Some(std::sync::Arc::new(info)));
    Ok(rt)
}

const PAGES: [(&str, &str); 9] = [
        ("home","home-light"), ("create","create-dark"), ("library","library-light"),
        ("settings","settings-appearance"), ("cpu","settings-integrated-cpu-dark"),
        ("models","settings-ai-openai-profiles"), ("palette","palette-dark"),
        ("dialog","confirm-modal-dark"), ("lab","glass-lab"),
];

// Capture the actual controls below the first viewport, including the active GPU tab.
const NARROW: [(&str, &str, &str); 3] = [
    ("quality", "settings-appearance", "appearance-glass"),
    ("gpu", "settings-integrated-gpu-dark", "whisper-dl-tiny"),
    ("model-list", "settings-ai-openrouter", "model-filter"),
];

fn check_narrow(rt: &rune::Runtime<AppState>, name: &str) {
    let elements = rt.elements();
    let mut labels = vec!["GPU / CUDA 转写"];
    match name {
        "gpu" => labels.extend(rt.state.settings.local_models.iter().map(|m| m.id.as_str())),
        "model-list" => labels.extend(rt.state.settings.provider_live_models.iter().map(|m| m.id.as_str())),
        "cpu" => labels.extend(["Int8 · 量化", "Float32 · 全精度"]),
        _ => {}
    }
    for label in labels {
        let mut found = false;
        for el in elements.iter().filter(|el| el.text.as_deref() == Some(label)) {
            found = true;
            assert!(!el.text_cut && !el.wrap, "{name} {label} {:?}", el.rect);
        }
        assert!(found, "{name} missing {label}");
    }
}

#[test]
fn narrow_settings_labels_fit_on_one_line() {
    for (name, scene, anchor) in NARROW.into_iter()
        .chain([("cpu", "settings-integrated-cpu-dark", "sv-row-int8")]) {
        for dark in [false, true] {
            let mut rt = rune::Runtime::new(fixture(scene, dark), views::root_view,
                (860., 560.), rune::Env::new(dark, 1.));
            rt.set_render_tier(Some(RenderTier::HardwareGpu));
            rt.frame(0.);
            rt.update(|_, tx| tx.scroll_key_to(anchor, 145.));
            rt.frame(0.25);
            let [_, y, _, h] = rt.presented(anchor).unwrap().0;
            assert!(y >= crate::TITLEBAR_HEIGHT && y + h <= 560., "{name} at {y}");
            check_narrow(&rt, name);
            assert!(rt.overflow_warnings().is_empty(), "{name}");
        }
    }
}

#[test]
fn glass_layout_matrix() {
    for (width, height) in [(860., 560.), (1440., 900.), (1920., 1080.)] {
        for (name, scene) in PAGES {
            for dark in [false, true] {
                let mut rt = rune::Runtime::new(fixture(scene, dark), views::root_view,
                    (width, height), rune::Env::new(dark, 1.));
                rt.set_render_tier(Some(RenderTier::HardwareGpu));
                rt.frame(0.);
                let warnings: Vec<_> = rt.overflow_warnings().into_iter().map(|w| w.message).collect();
                assert!(warnings.is_empty(), "{name} {width} dark={dark} {warnings:?}");
                assert!(rt.effect_slots().count() > 0);
            }
        }
    }
}

#[test]
#[ignore = "offline software Vulkan visual matrix"]
fn studio_frames() -> Result<(), String> {
    let mut rt = studio()?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/v3/after");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (width, height) in [(1440, 900), (860, 560), (1920, 1080)] {
        if width != 1440 { rt.resize((width as f32, height as f32), 1.)?; }
        let details = NARROW.into_iter().filter(|_| width == 860);
        for (name, scene, anchor) in PAGES.map(|(name, scene)| (name, scene, "")).into_iter().chain(details) {
          for (suffix, dark) in [("light", false), ("dark", true)] {
            rt.update(|s, _| *s = fixture(scene,dark));
            rt.step_by(0.25)?;
            assert!(rt.runtime().effect_slots().count() > 0);
            assert_eq!(rt.state().glass_feedback.last,Some(capabilities::Draw::Lens(Mode::High)));
            if name == "settings" { rt.step_by(0.25)?; }
            if !anchor.is_empty() {
                rt.update(|_, tx| tx.scroll_key_to(anchor, 145.));
                rt.step_by(0.25)?;
                let [_, y, _, h] = rt.runtime().presented(anchor).unwrap().0;
                assert!(y >= crate::TITLEBAR_HEIGHT && y + h <= height as f32, "{name} at {y}");
                check_narrow(rt.runtime(), name);
            }
            assert!(rt.runtime().overflow_warnings().is_empty(),"{name} at {width}");
            let pixels = rt.read_rgba_buffer()?;
            assert_eq!(pixels.size(), (width, height));
            let mut stem = format!("{name}-{suffix}");
            if width != 1440 { stem.push_str(&format!("-{width}")); }
            save(&dir, &stem, &pixels.bytes)?;
            eprintln!("saved {stem}");
          }
        }
    }
    rt.finish()
}

fn workflow(rt: &mut rune::Runtime<AppState>, i: usize) {
    use crate::state::Route;
    use rune::{Key, KeyEvent};
    match i {
        0 => rt.update(|s,tx| {
            *s = fixture("home-light", false);
            s.nav.appearance = rune::ColorScheme::Light;
            s.nav.reduce_motion = false;
            tx.instant();
        }),
        5 | 11 => rt.click("sidebar-toggle-btn"),
        17 => rt.click("nav-新建提炼"),
        23 => {
            assert_eq!(rt.state.nav.route, Route::Create);
            rt.click("nav-笔记库");
        }
        29..=39 => {
            assert_eq!(rt.state.nav.route, Route::Library);
            rt.wheel(992., 485., -31.);
        }
        42..=47 => {
            assert!(rt.scroll_offset_f64("lib-reading-1-false").unwrap().1 > 0.);
            let ([x, y, w, h], _) = rt.presented("palette-open").unwrap();
            rt.pointer_move(x + (i-41) as f32 * w/7., y + h * 0.5);
        }
        48 => rt.click("palette-open"),
        54 => rt.paste("设置"),
        61 => {
            assert_eq!(rt.state.command_palette_input.text,"设置");
            rt.key(KeyEvent { key: Key::Escape, mods: Default::default() });
        }
        66 => {
            assert!(!rt.state.command_palette_open);
            rt.click("nav-settings");
        }
        72 => rt.click("sidebar-theme-btn"),
        78 => {
            assert!(rt.state.is_dark(false));
            rt.click("appearance-glass-2");
        }
        84 => {
            assert_eq!(rt.state.nav.glass_quality, GlassQuality::Balanced);
            rt.click("appearance-glass-4");
        }
        90 => {
            assert_eq!(rt.state.nav.glass_quality, GlassQuality::Disabled);
            rt.click("appearance-glass-1");
        }
        96.. => {
            assert_eq!(rt.state.nav.glass_quality, GlassQuality::High);
            rt.update(|s,tx| {
                s.glass_lab = Some(Lab { offset: (i - 96) as f32 * 6., ..Lab::stage(4) });
                tx.instant();
            });
        }
        _ => {}
    }
}

#[test]
fn workflow_inputs_reach_real_controls() {
    let size = (1280.,800.);
    let spec = AppSpec::new("Input check", size, init, views::root_view);
    let mut rt = App::new(spec).on_key_capture(crate::on_key_capture)
        .headless_runtime(size, rune::Env::new(false,0.75));
    rt.set_render_tier(Some(RenderTier::HardwareGpu));
    for i in 0..120 {
        workflow(&mut rt,i);
        rt.frame(1./12.);
    }
}

#[test]
#[ignore = "records the desktop and moving optical chart via the software Vulkan ICD"]
fn studio_motion() -> Result<(), String> {
    let mut rt = studio()?;
    rt.resize((1280.,800.),0.75)?;
    assert_eq!(rt.pixel_size(),(960,600));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/v3");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut output = std::fs::File::create(dir.join("demo.rgba")).map_err(|e| e.to_string())?;
    for i in 0..120 {
        workflow(rt.runtime_mut(),i);
        rt.step_by(1./12.)?;
        let result = rt.state().glass_feedback.last;
        if i == 82 { assert_eq!(result,Some(capabilities::Draw::Lens(Mode::Balanced))); }
        if i == 88 { assert_eq!(result,Some(capabilities::Draw::Basic)); }
        if i == 95 { assert_eq!(result,Some(capabilities::Draw::Lens(Mode::High))); }
        if i % 12 == 0 { eprintln!("frame {i}: {result:?}"); }
        let image=rt.read_rgba_buffer()?;
        assert_eq!(image.size(),(960,600));
        output.write_all(&image.bytes).map_err(|e| e.to_string())?;
    }
    rt.finish()
}

// The five horizontal samples see the same six backgrounds. Clear is
// intentionally nested, as it is in the title bar and navigation.
const CONTRAST_MATERIALS: [super::GlassMaterial; 6] = {
    use super::GlassMaterial::*;
    [Thin, Regular, Thick, Floating, Clear, Sidebar]
};
const CONTRAST_HEIGHT: f32 = 110. * CONTRAST_MATERIALS.len() as f32;

fn contrast_view(s: &AppState, _: &mut rune::Cx<AppState>) -> rune::El {
    use rune::{col, el, text, Color, PixelsWrap};
    use super::GlassMaterial::*;
    let dark = s.nav.dark_override.unwrap();
    let mut t = theme::Tokens::resolve(dark,1.,theme::DensityMode::Comfortable);
    t.glass = Mode::High;
    t.reduce_motion = true;
    let mut body = col().w_full().h_full().fill(Color::WHITE);
    for (i, rgb) in [0xffffff,0x000000,0xffff00,0x002aff].into_iter().enumerate() {
        body = body.child(el().absolute(i as f32 * 160.,0.).size(160.,CONTRAST_HEIGHT).fill(Color::srgb(rgb)));
    }
    let mut lines = col().absolute(640.,0.).size(160.,CONTRAST_HEIGHT).clip_rounded(0.);
    for _ in 0..40 {
        lines=lines.child(text("示例文本 Aa 012345").font(t.caption()).color(Color::BLACK).shrink_by(0.));
    }
    let dx = if s.nav.sidebar_collapsed { 39. } else { 0. };
    body = body.child(lines).child(el().absolute(800.,0.).size(160.,CONTRAST_HEIGHT)
        .pixels_wrap(super::lab::chart(), [dx,0.,256.,256.], PixelsWrap::Repeat));
    for (i, m) in CONTRAST_MATERIALS.into_iter().enumerate() {
        let base = el().absolute(6.,i as f32 * 110. + 6.).size(948.,98.).radius(20.);
        let layer = if m==Clear {
            super::toolbar(base,t).child(super::surface(
                el().absolute(8.,8.).size(932.,82.).radius(18.),t,Clear,super::Site::Nested,t.bg))
        } else {
            super::surface(base,t,m,super::Site::Content,t.bg)
        };
        body=body.child(layer);
    }
    body
}

#[test]
#[ignore = "pixel contrast on actual production materials over the software Vulkan ICD"]
fn studio_pixels() -> Result<(),String> {
    let spec=AppSpec {
        fonts:rune_theme_opencode::FONTS,
        families:(theme::SANS_FAMILIES,theme::MONO_FAMILIES),
        ..AppSpec::new("Material transfer",(960.,CONTRAST_HEIGHT),init,contrast_view)
    };
    let mut rt = HeadlessStepper::new(
        App::new(spec).compositor(GlassRenderer::software_probe()),
        HeadlessStepperConfig::default().size(960.,CONTRAST_HEIGHT).scale(1.),
    )?;
    check_device(&rt,true)?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/v3/after");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let luma = |c:rune::Color| 0.2126*c.r + 0.7152*c.g + 0.0722*c.b + 0.05;
    for (theme,dark) in [("light",false),("dark",true)] {
        rt.update(|s,_| {s.nav.dark_override=Some(dark); s.nav.sidebar_collapsed=false;});
        rt.step_by(0.25)?;
        assert_eq!(rt.state().glass_feedback.last,Some(capabilities::Draw::Lens(Mode::High)));
        let pixels=rt.read_rgba_buffer()?.bytes;
        save(&dir,&format!("contrast-{theme}"),&pixels)?;
        let mut t=theme::Tokens::resolve(dark,1.,theme::DensityMode::Comfortable);
        t.glass=Mode::High;
        super::adapt_contrast(&mut t);
        for (i, kind) in CONTRAST_MATERIALS.into_iter().enumerate() {
            let mut minima=[f32::INFINITY;5];
            for y in (i*110+32)..(i*110+78) {
                for x in 36..924 {
                    let p=&pixels[(y*960+x)*4..];
                    let bg=luma(rune::Color::srgb_u8(p[0],p[1],p[2]));
                    for (j,ink) in [t.text,t.text_secondary,t.text_muted,t.border_focus,t.border].into_iter().enumerate(){
                        let fg=luma(ink);
                        minima[j]=minima[j].min(fg.max(bg)/fg.min(bg));
                    }
                }
            }
            eprintln!("{theme} {kind:?} minimum contrast {minima:.3?}");
            if !dark {
                // Centre of the white swatch, beyond the bevel and the black boundary.
                let sample = &pixels[((i * 110 + 55) * 960 + 76) * 4..][..3];
                if kind == super::GlassMaterial::Sidebar {
                    assert!(sample[0] < sample[1] && sample[1] < sample[2], "{sample:?}");
                } else {
                    assert!(sample.iter().all(|&v| v >= 254), "{kind:?} dimmed white {sample:?}");
                }
            }
            assert!(minima[..3].iter().all(|&m|m>=4.5) && minima[3..].iter().all(|&m|m>=3.));
        }
        rt.update(|s,_|s.nav.sidebar_collapsed=true);
        rt.step_by(0.25)?;
        let moved=rt.read_rgba_buffer()?.bytes;
        let delta=|x:usize| (30..76).flat_map(|y| (x..x+70).map(move |x| (y*960+x)*4))
            .map(|p| pixels[p].abs_diff(moved[p]) as u32).sum::<u32>();
        assert!(delta(835)>3000 && delta(40)==0, "only the image changed behind the lens");
    }
    rt.finish()
}
