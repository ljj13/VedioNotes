//! Rune's split pass supplies the paint prefix at the site. Keep allocations across
//! frames, but never reuse a previous frame's sampled pixels.
use super::capabilities::{Draw, Pace, Timing};
use crate::state::{AppState, Route, SettingsTab};
use rune::compose::{CacheTrim, Compositor, CpuFrame, DeviceKey, Frame};
use rune::render::EffectPhase;
use rune_fx::{Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, Shape};
use rune_gpu::{ErrorFilter, TextureFormat, TextureUsages};
use std::{cell::Cell, rc::Rc};

type Identity = (DeviceKey, TextureFormat);

#[derive(Default)]
struct Cache<T> {
    entry: Option<(Identity, T)>,
    rejected: Option<Identity>,
}

impl<T> Cache<T> {
    fn reject(&mut self, id: Identity) {
        self.entry = None;
        self.rejected = Some(id);
    }

    // Scale and viewport size are part of FxFrame/FxSlot, not pipeline keys.
    fn for_target(&mut self, id: Identity, make: impl FnOnce() -> T) -> &mut T {
        if self.entry.as_ref().is_some_and(|(key, _)| *key != id) {
            self.entry = None;
        }
        &mut self.entry.get_or_insert_with(|| (id, make())).1
    }

    fn trim(&mut self, trim: CacheTrim) -> bool {
        matches!(trim, CacheTrim::Rest { all: true } | CacheTrim::MemoryWarning { .. })
            && self.entry.take().is_some()
    }
}

// Only the two Clear sites follow the pointer. Their offset decays to zero
// after leave. Stop scheduling as soon as the remaining delta is sub-visible.
#[derive(Default)]
struct Light(f32);

impl Light {
    fn step(&mut self, pointer: Option<(f32,f32)>, [x,y,w,h]: [f32;4], dt: f64) -> bool {
        let target = pointer.filter(|&(a,b)| a >= x && b >= y && a < x+w && b < y+h)
            .map_or(0., |(a,b)| (((a-x)/w - 0.5)*0.94 + ((b-y)/h - 0.5)*0.22).clamp(-0.5,0.5));
        let mix = 1. - (-dt.clamp(0.004,0.034) as f32 / 0.045).exp();
        self.0 += (target - self.0) * mix;
        if (target - self.0).abs() < 0.004 { self.0 = target; false } else { true }
    }
}

// Rune delivers both same-frame and delayed GPU timestamps on the UI thread.
// Keep only the newest completion, and consume it once on the next draw.
#[derive(Default)]
struct Observations {
    refresh_hz: Cell<Option<f64>>,
    last_seq: Cell<Option<u64>>,
    gpu_us: Cell<Option<u32>>,
}

impl Observations {
    fn completed(&self, seq: u64, us: u32) {
        if us > 0 && self.last_seq.get().is_none_or(|last| seq > last) {
            self.last_seq.set(Some(seq));
            self.gpu_us.set(Some(us));
        }
    }

    fn observe(&self, event: rune::FrameObservation<'_>) {
        match event {
            rune::FrameObservation::Encoded(frame) => {
                self.refresh_hz.set(frame.refresh_hz());
                if let Some(us) = frame.gpu_stats().and_then(|stats| stats.gpu_us) {
                    self.completed(frame.seq(), us);
                }
            }
            rune::FrameObservation::GpuTime(sample) => self.completed(sample.seq, sample.gpu_us),
            _ => {}
        }
    }

    fn take(&self) -> Timing {
        Timing { refresh_hz: self.refresh_hz.get(), gpu_us: self.gpu_us.take() }
    }
}

pub struct GlassRenderer {
    cache: Cache<FxRenderer>,
    identity: Option<Identity>,
    pace: Pace,
    observation: Option<(rune::FrameGate, Rc<Observations>)>,
    lights: [Light; 2],
    retry: Option<(std::time::Instant, &'static str)>,
    // The same mark can occur at different quality levels during a transition.
    indices: Vec<(u32, super::Mode)>,
    layers: Vec<FxLayer>,
    slots: Vec<FxSlot>,
    sampled: Vec<bool>,
    #[cfg(all(test, feature = "tooling"))]
    software_probe: bool,
}

impl Default for GlassRenderer {
    fn default() -> Self {
        Self {
            identity: None,
            pace: Pace::default(),
            observation: None,
            lights: Default::default(),
            retry: None,
            cache: Cache { entry: None, rejected: None },
            indices: Vec::new(),
            layers: Vec::new(),
            slots: Vec::new(),
            sampled: Vec::new(),
            #[cfg(all(test, feature = "tooling"))]
            software_probe: false,
        }
    }
}

// Use Rune's packed fallback paint, including the original clip and opacity. Do not
// mutate retained paint, since the next frame may be on a replacement device.
fn fallback<S: 'static>(f: &mut Frame<'_, S>) {
    let clear = f.rt.clear_color();
    let instances: Vec<_> = f.rt.paint_buffers_mut().instances.iter()
        .filter(|i| i.kind() != Some(rune::render::Kind::BackdropBlur))
        .map(|i| i.effect_fallback_rect().unwrap_or(*i))
        .collect();
    f.prepare_ui_lists(&[&instances]);
    f.ui.draw(f.encoder, f.target, clear);
}

impl GlassRenderer {
    pub fn attach(app: rune::App<AppState>) -> rune::App<AppState> {
        let gate = rune::FrameGate::new(false);
        let samples = Rc::new(Observations::default());
        let renderer = Self {
            observation: Some((gate.clone(), samples.clone())),
            ..Self::default()
        };
        app.on_frame_observation_when(gate, move |event| samples.observe(event))
            .compositor(renderer)
    }

    fn timing(&self, active: bool) -> Timing {
        let Some((gate, samples)) = &self.observation else { return Timing::default() };
        gate.set_enabled(active);
        let timing = samples.take();
        if !active {
            samples.refresh_hz.set(None);
        }
        timing
    }

    // Only the ignored software Vulkan test may exercise the shader on a CPU.
    #[cfg(all(test, feature = "tooling"))]
    pub(super) fn software_probe() -> Self {
        Self { software_probe: true, ..Self::default() }
    }

    fn collect(&mut self, f: &mut Frame<'_, AppState>) {
        let mut moving = false;
        let mut seen = [false; 2];
        let pointer = f.rt.pointer();
        self.indices.clear();
        self.layers.clear();
        self.slots.clear();
        self.sampled.clear();
        for s in f.effect_slots().filter(|s| s.mark == super::MARK) {
            let k = s.scale;
            if !k.is_finite() || k <= 0.0 || s.opacity <= 0.0 {
                continue;
            }
            let [x, y, w, h] = s.rect.map(|p| p / k);
            let radius = s.instance.radii.iter().fold(0.0_f32, |r, a| r.max(a.abs())) / k;
            let shape = Shape::rounded(x, y, w, h, radius);
            let mut params = super::material::lens(s.data, k, s.opacity);
            if super::material::responsive(s.data) {
                let index = usize::from(y < crate::TITLEBAR_HEIGHT);
                seen[index] = true;
                moving |= self.lights[index].step(pointer, [x,y,w,h], f.dt);
                params.light_angle += self.lights[index].0;
            }
            if radius == 0. {
                params.rim *= 0.36;
                params.shadow *= 0.24;
            }
            self.indices.push((s.index, super::material::mode(s.data[2])));
            self.layers.push(Fx::lens(params).on(shape).opacity(s.opacity));
            self.slots.push(FxSlot::default().scale(k).clip(s.instance.clip, s.instance.fade));
            self.sampled.push(false);
        }
        for (used, light) in seen.into_iter().zip(&mut self.lights) {
            if !used { light.0 = 0.; }
        }
        if moving { f.request_redraw(); }
    }

    fn target_changed(&mut self, identity: Identity) {
        if self.identity != Some(identity) {
            self.identity = Some(identity);
            self.cache.entry = None;
            self.cache.rejected = None;
            self.retry = None;
            self.pace = Pace::default();
            self.timing(false);
        }
    }

    fn reject(&mut self, id: Identity, reason: &'static str) -> Draw {
        self.cache.reject(id);
        self.retry = Some((std::time::Instant::now(), reason));
        Draw::Failed(reason)
    }

    fn blocked(&mut self, id: Identity) -> Option<Draw> {
        if self.cache.rejected == Some(id) {
            if let Some((at, reason)) = self.retry {
                if at.elapsed().as_secs() < 5 { return Some(Draw::Failed(reason)); }
            }
            self.cache.rejected = None;
            self.retry = None;
        }
        None
    }
}

fn publish(s: &mut AppState, draw: Draw, ceiling: Option<super::Mode>) -> bool {
    let visible = s.nav.route == Route::Settings && s.nav.settings_tab == SettingsTab::Appearance;
    s.glass_feedback.publish(draw, ceiling, visible)
}

impl Compositor<AppState> for GlassRenderer {
    // The default CpuFrame::draw_ui knows how to paint El::effect_fallback.
    fn supports_cpu(&self) -> bool { true }
    fn draws_own(&self) -> bool { false }
    fn partial_frames(&self) -> bool { true }

    fn release_gpu(&mut self) {
        self.timing(false);
        // The observation hook belongs to the window and outlives the device.
        *self = Self { observation: self.observation.take(), ..Self::default() };
    }

    fn trim_caches(&mut self, trim: CacheTrim) -> bool {
        self.cache.trim(trim)
    }

    fn render_cpu(&mut self, f: &mut CpuFrame<'_, AppState>) {
        self.timing(false);
        self.pace = Pace::default();
        if f.draw_ui().is_ok() && publish(&mut f.rt.state, Draw::Cpu, None) {
            f.rt.invalidate();
            f.request_redraw();
        }
    }

    fn render(&mut self, f: &mut Frame<'_, AppState>) {
        let identity = (f.device_key(), f.format);
        self.target_changed(identity);
        self.collect(f);
        let draw = self.paint(f, identity);
        if matches!(draw, Draw::Failed(_)) { fallback(f); }
        let auto = f.rt.state.nav.glass_quality == super::GlassQuality::Auto;
        let timing = self.timing(auto && matches!(draw, Draw::Lens(_) | Draw::NativeBlur));
        self.pace.sample(f.dt, auto, draw, timing);
        if publish(&mut f.rt.state, draw, self.pace.ceiling) {
            f.rt.invalidate();
            f.request_redraw();
        }
    }
}

impl GlassRenderer {
    fn paint(&mut self, f: &mut Frame<'_, AppState>, identity: Identity) -> Draw {
        if self.layers.is_empty() {
            let blur = f.rt.paint_buffers_mut().instances.iter()
                .any(|i| i.kind() == Some(rune::render::Kind::BackdropBlur));
            if !blur || f.rt.state.nav.glass_quality != super::GlassQuality::Auto {
                self.cache.entry = None;
            }
            f.draw_ui();
            // A blur instance is only a request. Check Rune's prepared records
            // and the encoded (or still resident) pyramid after drawing.
            return if !blur {
                Draw::Basic
            } else if f.ui.has_backdrop_blur() && f.ui.backdrop_blur_pyramid_epoch().is_some() {
                Draw::NativeBlur
            } else {
                Draw::Failed("原生背景模糊不可用")
            };
        }
        let (device, queue) = (f.device, f.queue);
        let readable = TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING;
        if !f.target.texture().usage().intersects(readable) {
            return Draw::Failed("目标纹理不支持采样");
        }
        if let Some(error) = self.blocked(identity) { return error; }
        let cold = self.cache.entry.as_ref().is_none_or(|(id, _)| *id != identity);
        if cold && !f.adapter().is_some_and(|a| {
            let info = a.get_info();
            let enabled = super::capabilities::native(info.backend, info.device_type);
            #[cfg(all(test, feature = "tooling"))]
            let enabled = enabled || (self.software_probe && info.backend == rune_gpu::Backend::Vulkan
                && info.device_type == rune_gpu::DeviceType::Cpu);
            enabled && FxRenderer::supported(a, device).is_ok()
        }) {
            return self.reject(identity, "设备或着色器能力不足");
        }

        // Native Rune resolves these guards synchronously. No device poll or readback.
        let memory = device.push_error_scope(ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(ErrorFilter::Internal);
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let fx = self.cache.for_target(identity, || {
            FxRenderer::with_pipeline_cache(
                device, f.format, FxOptions { dither: true }, f.pipeline_cache().as_ref(),
            )
        });
        let compiled = fx.compiled_pipeline_count();
        fx.add_format(device, f.ui.layer_format());
        fx.set_srgb_blend(f.srgb_blend());
        fx.set_fade_stops(f.fade_stops());
        let frame = FxFrame {
            viewport: [f.size.0, f.size.1],
            scale: 1.0,
            layers: &self.layers,
            backdrop: None,
            sources: &[],
        };
        fx.prepare_with_encoder(device, queue, f.encoder, &frame, &self.slots);

        // Preparation warms required pipelines and allocates the pyramid. Pop all
        // three scopes in LIFO order, including on an allocation or shader error.
        let failures = [
            validation.pop().into_inner(),
            internal.pop().into_inner(),
            memory.pop().into_inner(),
        ];
        if let Some(i) = failures.iter().position(Option::is_some) {
            return self.reject(identity, ["着色器校验失败", "图形设备内部错误", "图形内存不足"][i]);
        }
        let clear = f.rt.clear_color();
        f.prepare_ui();
        let mut missing = false;
        let mut drawn = None;
        f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |phase, s| {
            // Instance indices also distinguish repeated marks during transitions.
            let Ok(i) = self.indices.binary_search_by_key(&s.index, |&(index, _)| index) else { return };
            match phase {
                EffectPhase::Backdrop(encoder) => {
                    if let Some(view) = s.backdrop {
                        // A clear lens binds the sharp image without building a pyramid.
                        fx.blur_backdrop(device, queue, encoder, view, i);
                        self.sampled[i] = true;
                    }
                }
                EffectPhase::Draw(pass) if self.sampled[i] => {
                    fx.draw_layer_in(pass, s.format, s.origin, i);
                    drawn = Some(self.indices[i].1);
                }
                EffectPhase::Draw(_) => missing = true,
            }
        });
        if fx.compiled_pipeline_count() != compiled {
            f.note_pipeline_compiled();
        }
        match drawn {
            Some(mode) if !missing => Draw::Lens(mode),
            _ => Draw::Failed("背景采样不可用"),
        }
    }
}

#[test]
fn gpu_completion_is_consumed_once_even_if_reports_arrive_out_of_order() {
    let clock = Observations::default();
    let complete = |seq, gpu_us| {
        clock.observe(rune::FrameObservation::GpuTime(rune::CompletedGpuTime { seq, gpu_us }));
    };
    complete(2, 4_000);
    complete(1, 65_000);
    assert_eq!(clock.take().gpu_us, Some(4_000));
    complete(2, 4_000);
    assert_eq!(clock.take().gpu_us, None);
    complete(3, 19_000);
    assert_eq!(clock.take().gpu_us, Some(19_000));
}

#[test]
fn cache_retains_pipelines_across_zoom_and_retires_changed_targets() {
    use std::rc::Rc;
    let mut cache = Cache::default();
    let a = (DeviceKey::next(), TextureFormat::Rgba8Unorm);
    let b = (a.0, TextureFormat::Rgba8UnormSrgb);
    let c = (DeviceKey::next(), b.1);
    let resource = Rc::new(());
    cache.for_target(a, || resource.clone());
    for _ in 0..5 {
        assert!(Rc::ptr_eq(cache.for_target(a, || panic!("unexpected rebuild")), &resource));
    }
    assert!(!cache.trim(CacheTrim::Active));
    cache.for_target(b, || Rc::new(()));
    assert_eq!(Rc::strong_count(&resource), 1);
    cache.reject(b);
    assert_eq!(cache.rejected, Some(b));
    assert!(cache.entry.is_none());
    cache.for_target(c, || resource.clone());
    assert!(cache.trim(CacheTrim::MemoryWarning { all: true }));
    assert_eq!(Rc::strong_count(&resource), 1);
}

#[cfg(all(test, feature = "tooling"))]
#[test]
#[ignore = "requires a hardware GPU"]
fn live_lens_probe() -> Result<(), String> {
    lens_probe(false)
}

#[cfg(all(test, feature = "tooling"))]
pub(super) fn lens_probe(software: bool) -> Result<(), String> {
    use rune::{el, App, AppSpec, Color};
    use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
    let spec = AppSpec::new("lens probe", (128., 96.), AppState::default, |state: &AppState, _| {
        let panel = el().absolute(8., 8.).size(112., 80.).radius(16.);
        let data = super::material::lab_payload(super::lab::Lab::stage(4), false);
        el().size(128., 96.).fill(Color::BLACK)
            .child(el().absolute(if state.nav.sidebar_collapsed { 80. } else { 24. }, 0.).size(24., 96.).fill(Color::WHITE))
            .child(super::slot(panel, Color::BLACK, data))
    });
    let mut rt = HeadlessStepper::new(
        App::new(spec).compositor(if software {GlassRenderer::software_probe()} else {GlassRenderer::default()}),
        HeadlessStepperConfig::default().size(128., 96.).scale(1.),
    )?;
    super::verify::check_device(&rt,software)?;
    rt.step_by(0.)?;
    let a = rt.read_rgba_buffer()?;
    rt.update(|s, _| s.nav.sidebar_collapsed = true);
    rt.step_by(1. / 60.)?;
    let b = rt.read_rgba_buffer()?;
    let pixel = |x: usize| (48 * 128 + x) * 4;
    assert!(a.bytes[pixel(36)] > b.bytes[pixel(36)]);
    assert!(a.bytes[pixel(92)] < b.bytes[pixel(92)]);
    assert!(a.bytes[pixel(52)] > a.bytes[pixel(80)], "blur must reach beyond the stripe");
    Ok(())
}

#[test]
fn rejection_retries_on_next_device_or_after_cooldown() {
    let mut renderer = GlassRenderer::default();
    let a = (DeviceKey::next(), TextureFormat::Rgba8Unorm);
    let b = (DeviceKey::next(), a.1);
    renderer.target_changed(a);
    let failure = renderer.reject(a,"模拟设备内存不足");
    assert_eq!(renderer.blocked(a),Some(failure));
    renderer.target_changed(b);
    assert_eq!(renderer.blocked(b),None);
    renderer.reject(b,"模拟校验失败");
    renderer.retry.as_mut().unwrap().0 -= std::time::Duration::from_secs(6);
    assert_eq!(renderer.blocked(b),None);
    assert_eq!(renderer.cache.rejected,None);
    Compositor::<AppState>::release_gpu(&mut renderer);
    assert_eq!(renderer.identity,None);
}

#[test]
fn light_is_bounded_and_settles_after_leave() {
    let mut light=Light::default();
    let rect=[20.,10.,120.,30.];
    for _ in 0..40 { light.step(Some((139.,39.)),rect,1./60.); }
    assert!(!light.step(Some((139.,39.)),rect,1./60.));
    assert!(light.0>0.4 && light.0<=0.5);
    assert!(light.step(None,rect,1./60.));
    for _ in 0..40 { light.step(None,rect,1./60.); }
    assert!(!light.step(None,rect,1./60.));
    assert_eq!(light.0,0.);
}

// Exercise the actual fallback paint, then expire its cooldown without a
// timer. Only the rejection is injected. All four outputs come from Rune.
#[cfg(all(test, feature = "tooling"))]
#[test]
#[ignore = "draws rejection, recovery and native blur on a Vulkan CPU adapter"]
fn software_recovery() -> Result<(), String> {
    use super::{GlassQuality, Mode};
    use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
    use rune::{App, AppSpec, Color, el};

    struct Probe(GlassRenderer);
    impl Compositor<AppState> for Probe {
        fn render(&mut self, frame: &mut Frame<'_, AppState>) {
            let id = (frame.device_key(), frame.format);
            self.0.target_changed(id);
            match frame.rt.state.nav.glass_quality {
                GlassQuality::High => { self.0.reject(id, "测试采样失败"); }
                GlassQuality::Balanced => {
                    if let Some((at, _)) = &mut self.0.retry {
                        *at -= std::time::Duration::from_secs(6);
                    }
                }
                _ => {}
            }
            self.0.render(frame);
        }
    }

    let spec = AppSpec::new("Recovery probe", (128., 96.), AppState::default, |s: &AppState, _| {
        let mut t = crate::theme::Tokens::resolve(false, 1., Default::default());
        t.glass = Mode::resolve(s.nav.glass_quality, false, false, true, true);
        t.reduce_motion = true;
        el().size(128., 96.).fill(Color::BLACK)
            .child(el().absolute(48., 0.).size(32., 96.).fill(Color::WHITE))
            .child(super::toolbar(el().absolute(8., 8.).size(112., 80.).radius(16.), t))
    });
    let mut rt = HeadlessStepper::new(
        App::new(spec).compositor(Probe(GlassRenderer::software_probe()))
            .blur_policy(rune::BlurPolicy::Always),
        HeadlessStepperConfig::default().size(128., 96.).scale(1.),
    )?;
    super::verify::check_device(&rt, true)?;
    let mut pixels = Vec::new();
    for (q, expected) in [
        (GlassQuality::High, Draw::Failed("测试采样失败")),
        (GlassQuality::Balanced, Draw::Lens(Mode::Balanced)),
        (GlassQuality::Low, Draw::NativeBlur),
        (GlassQuality::Disabled, Draw::Basic),
    ] {
        rt.update(|s, _| s.nav.glass_quality = q);
        rt.step_by(0.25)?;
        assert_eq!(rt.state().glass_feedback.last, Some(expected));
        pixels.push(rt.read_rgba_buffer()?.bytes);
    }
    let center = (48 * 128 + 32) * 4;
    assert_eq!(pixels[0][center], pixels[3][center]);
    assert!(pixels[1][center] < pixels[0][center]);
    assert!(pixels[2][center] < pixels[0][center]);
    rt.finish()
}
