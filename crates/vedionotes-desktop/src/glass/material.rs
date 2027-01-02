use super::Mode;
use rune_fx::{rgb, LensParams};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GlassMaterial {
    Clear,
    Thin,
    Regular,
    Thick,
    Floating,
}

const BLUR: u8 = 1;
const REFRACT: u8 = 2;
const DISPERSION: u8 = 4;
const HIGHLIGHT: u8 = 8;
const LAB: u8 = 16;
const REDUCED: u8 = 32;
const BALANCED: u8 = 64;

#[derive(Clone, Copy)]
pub struct Optics {
    pub sigma: f32,
    pub bevel: f32,
    pub depth: f32,
    pub dispersion: f32,
    pub magnification: f32,
    pub radius: f32,
    pub shadow: f32,
    pub frost: f32,
    pub veil: f32,
}

impl GlassMaterial {
    pub fn optics(self, dark: bool) -> Optics {
        // The shader restores saturation and compresses brightness with frost.
        // Keep the optical blur radius independent of that transfer.
        // Dark values include a readability floor. With Rune's linear veil a
        // white backing still contributes ~0.6 luminance after full frost.
        let (sigma, bevel, depth, dispersion, magnification, radius, shadow, light, night) =
            match self {
                Self::Clear => (4., 6., 3.5, 0.022, 1.003, 10., 0.024, 0.20, 0.27),
                Self::Thin => (9., 8.5, 7.4, 0.033, 1.009, 16., 0.024, 0.53, 0.735),
                Self::Regular => (16., 11., 9., 0.042, 1.004, 22., 0.036, 0.59, 0.75),
                Self::Thick => (22., 14., 12., 0.035, 1.009, 22., 0.135, 0.69, 0.79),
                Self::Floating => (15., 11., 10., 0.044, 1.008, 20., 0.105, 0.56, 0.75),
            };
        let veil = if dark { night } else { light };
        let frost = if dark { 0.60 } else { 0.43 };
        Optics { sigma, bevel, depth, dispersion, magnification, radius, shadow, frost, veil }
    }

    // The slot owns the theme and quality through its exit transition. Never
    // reconstruct these values from a now different screen in the compositor.
    pub fn payload(self, dark: bool, mode: Mode, reduced: bool, nested: bool) -> [f32; 4] {
        let mut bits = REFRACT | HIGHLIGHT;
        if !nested { bits |= BLUR; }
        bits |= if mode == Mode::High { DISPERSION } else { BALANCED };
        if reduced { bits |= REDUCED; }
        [self as u8 as f32, dark as u8 as f32, bits as f32, 0.]
    }
}

pub fn lab_payload(l: super::lab::Lab, dark: bool) -> [f32; 4] {
    let mut bits = LAB;
    if l.blur { bits |= BLUR; }
    if l.refraction { bits |= REFRACT; }
    if l.dispersion && l.refraction { bits |= DISPERSION; }
    if l.stage == 4 { bits |= HIGHLIGHT; }
    [GlassMaterial::Thin as u8 as f32, dark as u8 as f32, bits as f32, 0.]
}

pub fn lens([id, dark, flags, _]: [f32; 4], scale: f32, opacity: f32) -> LensParams {
    use GlassMaterial::*;
    let m = [Clear, Thin, Regular, Thick, Floating]
        .get(id as usize).copied().unwrap_or(Regular);
    let dark = dark > 0.5;
    let p = m.optics(dark);
    let has = |bit| (flags as u8 & bit) != 0;
    let balanced = has(BALANCED);
    let sigma = (p.sigma * if balanced { 0.82 } else { 1. }).min(64. / scale.max(0.5));
    let depth = p.depth * if balanced { 0.8 } else { 1. };
    let veil = if has(LAB) {
        if dark { 0.69 } else { 0.42 }
    } else if !has(BLUR) {
        Clear.optics(dark).veil
    } else {
        p.veil
    };
    let rim = match m {
        Regular => 0.09,
        Thin => 0.15,
        Thick => 0.18,
        Floating | Clear => 0.245,
    };
    LensParams {
        bevel: p.bevel,
        depth: if has(REFRACT) { depth } else { 0. },
        dispersion: if has(DISPERSION) { p.dispersion } else { 0. },
        magnification: if has(REFRACT) { p.magnification } else { 1. },
        frost: if has(BLUR) { p.frost } else { 0. },
        frost_sigma: sigma / p.frost,
        rim: if !has(HIGHLIGHT) { 0. } else if dark { rim * 0.44 } else { rim },
        shadow: if has(HIGHLIGHT) { p.shadow } else { 0. },
        presence: if has(REDUCED) { 1. } else { opacity.clamp(0., 1.) },
        tint: rgb(if dark { 0x18191e } else { 0xffffff }),
        tint_amount: if dark { 0.135 } else { 0.018 },
        veil,
        preserve_backdrop_alpha: true,
        ..Default::default()
    }
}

pub(super) fn mode(flags: f32) -> Mode {
    if flags as u8 & BALANCED != 0 { Mode::Balanced } else { Mode::High }
}

pub(super) fn responsive([id, _, flags, _]: [f32;4]) -> bool {
    id == GlassMaterial::Clear as u8 as f32 && flags as u8 & REDUCED == 0
}
