//! Rune's split pass supplies the paint prefix at the site. Keep allocations across
//! frames, but never reuse a previous frame's sampled pixels.
use rune::compose::{CacheTrim, Compositor, DeviceKey, Frame};
use rune::render::EffectPhase;
use rune_fx::{Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, Shape};
use rune_gpu::{ErrorFilter, TextureFormat, TextureUsages};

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

pub struct GlassRenderer {
    cache: Cache<FxRenderer>,
    indices: Vec<u32>,
    layers: Vec<FxLayer>,
    slots: Vec<FxSlot>,
    sampled: Vec<bool>,
    #[cfg(all(test, feature = "tooling"))]
    software_probe: bool,
}

impl Default for GlassRenderer {
    fn default() -> Self {
        Self {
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
        .map(|i| i.effect_fallback_rect().unwrap_or(*i))
        .collect();
    f.prepare_ui_lists(&[&instances]);
    f.ui.draw(f.encoder, f.target, clear);
}

impl GlassRenderer {
    // Only the ignored software Vulkan test may exercise the shader on a CPU.
    #[cfg(all(test, feature = "tooling"))]
    pub(super) fn software_probe() -> Self {
        Self { software_probe: true, ..Self::default() }
    }

    fn collect<S: 'static>(&mut self, f: &Frame<'_, S>) {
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
            let params = super::material::lens(s.data, k, s.opacity);
            self.indices.push(s.index);
            self.layers.push(Fx::lens(params).on(shape).opacity(s.opacity));
            self.slots.push(FxSlot::default().scale(k).clip(s.instance.clip, s.instance.fade));
            self.sampled.push(false);
        }
    }
}

impl<S: 'static> Compositor<S> for GlassRenderer {
    // The default CpuFrame::draw_ui knows how to paint El::effect_fallback.
    fn supports_cpu(&self) -> bool { true }
    fn draws_own(&self) -> bool { false }
    fn partial_frames(&self) -> bool { true }

    fn release_gpu(&mut self) {
        *self = Self::default();
    }

    fn trim_caches(&mut self, trim: CacheTrim) -> bool {
        self.cache.trim(trim)
    }

    fn render(&mut self, f: &mut Frame<'_, S>) {
        self.collect(f);
        if self.layers.is_empty() {
            // Disabling glass or reducing transparency also retires the pyramid.
            self.cache.entry = None;
            f.draw_ui();
            return;
        }

        let (device, queue) = (f.device, f.queue);
        let identity = (f.device_key(), f.format);
        let readable = TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING;
        if self.cache.rejected == Some(identity) || !f.target.texture().usage().intersects(readable) {
            return fallback(f);
        }
        let cold = self.cache.entry.as_ref().is_none_or(|(id, _)| *id != identity);
        if cold && !f.adapter().is_some_and(|a| {
            let info = a.get_info();
            let enabled = super::capabilities::native(info.backend, info.device_type);
            #[cfg(all(test, feature = "tooling"))]
            let enabled = enabled || (self.software_probe && info.backend == rune_gpu::Backend::Vulkan
                && info.device_type == rune_gpu::DeviceType::Cpu);
            enabled && FxRenderer::supported(a, device).is_ok()
        }) {
            self.cache.reject(identity);
            return fallback(f);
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
        if failures.iter().any(Option::is_some) {
            self.cache.reject(identity);
            return fallback(f);
        }
        let clear = f.rt.clear_color();
        f.prepare_ui();
        let mut missing = false;
        f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |phase, s| {
            // Instance indices also distinguish repeated marks during transitions.
            let Ok(i) = self.indices.binary_search(&s.index) else { return };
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
                }
                EffectPhase::Draw(_) => missing = true,
            }
        });
        if fx.compiled_pipeline_count() != compiled {
            f.note_pipeline_compiled();
        }
        if missing {
            // Repaint the UI, never sample an old bind group or leave invisible controls.
            fallback(f);
        }
    }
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
    let spec = AppSpec::new("lens probe", (128., 96.), || false, |right: &bool, _| {
        let panel = el().absolute(8., 8.).size(112., 80.).radius(16.);
        let data = super::material::lab_payload(super::lab::Lab::stage(4), false);
        el().size(128., 96.).fill(Color::BLACK)
            .child(el().absolute(if *right { 80. } else { 24. }, 0.).size(24., 96.).fill(Color::WHITE))
            .child(super::slot(panel, Color::BLACK, data))
    });
    let mut rt = HeadlessStepper::new(
        App::new(spec).compositor(if software {GlassRenderer::software_probe()} else {GlassRenderer::default()}),
        HeadlessStepperConfig::default().size(128., 96.).scale(1.),
    )?;
    super::verify::check_device(&rt,software)?;
    rt.step_by(0.)?;
    let a = rt.read_rgba_buffer()?;
    rt.update(|s, _| *s = true);
    rt.step_by(1. / 60.)?;
    let b = rt.read_rgba_buffer()?;
    let pixel = |x: usize| (48 * 128 + x) * 4;
    assert!(a.bytes[pixel(36)] > b.bytes[pixel(36)]);
    assert!(a.bytes[pixel(92)] < b.bytes[pixel(92)]);
    assert!(a.bytes[pixel(52)] > a.bytes[pixel(80)], "blur must reach beyond the stripe");
    Ok(())
}
