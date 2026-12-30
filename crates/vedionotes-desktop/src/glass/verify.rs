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
    eprintln!("backend={} class={:?}", info.backend, info.device_type);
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
    if s.nav.glass_quality == GlassQuality::High {
        views::window_view(s, cx, Mode::High)
    } else {
        views::root_view(s, cx)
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
