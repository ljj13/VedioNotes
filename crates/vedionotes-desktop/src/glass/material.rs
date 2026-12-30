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
        let (sigma, bevel, depth, dispersion, magnification, radius, shadow, frost, light_veil) =
            match self {
                Self::Clear => (5., 6., 4., 0.03, 1.005, 10., 0.07, 0.32, 0.54),
                Self::Thin => (9., 8., 7., 0.04, 1.012, 14., 0.06, 0.42, 0.72),
                Self::Regular => (16., 12., 11., 0.06, 1.02, 16., 0.09, 0.48, 0.78),
                Self::Thick => (22., 15., 14., 0.05, 1.02, 18., 0.24, 0.54, 0.84),
                Self::Floating => (16., 13., 12., 0.065, 1.025, 18., 0.21, 0.50, 0.80),
            };
        let veil = if dark { 0.88 + (light_veil - 0.72) * 0.25 } else { light_veil };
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
        0.15
    } else {
        p.veil
    };
    LensParams {
        bevel: p.bevel,
        depth: if has(REFRACT) { depth } else { 0. },
        dispersion: if has(DISPERSION) { p.dispersion } else { 0. },
        magnification: if has(REFRACT) { p.magnification } else { 1. },
        frost: if has(BLUR) { p.frost } else { 0. },
        frost_sigma: sigma / p.frost,
        rim: if !has(HIGHLIGHT) { 0. } else if dark { 0.22 } else { 0.56 },
        shadow: if has(HIGHLIGHT) { p.shadow } else { 0. },
        presence: if has(REDUCED) { 1. } else { opacity.clamp(0., 1.) },
        tint: rgb(if dark { 0x1c1d23 } else { 0xfafaff }),
        tint_amount: if dark { 0.18 } else { 0.04 },
        veil,
        preserve_backdrop_alpha: true,
        ..Default::default()
    }
}
