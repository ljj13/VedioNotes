//! In-app glass. The window remains opaque. Only an effect's own paint prefix is sampled.
mod capabilities;
pub mod lab;
mod material;
mod renderer;

pub use capabilities::{status, Feedback, Mode};
pub use material::GlassMaterial;
pub use renderer::GlassRenderer;
pub use vedionotes_core::data_management::GlassQuality;

use crate::theme::Tokens;
use rune::{BackdropBlur, Color, El};
use GlassMaterial::*;

const MARK: u32 = 0x564e;

fn slot(node: El, fallback: Color, data: [f32; 4]) -> El {
    node.effect(MARK)
        .effect_data(data)
        .effect_backdrop(true)
        .effect_applies_opacity(true)
        .effect_fallback(fallback)
}

#[derive(Clone, Copy, PartialEq)]
enum Site { Chrome, Popup, Content, Nested }

fn surface(node: El, t: Tokens, material: GlassMaterial, site: Site, base: Color) -> El {
    let p = material.optics(t.dark);
    let node = node.fill(Color::TRANSPARENT).transition(rune::Transition::none());
    match t.glass {
        Mode::Opaque => node.fill(base.alpha(1.)),
        Mode::Fallback | Mode::Off => node.fill(base),
        Mode::Blur if matches!(site, Site::Popup | Site::Chrome) => {
            node.backdrop_blur(BackdropBlur::new(p.sigma.min(10.)).saturate(1.12))
                .fill(base.alpha(if t.dark { 0.9 } else { 0.82 }))
        }
        Mode::Blur => node.fill(base),
        Mode::High | Mode::Balanced => {
            // Small controls on another glass surface use its filtered image.
            let nested = site == Site::Nested;
            let node = slot(node, base, material.payload(t.dark, t.glass, t.reduce_motion, nested));
            // Cover the pyramid's 3σ + 8px filter footprint, refraction and
            // outer shadow even for a partially visible scrolled surface.
            let blur = if nested { 0. } else { p.sigma * 4. };
            node.effect_bleed(blur + p.depth * 1.2 + 32.)
                .effect_backdrop_bounded(true)
        }
    }
}

pub fn sidebar(node: El, t: Tokens) -> El {
    if matches!(t.glass, Mode::Off | Mode::Fallback) {
        return node.fill(t.bg_sidebar).shadow(2., 7., t.shadow());
    }
    surface(node, t, Sidebar, Site::Chrome, t.bg_sidebar)
}

pub fn toolbar(node: El, t: Tokens) -> El {
    surface(node, t, Regular, Site::Chrome, t.bg_card)
}

pub fn panel(node: El, t: Tokens) -> El {
    surface(node, t, Thin, Site::Content, t.bg_card)
}

pub fn rail(node: El, t: Tokens) -> El {
    let base = if t.glass.active() { t.bg_card } else { t.bg_sidebar.alpha(0.38) };
    surface(node, t, Thin, Site::Chrome, base)
}

pub fn popover(node: El, t: Tokens) -> El {
    let node = node.radius(Floating.optics(t.dark).radius);
    let node = if t.glass.active() { node } else { node.shadow(4., 14., t.shadow()) };
    popup_motion(surface(node, t, Floating, Site::Popup, t.bg_elevated), t)
}

pub fn dialog(node: El, t: Tokens) -> El {
    let node = node.radius(Thick.optics(t.dark).radius)
        .shadow(6., 20., if t.glass.active() { Color::TRANSPARENT } else { t.shadow() });
    popup_motion(surface(node, t, Thick, Site::Popup, t.bg_elevated), t)
}

fn popup_motion(node: El, t: Tokens) -> El {
    if t.reduce_motion {
        node.transition(rune::Transition::none())
    } else {
        node.transition(rune::Transition::opacity())
            .transition_opacity_motion(crate::theme::modal_anim(false), crate::theme::release_anim(false))
    }
}

// Keep these small, independent lenses on the already-filtered prefix.
// Their foreground tint is painted after refraction, including in fallback.
fn capsule(node: El, t: Tokens, tint: Color) -> El {
    if matches!(t.glass, Mode::High | Mode::Balanced) {
        // Keep a real fallback rectangle. The control paints the tint once
        // over that neutral backing if the optical pass cannot run.
        surface(node, t, Clear, Site::Nested, t.bg_card).fill(tint)
    } else {
        node.fill(tint)
    }
}

pub fn selection(node: El, t: Tokens) -> El {
    capsule(node, t, t.selection()).frame_motion(crate::theme::segment_anim(t.reduce_motion))
        .transition(rune::Transition::none())
}

pub fn search_field(node: El, t: Tokens) -> El {
    let tint = if t.glass == Mode::Opaque { t.bg_input.alpha(1.) }
        else if t.dark { Color::BLACK.alpha(0.12) } else { t.text.alpha(0.05) };
    capsule(node.radius(15.), t, tint)
}

fn lab_surface(node: El, t: Tokens, l: lab::Lab) -> El {
    if t.glass == Mode::Opaque { return node.fill(t.bg); }
    match l.stage {
        0 => node.fill(t.bg),
        1 => node.fill(t.bg.alpha(if t.dark { 0.69 } else { 0.42 })),
        _ if matches!(t.glass, Mode::High | Mode::Balanced) => slot(node, t.bg, material::lab_payload(l, t.dark))
            .effect_bleed(80.).effect_backdrop_bounded(true),
        _ => node.fill(t.bg),
    }
}

pub fn top_inset(t: Tokens) -> f32 {
    if t.glass.active() { crate::TITLEBAR_HEIGHT } else { 0. }
}

pub fn adapt_contrast(t: &mut Tokens) {
    if t.glass.active() || t.glass == Mode::Opaque {
        t.text_muted = if t.dark { Color::srgb(0xececf1) } else { Color::srgb(0x45454c) };
        t.text_secondary = if t.dark { Color::srgb(0xeeeef3) } else { Color::srgb(0x414148) };
        t.border_focus = if t.dark { Color::srgb(0x9ddaff) } else { Color::srgb(0x004d9e) };
        t.border = if t.dark { Color::srgb(0xc4c4ce) } else { Color::srgb(0x61616b) };
    }
    if t.glass == Mode::Opaque {
        t.bg_card = t.bg_card.alpha(1.);
        t.bg_sidebar = t.bg_sidebar.alpha(1.);
        t.bg_elevated = t.bg_elevated.alpha(1.);
        t.bg_input = t.bg_input.alpha(1.);
        t.border = t.border_focus;
        t.border_subtle = t.text_muted;
    }
}

// One small environment texture per route palette and theme. The actual
// lenses also sample all intervening UI from the current frame.
fn atmosphere(route: crate::state::Route, dark: bool) -> &'static rune::Pixels {
    use crate::state::Route;
    use std::sync::OnceLock;
    static MAPS: [OnceLock<rune::Pixels>; 12] = [const { OnceLock::new() }; 12];
    let (index, a, b) = match route {
        Route::Create | Route::Progress => (1, [61., 173., 151.], [70., 151., 202.]),
        Route::Library => (2, [100., 160., 213.], [78., 177., 146.]),
        Route::Qa => (3, [90., 139., 220.], [145., 114., 210.]),
        Route::Tasks | Route::Error => (4, [100., 133., 167.], [128., 149., 176.]),
        Route::Settings => (5, [158., 132., 212.], [99., 162., 215.]),
        Route::Home | Route::Result => (0, [97., 155., 224.], [161., 132., 213.]),
    };
    MAPS[index * 2 + usize::from(dark)].get_or_init(|| {
        const SKY: [f32; 3] = [216., 236., 255.]; // #D8ECFF
        const LILAC: [f32; 3] = [234., 227., 255.]; // #EAE3FF
        const CYAN: [f32; 3] = [221., 248., 245.]; // #DDF8F5
        let (left, bottom, right) = match route {
            Route::Create | Route::Progress => (CYAN, SKY, LILAC),
            Route::Library => (SKY, CYAN, LILAC),
            Route::Qa => (LILAC, CYAN, SKY),
            Route::Tasks | Route::Error => (CYAN, LILAC, SKY),
            Route::Settings => (LILAC, SKY, CYAN),
            Route::Home | Route::Result => (SKY, LILAC, CYAN),
        };
        let mut pixels = Vec::with_capacity(160 * 100 * 4);
        for y in 0..100 {
            for x in 0..160 {
                let (u,v) = (x as f32 / 159., y as f32 / 99.);
                let field = |dx: f32, dy: f32| (-(dx * dx + dy * dy)).exp();
                if dark {
                    let p = field((u - 0.08) / 0.45, (v - 0.08) / 0.58);
                    let q = 0.78 * field((u - 0.48) / 0.41, (v - 0.66) / 0.49);
                    for i in 0..3 {
                        pixels.push(((p * a[i] + q * b[i]) / (p + q)).round() as u8);
                    }
                    pixels.push(((p + q).min(1.) * 36.).round() as u8);
                } else {
                    let p = field((u - 0.16) / 0.35, (v - 0.14) / 0.52);
                    let q = field((u - 0.57) / 0.36, (v - 0.76) / 0.43);
                    let r = field((u - 0.97) / 0.29, (v - 0.21) / 0.45);
                    let sum = p + q + r;
                    for i in 0..3 {
                        let channel = (p * left[i] + q * bottom[i] + r * right[i]) / sum;
                        pixels.push(channel.round() as u8);
                    }
                    pixels.push((sum.min(1.) * 255.).round() as u8);
                }
            }
        }
        rune::Pixels::from_rgba(160, 100, pixels)
    })
}

pub fn canvas(t: Tokens, route: crate::state::Route, w: f32, h: f32) -> El {
    rune::el().key("workspace-art").absolute(0., 0.).size(w, h)
        .pixels(atmosphere(route, t.dark)).transition(rune::Transition::none())
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "tooling"))]
mod verify;
