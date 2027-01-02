//! Isolated development scene. Manual operation never sets a timer.
use crate::{icons, state::AppState, theme::{ControlFeedback, Tokens}};
use rune::{col, row, text, Cx, Drag, El, Phase, Pixels, PixelsWrap, ScrollSpec, Tx};
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub struct Lab {
    pub stage: usize,
    pub offset: f32,
    pub blur: bool,
    pub refraction: bool,
    pub dispersion: bool,
    pub demo: bool,
}

impl Lab {
    pub fn stage(stage: usize) -> Self {
        Self {
            stage,
            offset: 0.,
            blur: stage >= 2,
            refraction: stage >= 3,
            dispersion: stage >= 4,
            demo: false,
        }
    }

    pub fn open(s: &mut AppState) {
        s.is_headless_scene = true;
        s.nav.glass_quality = super::GlassQuality::High;
        s.glass_lab = Some(Self::stage(4));
    }

    pub fn record(s: &mut AppState) {
        Self::open(s);
        s.glass_lab = Some(Self { demo: true, ..Self::stage(0) });
    }

    // Seven-second, opt-in recording timeline. Last three seconds show motion
    // with all optics enabled. No simulated movement in the desktop application.
    pub fn advance(&mut self, now: f64, tx: &mut Tx) -> bool {
        if !self.demo { return false; }
        *self = Self::timeline(now);
        if self.demo { tx.wake_after(std::time::Duration::from_millis(16)); }
        true
    }

    pub fn timeline(now: f64) -> Self {
        let now = now.clamp(0., 7.);
        Self {
            offset: (now as f32 * 64.).rem_euclid(256.),
            demo: now < 7.,
            ..Self::stage((now as usize).min(4))
        }
    }

    fn toggle(&mut self, i: usize) {
        self.demo = false;
        match i {
            0 => self.blur = !self.blur,
            1 => self.refraction = !self.refraction,
            _ => self.dispersion = !self.dispersion,
        }
        self.stage = match (self.blur, self.refraction, self.dispersion) {
            (false, false, _) => 1,
            (_, false, _) => 2,
            (_, true, false) => 3,
            (_, true, true) => 4,
        };
    }
}

// One repeatable image. Thick diagonals expose displacement, narrow rules
// and checks expose the filter's frequency response.
pub(super) fn chart() -> &'static Pixels {
    static IMAGE: OnceLock<Pixels> = OnceLock::new();
    IMAGE.get_or_init(|| {
        let mut data = Vec::with_capacity(256 * 256 * 4);
        for y in 0..256 {
            for x in 0..256 {
                let color = if (x + y) % 256 < 25 { [248, 95, 48, 255] }
                    else if x % 64 < 4 { [16, 27, 56, 255] }
                    else if y % 64 < 3 { [255, 255, 255, 255] }
                    else if (x / 32 + y / 32) % 2 == 0 { [20, 108, 199, 255] }
                    else { [201, 235, 248, 255] };
                data.extend_from_slice(&color);
            }
        }
        Pixels::from_rgba(256, 256, data)
    })
}

fn controls(lab: Lab, t: Tokens) -> El {
    let mut modes = row().w_full().gap(6.).items_center();
    for (i, label) in ["A 关闭", "B 透明", "C 模糊", "D 折射", "E 完整"].into_iter().enumerate() {
        let preset = Lab::stage(i);
        let active = lab.stage == i && lab.blur == preset.blur
            && lab.refraction == preset.refraction && lab.dispersion == preset.dispersion;
        modes = modes.child(
            row().key(format!("lab-mode-{i}")).role("button").focusable(true)
                .label(label).a11y_selected(active).radius(9.).px(12.).h(32.).center()
                .fill(if active { t.accent_fill() } else { t.bg_active }).control_feedback(t)
                .on_press(move |s: &mut AppState| {
                    let offset = s.glass_lab.map_or(0., |l| l.offset);
                    s.glass_lab = Some(Lab { offset, ..Lab::stage(i) });
                })
                .child(text(label).font(t.label()).color(if active { t.text_on_accent } else { t.text })),
        );
    }
    let switches = [("模糊", lab.blur), ("折射", lab.refraction), ("色散", lab.dispersion)];
    for (i, (label, enabled)) in switches.into_iter().enumerate() {
        modes = modes.child(
            row().key(format!("lab-switch-{i}")).role("button").focusable(true)
                .label(label).a11y_selected(enabled)
                .radius(8.).px(8.).h(32.).center().fill(t.bg_card).control_feedback(t)
                .on_press(move |s: &mut AppState| {
                    if let Some(l) = &mut s.glass_lab { l.toggle(i); }
                })
                .child(text(format!("{} {label}", if enabled { "✓" } else { "–" }))
                    .font(t.label()).color(t.text)),
        );
    }
    modes
}

pub fn view(lab: Lab, t: Tokens, cx: &mut Cx<AppState>) -> El {
    let (w, h) = (cx.window_width(), cx.window_height());
    let backend = cx.gpu_adapter_info().map(|a| a.backend.to_str()).unwrap_or("未识别");
    let tier = match cx.render_tier() {
        Some(rune::RenderTier::HardwareGpu) => "硬件 GPU",
        Some(_) => "软件渲染",
        None => "设备待确认",
    };
    let status = format!("{backend} · {tier} · {:.0}% · {}",
        cx.env().scale * 100., t.glass.description());
    let mut sheet = col().key("lab-scroll").w_full().grow(1.).min_h(0.)
        .scroll(ScrollSpec::default());
    for n in 0..10 {
        sheet = sheet.child(
            row().w_full().h(228.).shrink_by(0.).items_center()
                .pixels_wrap(chart(), [lab.offset, 0., 256., 256.], PixelsWrap::Repeat)
                .child(row().min_w(0.).max_w(w).gap(16.).items_center().px(14.).py(10.).radius(14.).fill(t.bg_card)
                    .child(icons::app_logo(70.))
                    .child(text(format!("0{n}    VedioNotes    玻璃后方的滚动图文    ABC 0123456789"))
                        .font(if w < 920. { t.section_title() } else { t.page_title() }).color(t.text).min_w(0.).truncate())),
        );
    }
    let panel = col().key("lab-lens").absolute((w - 404.) * 0.5, (h - 214.) * 0.5 + 48.)
        .size(404., 214.).radius(20.).center().gap(8.);
    col().key("glass-lab").w_full().h_full().fill(t.bg)
        .child(row().w_full().h(crate::TITLEBAR_HEIGHT).window_drag().items_center().px(18.).gap(16.)
            .child(text("VedioNotes   /   Glass Lab").font(t.body_medium()).color(t.text))
            .child(text(status).font(t.caption()).color(t.text_secondary).truncate()))
        .child(controls(lab, t).px(14.).py(8.))
        .child(sheet.on_drag(|s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            if let Some(l) = &mut s.glass_lab {
                match d.phase {
                    Phase::Down => { l.demo = false; d.data = l.offset; }
                    Phase::Move => { l.offset = (d.data + d.dx).rem_euclid(256.); tx.instant(); }
                    Phase::Up => {}
                }
            }
        }))
        .child(super::lab_surface(panel, t, lab)
            .child(icons::app_logo(44.).key("lab-foreground"))
            .child(text("前景 · 清晰文字").font(t.page_title()).color(t.text))
            .child(text("横向拖动棋盘格，滚轮浏览图文").font(t.body()).color(t.text)))
}
