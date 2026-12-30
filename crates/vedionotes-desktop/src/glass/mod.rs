//! In-app glass. The window remains opaque. Only an effect's own paint prefix is sampled.
mod capabilities;
pub mod lab;
mod material;
mod renderer;

pub use capabilities::Mode;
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
        return node.gradient(t.bg_sidebar, t.bg_sidebar.alpha(0.63));
    }
    surface(node, t, Regular, Site::Chrome, t.bg_sidebar)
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
    popup_motion(surface(node, t, Floating, Site::Popup, t.bg_elevated), t)
}

pub fn dialog(node: El, t: Tokens) -> El {
    let node = node.radius(Thick.optics(t.dark).radius);
    popup_motion(surface(node, t, Thick, Site::Popup, t.bg_elevated), t)
}

fn popup_motion(node: El, t: Tokens) -> El {
    if t.reduce_motion {
        node.transition(rune::Transition::none())
    } else {
        node.transition(rune::Transition::opacity())
            .transition_opacity_motion(crate::theme::modal_anim(false), crate::theme::page_anim(false))
    }
}

pub fn floating_button(node: El, t: Tokens) -> El {
    if matches!(t.glass, Mode::High | Mode::Balanced) {
        surface(node, t, Clear, Site::Nested, t.accent).fill(t.accent_pressed.alpha(0.94))
    } else {
        node.fill(t.accent)
    }
}

pub fn search_field(node: El, t: Tokens) -> El {
    let node = node.radius(13.);
    if t.glass == Mode::Opaque {
        node.fill(t.bg_input.alpha(1.))
    } else {
        surface(node, t, Clear, Site::Nested, t.text_muted.alpha(0.1))
    }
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
        t.text_muted = if t.dark { Color::srgb(0xcccdd4) } else { Color::srgb(0x42424a) };
        t.border_focus = if t.dark { Color::srgb(0x76c4ff) } else { Color::srgb(0x0054af) };
        t.border = if t.dark { Color::srgb(0xb5b5bf) } else { Color::srgb(0x6a6a75) };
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

// Artwork belongs to the document, below sampled surfaces. Changing workspace
// changes the palette. No hit handlers or clock.
pub fn canvas(t: Tokens, route: crate::state::Route, w: f32, h: f32) -> El {
    use crate::state::Route;
    use rune::el;
    let (a, b) = match route {
        Route::Library => (0x3995eb, 0x39cba2),
        Route::Settings => (0x8a76ee, 0x53b7ef),
        Route::Create => (0x24b7af, 0x2a86fa),
        _ => (0x438af5, 0x987be9),
    };
    let size = w.min(h).min(760.);
    let first = Color::srgb(a).alpha(if t.dark { 0.23 } else { 0.27 });
    el().key("workspace-art").absolute(0., 0.).size(w, h).clip_rounded(0.)
        .transition(rune::Transition::none())
        .child(el().absolute(0., 0.).offset(-0.27 * size, -0.31 * size).size(size, size * 0.76)
            .radius(size * 0.38).gradient(first, Color::srgb(b).alpha(0.04)))
        .child(el().absolute(0., 0.24 * h).offset(-0.22 * size, 0.).size(0.64 * size, 0.64 * size)
            .radius(0.32 * size).gradient(Color::srgb(b).alpha(0.05), Color::srgb(a).alpha(0.16)))
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "tooling"))]
mod verify;
