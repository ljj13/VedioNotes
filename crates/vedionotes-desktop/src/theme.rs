//! VedioNotes native design system — a restrained liquid-glass layer over
//! `rune_theme_opencode`.

use rune::{Color, El, Family, TextStyle, col, el, row, text};
use rune_kit::Kit;

/// Prefer local system faces, with the bundled Inter and CJK fallbacks.
pub const SANS_FAMILIES: &str =
    "\"SF Pro Text\", \"PingFang SC\", \"Segoe UI Variable\", \"Segoe UI\", Inter, \"Noto Sans CJK SC\", \"Microsoft YaHei UI\", \"Microsoft YaHei\", sans-serif";

/// Monospace font stack covering Latin (IBM Plex Mono) and CJK monospace fallback.
pub const MONO_FAMILIES: &str =
    "\"IBM Plex Mono\", \"Noto Sans Mono CJK SC\", \"Cascadia Mono\", \"Consolas\", monospace";

/// Density preset mapped to persisted `appearance.density`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DensityMode {
    #[default]
    Comfortable,
    Compact,
}

impl DensityMode {
    #[allow(dead_code)]
    pub fn from_pref(value: &str) -> Self {
        if value.eq_ignore_ascii_case("compact") {
            Self::Compact
        } else {
            Self::Comfortable
        }
    }

    #[allow(dead_code)]
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Compact => "compact",
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            Self::Comfortable => 1.0,
            Self::Compact => 0.85,
        }
    }
}

/// Resolved per-frame visual tokens derived from `rune_theme_opencode::kit(dark)`.
#[derive(Clone, Copy)]
pub struct Tokens {
    pub kit: &'static Kit,
    #[allow(dead_code)]
    pub dark: bool,
    pub reduce_motion: bool,
    pub glass: crate::glass::Mode,
    pub hair: f32,
    pub d: f32,

    // Grouped canvas, sidebar material and elevated content
    pub bg: Color,
    pub bg_sidebar: Color,
    pub bg_reader: Color,
    pub bg_card: Color,
    pub bg_elevated: Color,
    pub bg_input: Color,
    pub bg_hover: Color,
    pub bg_active: Color,

    // Borders
    pub border: Color,
    pub border_subtle: Color,
    /// A quiet edge for ordinary surfaces. Focus uses its own contrast token.
    pub border_highlight: Color,
    pub border_focus: Color,

    // Text
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_on_accent: Color,

    // Accent & semantics
    pub accent: Color,
    pub accent_text: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_soft: Color,
    pub ok: Color,
    pub ok_soft: Color,
    pub warn: Color,
    pub warn_soft: Color,
    pub err: Color,
    pub err_soft: Color,
    pub info: Color,
    pub info_soft: Color,
}

impl Tokens {
    pub fn resolve(dark: bool, scale: f32, density: DensityMode) -> Self {
        let kit = rune_theme_opencode::kit(dark);
        let hair = (1.0 / scale.max(1.0)).max(0.5);
        let d = density.scale();
        if dark {
            let accent = Color::srgb_u8(0x00, 0x65, 0xCF);
            let ok = Color::srgb_u8(0x30, 0xD1, 0x58);
            let warn = Color::srgb_u8(0xFF, 0xBC, 0x57);
            let err = Color::srgb_u8(0xFF, 0x96, 0x90);
            let info = Color::srgb_u8(0x75, 0xC1, 0xFF);
            Self {
                kit,
                dark,
                reduce_motion: false,
                glass: crate::glass::Mode::Off,
                hair,
                d,
                bg: Color::srgb(0x18181b),
                // Alpha is intentional. Panels retain a small amount of the app
                // background so adjacent surfaces read as one material family.
                bg_sidebar: Color::srgba_u8(0x20, 0x22, 0x28, 0xEF),
                bg_reader: Color::srgb(0x292a30),
                bg_card: Color::srgba_u8(0x22, 0x22, 0x26, 0xFF),
                bg_elevated: Color::srgba_u8(0x30, 0x30, 0x36, 0xFF),
                bg_input: Color::srgba_u8(0x1C, 0x1C, 0x1E, 0xDB),
                bg_hover: Color::srgba_u8(0x41, 0x41, 0x45, 0xE8),
                bg_active: Color::srgba_u8(0x48, 0x48, 0x4C, 0xF0),
                border: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x20),
                border_subtle: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x15),
                border_highlight: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x28),
                border_focus: Color::srgb_u8(0x64, 0xB4, 0xFF),
                text: Color::srgb_u8(0xF5, 0xF5, 0xF7),
                text_secondary: Color::srgb_u8(0xBB, 0xBB, 0xC3),
                text_muted: Color::srgb_u8(0xAE, 0xAE, 0xB5),
                text_on_accent: Color::srgb_u8(0xFF, 0xFF, 0xFF),
                accent,
                accent_text: Color::srgb_u8(0x87, 0xC7, 0xFF),
                accent_hover: Color::srgb_u8(0x08, 0x71, 0xDD),
                accent_pressed: Color::srgb_u8(0x00, 0x58, 0xB9),
                accent_soft: info.alpha(0.16),
                ok,
                ok_soft: ok.alpha(0.14),
                warn,
                warn_soft: warn.alpha(0.14),
                err,
                err_soft: err.alpha(0.14),
                info,
                info_soft: info.alpha(0.14),
            }
        } else {
            let accent = Color::srgb(0x007aff);
            let ok = Color::srgb_u8(0x18, 0x68, 0x31);
            let warn = Color::srgb_u8(0x84, 0x47, 0x00);
            let err = Color::srgb_u8(0xB3, 0x24, 0x26);
            let info = Color::srgb_u8(0x00, 0x59, 0xAE);
            Self {
                kit,
                dark,
                reduce_motion: false,
                glass: crate::glass::Mode::Off,
                hair,
                d,
                bg: Color::srgb(0xfafbff),
                bg_sidebar: Color::srgb(0xeaf5ff).alpha(0.93),
                bg_reader: Color::WHITE,
                bg_card: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xFF),
                bg_elevated: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xFC),
                bg_input: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xEF),
                bg_hover: Color::srgb(0xe6f1ff).alpha(0.76),
                bg_active: Color::srgb(0xd9eaff).alpha(0.92),
                border: Color::srgba_u8(0x14, 0x14, 0x20, 0x20),
                border_subtle: Color::srgba_u8(0x14, 0x14, 0x20, 0x13),
                border_highlight: Color::srgba_u8(0x14, 0x14, 0x20, 0x23),
                border_focus: Color::srgb_u8(0x00, 0x61, 0xCB),
                text: Color::srgb_u8(0x1D, 0x1D, 0x1F),
                text_secondary: Color::srgb_u8(0x53, 0x53, 0x5B),
                text_muted: Color::srgb_u8(0x60, 0x60, 0x66),
                text_on_accent: Color::srgb_u8(0xFF, 0xFF, 0xFF),
                accent,
                accent_text: Color::srgb_u8(0x00, 0x54, 0xAD),
                accent_hover: Color::srgb(0x0066d8),
                accent_pressed: Color::srgb_u8(0x00, 0x4F, 0xAD),
                accent_soft: accent.alpha(0.10),
                ok,
                ok_soft: ok.alpha(0.11),
                warn,
                warn_soft: Color::srgb_u8(0xB8, 0x73, 0x14).alpha(0.11),
                err,
                err_soft: err.alpha(0.11),
                info,
                info_soft: info.alpha(0.11),
            }
        }
    }

    #[allow(dead_code)]
    pub fn s1(&self) -> f32 { 4.0 * self.d }
    #[allow(dead_code)]
    pub fn s2(&self) -> f32 { 8.0 * self.d }
    pub fn s3(&self) -> f32 { 12.0 * self.d }
    pub fn s4(&self) -> f32 { 16.0 * self.d }
    pub fn s5(&self) -> f32 { 20.0 * self.d }
    pub fn s6(&self) -> f32 { 24.0 * self.d }

    pub fn r_sm(&self) -> f32 { 9.0 }
    pub fn r_md(&self) -> f32 { 11.0 }
    pub fn control_height(self) -> f32 { if self.d < 1. { 30. } else { 34. } }
    pub fn selection(self) -> Color {
        if self.glass == crate::glass::Mode::Opaque { self.bg_active.alpha(1.) }
        else if self.dark { Color::srgb(0x0a84ff).alpha(0.25) }
        else { Color::srgb(0x007aff).alpha(0.115) }
    }
    // White labels need a darker fill than the system accent (4.02:1).
    pub fn accent_fill(self) -> Color {
        if self.dark { self.accent } else { Color::srgb(0x006fe8) }
    }
    pub fn scrim(self) -> Color {
        if self.dark { Color::BLACK.alpha(0.36) } else { Color::srgb(0x182b48).alpha(0.15) }
    }
    pub fn field(self, input: rune_kit::TextInput) -> El {
        input.height(self.control_height()).text_style(self.label()).build(self.kit)
            .radius(self.r_md()).continuous_corners()
    }
    pub fn r_lg(&self) -> f32 { 16.0 }

    pub fn shadow(self) -> Color {
        if self.dark { Color::BLACK.alpha(0.14) } else { Color::srgb(0x23456b).alpha(0.042) }
    }

    pub fn page_title(&self) -> TextStyle {
        TextStyle::new(26.0, 620.0).lh(32.0).tracking(-0.55)
    }
    pub fn section_title(&self) -> TextStyle {
        TextStyle::new(17.0, 600.0).lh(22.0).tracking(-0.25)
    }
    #[allow(dead_code)]
    pub fn card_title(&self) -> TextStyle {
        TextStyle::new(14.0, 600.0).lh(20.0)
    }
    pub fn body(&self) -> TextStyle {
        TextStyle::new(14.0, 400.0).lh(21.0)
    }
    pub fn body_medium(&self) -> TextStyle {
        TextStyle::new(14.0, 500.0).lh(20.0)
    }
    pub fn label(&self) -> TextStyle {
        TextStyle::new(13.0, 500.0).lh(18.0)
    }
    pub fn caption(&self) -> TextStyle {
        TextStyle::new(12.0, 450.0).lh(17.0)
    }
    pub fn mono(&self) -> TextStyle {
        TextStyle::new(12.0, 450.0).lh(17.0).family(Family::Mono)
    }
    pub fn kpi(&self) -> TextStyle {
        TextStyle::new(25.0, 650.0).lh(30.0).tracking(-0.5)
    }
}

/// Tinted glyphs separate tool categories from selection state.
pub fn glyph_tile(icon: &'static rune::Icon, tint: Color, side: f32) -> El {
    row().size(side, side).shrink_by(0.0).center().radius(side * 0.26)
        .continuous_corners()
        .fill(tint)
        .child(crate::icons::ic(icon, side * 0.68, Color::WHITE))
}

/// Shared translucent panel with a restrained border and consistent rhythm.
pub fn card(t: Tokens) -> El {
    let card = col().radius(t.r_lg()).continuous_corners().padding(t.s4()).gap(t.s3());
    if !t.dark && matches!(t.glass, crate::glass::Mode::High | crate::glass::Mode::Balanced) {
        crate::glass::panel(card, t)
    } else {
        card.fill(t.bg_card).shadow(1.0, 4.0, t.shadow())
    }
}

/// Static loading placeholders avoid animation and never contain selectable content.
pub fn skeleton(t: Tokens, key: &str, label: &str, rows: usize) -> El {
    let mut block = col().key(key).role("status").label(label).w_full().gap(t.s3())
        .child(text(label).font(t.caption()).color(t.text_secondary).wrap());
    for idx in 0..rows {
        let weight = [0.85, 1.0, 0.6][idx % 3];
        block = block.child(row().key(format!("{key}-row-{idx}")).w_full()
            .child(el().w(0.0).grow(weight).h(12.0).radius(t.r_sm()).fill(t.bg_active))
            .child(el().w(0.0).grow(1.0 - weight)));
    }
    block
}

/// Compact section header with optional subtitle and right-aligned action slot.
pub fn page_header(t: Tokens, title: &str, subtitle: &str, action: Option<El>) -> El {
    let mut header = row()
        .w_full()
        .items_center()
        .gap(t.s3())
        .pb(t.s1())
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(t.page_title()).color(t.text).truncate())
                .child(text(subtitle).font(t.body()).color(t.text_muted).truncate()),
        );
    if let Some(act) = action {
        header = header.child(act);
    }
    header
}

/// Subtle horizontal hairline divider.
pub fn divider(t: Tokens) -> El {
    el().w_full().h(t.hair).fill(t.border_subtle)
}

/// Semantic status dot.
pub fn status_dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size * 0.5).fill(color)
}

pub fn task_status(t: Tokens, state: vedionotes_core::task_store::TaskState) -> (&'static str, Color, Color) {
    use vedionotes_core::task_store::TaskState as TS;
    match state {
        TS::Succeeded => ("成功", t.ok, t.ok_soft),
        TS::Running => ("运行中", t.accent_text, t.accent_soft),
        TS::Queued => ("排队中", t.info, t.info_soft),
        TS::Failed => ("失败", t.err, t.err_soft),
        TS::Cancelled => ("已取消", t.warn, t.warn_soft),
    }
}

/// Compact pill badge.
pub fn pill(t: Tokens, label: &str, fg: Color, bg: Color) -> El {
    row()
        .h(20.0)
        .px(7.0)
        .radius(999.0)
        .items_center()
        .gap(4.0)
        .fill(bg)
        .child(text(label).font(t.caption()).color(fg))
}

/// Custom controls press immediately and relax without spring overshoot.
fn feedback(t: Tokens, node: El, pressed: Color) -> El {
    let release = release_anim(t.reduce_motion);
    let node = node.hover_brightness(1.035).hover_motion(hover_anim(t.reduce_motion), release)
        .press_fill(pressed)
        .press_motion(press_anim(t.reduce_motion), release);
    if !t.reduce_motion { node.press_scale(0.98) } else { node }
}

/// Shared interaction timing for custom rows, tabs and toolbar controls.
pub trait ControlFeedback {
    fn control_feedback(self, t: Tokens) -> El;
}

impl ControlFeedback for El {
    fn control_feedback(self, t: Tokens) -> El {
        feedback(t, self, t.bg_active)
    }
}

fn button_feedback(t: Tokens, node: El, primary: bool) -> El {
    let hover = if primary { t.accent_hover } else { t.bg_hover };
    let down = if primary { t.accent_pressed } else { t.bg_active };
    let node = feedback(t, node.hover_fill(hover), down);
    // Primary actions retain the immediate acknowledgement contract.
    if primary { node.press_motion(rune::Curve::Instant, release_anim(t.reduce_motion)) } else { node }
}

/// Shared action surface for toolbar and form buttons.
pub fn action_btn<S: 'static>(
    t: Tokens,
    key: &str,
    label: &str,
    primary: bool,
    disabled: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let (bg, fg, border_c) = if disabled {
        (t.bg_hover.alpha(0.5), t.text_muted, t.border_subtle)
    } else if primary {
        (t.accent_fill(), t.text_on_accent, t.accent_fill())
    } else {
        (t.bg_elevated, t.text, t.border_highlight)
    };
    let mut node = row()
        .key(key)
        .role("button")
        .label(label)
        .h(t.control_height())
        .px(12.0 * t.d.max(0.92))
        .radius(t.r_md()).continuous_corners()
        .items_center()
        .justify_center()
        .gap(6.0)
        .fill(bg)
        .border(t.hair, border_c)

        .focusable(!disabled)
        .child(text(label).font(t.label()).color(fg));
    if !disabled {
        node = button_feedback(t, node, primary).on_press(on_press);
    }
    node
}

/// A selectable filter or option, distinct from a submit action.
pub fn choice<S: 'static>(
    t: Tokens, key: &str, label: &str, selected: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    row().key(key).role("button").label(label).a11y_selected(selected)
        .h(28.0).px(9.0).radius(14.0).center()
        .fill(if selected { t.accent_soft } else { t.text_muted.alpha(0.075) })
        .border(t.hair, if selected { t.border_focus.alpha(0.42) } else { Color::TRANSPARENT })
        .hover_fill(if selected { t.accent_soft } else { t.bg_hover })
        .control_feedback(t)
        .focusable(true).on_press(on_press)
        .child(text(label).font(t.label()).color(if selected { t.accent_text } else { t.text_secondary }).truncate())
}

pub fn choice_group<S: 'static>(
    t: Tokens, key: &str, labels: &[&str], selected: usize,
    on_pick: impl Fn(&mut S, usize, &mut rune::Tx) + Copy + 'static,
) -> El {
    let mut group = row().key(key).w_full().gap(6.0).flex_wrap();
    for (i, label) in labels.iter().enumerate() {
        group = group.child(choice(t, &format!("{key}-{i}"), label, selected == i,
            move |s, tx| on_pick(s, i, tx)));
    }
    group
}

/// Compact destructive button.
pub fn danger_btn<S: 'static>(
    t: Tokens,
    key: &str,
    label: &str,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let hm = hover_anim(t.reduce_motion);
    row()
        .key(key)
        .role("button")
        .label(label)
        .h(28.0)
        .px(10.0)
        .radius(t.r_md()).continuous_corners()
        .items_center()
        .justify_center()
        .fill(t.err_soft)
        .border(t.hair, t.err.alpha(0.35))
        .hover_fill(t.err.alpha(0.16))
        .hover_motion(hm, hm)
        .press_fill(t.err.alpha(0.18))
        .press_motion(press_anim(t.reduce_motion), release_anim(t.reduce_motion))
        .focusable(true)
        .on_press(on_press)
        .child(text(label).font(t.label()).color(t.err))
}

/// Small metadata key/value row.
pub fn kv_row(t: Tokens, key: &str, value: &str, mono_value: bool) -> El {
    row()
        .w_full()
        .items_center()
        .gap(t.s3())
        .py(3.0)
        .child(text(key).font(t.caption()).color(t.text_muted).w(116.0))
        .child(
            text(value).help(value)
                .font(if mono_value { t.mono() } else { t.label() })
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .selectable(true),
        )
}

/// Compact KPI summary card for Home dashboard.
#[allow(dead_code)]
pub fn metric_card(t: Tokens, key: &str, label: &str, value: &str, hint: &str, accent: Color) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .fill(t.bg_card)
        .border(t.hair, t.border)
        .radius(t.r_lg())
        .padding(t.s3())
        .gap(4.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(status_dot(accent, 6.0))
                .child(text(label).font(t.caption()).color(t.text_muted).truncate()),
        )
        .child(text(value).font(t.kpi()).color(t.text))
        .child(text(hint).font(t.caption()).color(t.text_secondary).truncate())
}

/// Styled bordered toggle switch row using a native animated pill knob.
pub fn toggle_row<S: 'static>(
    t: Tokens,
    key: &str,
    title: &str,
    desc: &str,
    on: bool,
    on_toggle: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let knob = el()
        .key(format!("{key}-knob"))
        .size(18.0, 18.0)
        .radius(9.0).frame_motion(knob_anim(t.reduce_motion))
        .fill(Color::WHITE)
        .shadow(1.0, 2.0, Color::BLACK.alpha(0.22))
        .absolute(if on { 20.0 } else { 2.0 }, 2.0);
    let track = el()
        .key(format!("{key}-switch"))
        .role("switch")
        .label(title)
        .checked(on)
        .focusable(true)
        .size(40.0, 22.0)
        .radius(11.0)
        .fill(if on { t.accent } else { t.text_secondary.alpha(0.55) })
        .hover_fill(if on { t.accent_hover } else { t.text_secondary })
        .control_feedback(t)
        .border(t.hair, if on { t.accent } else { t.text_secondary })
        .on_press(move |s: &mut S, tx: &mut rune::Tx| {
            if !t.reduce_motion { tx.color_motion(rune::Spring::new(0.155, 0.)); }
            if t.reduce_motion {
                tx.instant();
            } else {
                tx.motion_curve(switch_anim(t.reduce_motion));
            }
            on_toggle(s, tx);
        })
        .child(knob);
    row()
        .key(key)
        .w_full()
        .items_center()
        .gap(t.s3())
        .py(6.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(t.body_medium()).color(t.text))
                .child(text(desc).font(t.caption()).color(t.text_muted).wrap()),
        )
        .child(track)
}

/// Crisp content-hugging segmented tabs that never truncate CJK labels.
pub fn segmented_tabs<S: 'static>(
    t: Tokens,
    key: &str,
    labels: &[&str],
    selected: usize,
    on_pick: impl Fn(&mut S, usize, &mut rune::Tx) + 'static,
) -> El {
    let cb = std::rc::Rc::new(on_pick);
    // Stable boxes keep label metrics, focus and hit testing independent of
    // the one moving background. Short CJK tabs can share a narrow rail.
    let width = |label: &str| label.chars().map(|c| {
        if c.is_ascii_whitespace() { 4. } else if c.is_ascii() { 9. } else { 13. }
    }).sum::<f32>() + 19.;
    let mut bar = row().key(key).role("tablist").padding(3.).radius(17.)
        .fill(t.text_muted.alpha(0.115)).items_center().shrink_by(0.);
    if let Some(label) = labels.get(selected) {
        let x = 3. + labels[..selected].iter().map(|s| width(s)).sum::<f32>();
        bar = bar.child(el().key(format!("{key}-thumb")).absolute(x, 3.)
            .size(width(label), 28.).radius(14.).fill(t.bg_elevated)
            .shadow(1., 3., t.shadow()).frame_motion(segment_anim(t.reduce_motion))
            .transition(rune::Transition::none()));
    }
    for (idx, lbl) in labels.iter().enumerate() {
        let active = idx == selected;
        let cb = cb.clone();
        bar = bar.child(row().key(format!("{key}-{idx}")).role("tab").label(*lbl)
            .a11y_selected(active).size(width(lbl),28.).shrink_by(0.).radius(14.).center()
            .hover_fill(if active { Color::TRANSPARENT } else { t.text.alpha(0.055) })
            .control_feedback(t).focusable(true)
            .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                tx.motion_curve(segment_anim(t.reduce_motion));
                cb(s, idx, tx)
            })
            .child(text(*lbl).font(t.label()).color(if active { t.text } else { t.text_secondary })));
    }
    bar
}

/// Compact square icon-only toolbar button with hover tooltip.
pub fn icon_btn<S: 'static>(
    t: Tokens,
    key: &str,
    icon: &'static rune::Icon,
    tooltip: &str,
    active: bool,
    disabled: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let fg = if disabled {
        t.text_muted.alpha(0.5)
    } else if active {
        t.accent
    } else {
        t.text_secondary
    };
    let bg = if active {
        t.accent_soft
    } else {
        Color::TRANSPARENT
    };
    let mut node = row()
        .key(key)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .size(28.0, 28.0)
        .radius(t.r_sm())
        .center()
        .fill(bg)
        .focusable(!disabled)
        .child(crate::icons::ic(icon, 15.0, fg));
    if !disabled {
        node = feedback(t, node.hover_fill(if active { t.accent_soft } else { t.bg_hover }),
            t.bg_active).on_press(on_press);
    }
    node
}

/// Subtle icon + label button used in toolbars and menus.
pub fn icon_label_btn<S: 'static>(
    t: Tokens,
    key: &str,
    icon: &'static rune::Icon,
    label: &str,
    primary: bool,
    disabled: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let (bg, fg, border_c) = if disabled {
        (t.bg_hover.alpha(0.45), t.text_muted, t.border_subtle)
    } else if primary {
        (t.accent_fill(), t.text_on_accent, t.accent_fill())
    } else {
        (t.bg_elevated, t.text, t.border_highlight)
    };
    let mut node = row()
        .key(key)
        .role("button")
        .label(label)
        .h(t.control_height())
        .px(11.0 * t.d.max(0.92))
        .radius(t.r_md()).continuous_corners()
        .items_center()
        .justify_center()
        .gap(6.0)
        .fill(bg)
        .border(t.hair, border_c)

        .focusable(!disabled)
        .child(crate::icons::ic(icon, 14.0, fg))
        .child(text(label).font(t.label()).color(fg));
    if !disabled {
        node = button_feedback(t, node, primary).on_press(on_press);
    }
    node
}

/// Dropdown menu row item for reader "More" menu and popovers.
pub fn menu_row<S: 'static>(
    t: Tokens,
    key: &str,
    icon: &'static rune::Icon,
    label: &str,
    danger: bool,
    on_press: impl Fn(&mut S, &mut rune::Tx) + 'static,
) -> El {
    let fg = if danger { t.err } else { t.text };
    let ic_fg = if danger { t.err } else { t.text_secondary };
    let hm = hover_anim(t.reduce_motion);
    row()
        .key(key)
        .role("menuitem")
        .label(label)
        .w_full()
        .h(30.0)
        .px(10.0)
        .radius(t.r_sm())
        .items_center()
        .gap(8.0)
        .hover_fill(if danger { t.err_soft } else { t.bg_hover })
        .hover_motion(hm, hm)
        .press_fill(if danger { t.err_soft } else { t.bg_active })
        .press_motion(press_anim(t.reduce_motion), release_anim(t.reduce_motion))
        .focusable(true)
        .on_press(on_press)
        .child(crate::icons::ic(icon, 14.0, ic_fg))
        .child(text(label).font(t.label()).color(fg))
}

pub const PROSE_WIDTH: f32 = 740.0;

pub fn article_title(t: Tokens, title: &str) -> El {
    text(title).w_full().font(TextStyle::new(24.0, 650.0).lh(32.0).tracking(-0.3))
        .color(t.text).wrap().selectable(true)
}

/// Notion-inspired Markdown reading typography tuned for Chinese + Latin prose,
/// clean tables, subtle rounded code blocks, and generous heading hierarchy.
pub fn notion_markdown_style(t: Tokens) -> rune_kit::MarkdownStyle {
    rune_kit::MarkdownStyle::from_kit(t.kit)
        .body_font(TextStyle::new(14.0, 400.0).lh(23.0))
        .paragraph_margin(0.0, 11.0)
        .inline_code_pad(0.0)
        .inline_code_font(0.93, 500.0)
        .inline_code_bg(t.text_secondary.alpha(0.10))
        .inline_code_text(t.text)
        .heading_font(1, TextStyle::new(22.0, 680.0).lh(30.0).tracking(-0.35))
        .heading_font(2, TextStyle::new(17.5, 640.0).lh(25.0).tracking(-0.2))
        .heading_font(3, TextStyle::new(15.0, 620.0).lh(22.0).tracking(-0.1))
        .heading_font(4, TextStyle::new(13.5, 600.0).lh(20.0))
        .heading_margin(1, 20.0, 10.0)
        .heading_margin(2, 18.0, 8.0)
        .heading_margin(3, 14.0, 6.0)
        .quote(t.accent.alpha(0.65), 3.0, 14.0, t.text_secondary)
        .table_outline(Some(t.border_subtle))
        .table_rules(t.border_subtle)
        .table_header_fill(if t.dark {
            Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x0A)
        } else {
            Color::srgba_u8(0x11, 0x18, 0x27, 0x08)
        })
        .table_header_text(t.text)
        .table_row_hover(Some(t.bg_hover.alpha(0.55)))
        .table_min_column(164.0)
        .table_scroll_bar(t.text_muted, t.text_secondary)
        .code_scroll_bar(rune_kit::ScrollBarStyle::neutral(t.dark))
        .table_cell_padding(12.0, 8.0)
}

/// Human-friendly Chinese label for note style stable IDs.
pub fn note_style_label(id: &str) -> &str {
    match id {
        "minimal" | "concise" => "精简",
        "detailed" => "详细",
        "tutorial" => "教程",
        "academic" => "学术",
        "xiaohongshu" => "小红书",
        "life_journal" | "lifestyle" => "生活向",
        "task_oriented" | "task-oriented" | "actionable" => "任务导向",
        "business" => "商业风格",
        "meeting_minutes" | "meeting-minutes" | "meeting" => "会议纪要",
        other => other,
    }
}

/// Human-friendly label for AI provider protocol kinds (no Debug enum names).
pub fn protocol_label(p: vedionotes_core::provider_catalog::SummaryProtocolKind) -> &'static str {
    use vedionotes_core::provider_catalog::SummaryProtocolKind as K;
    match p {
        K::OpenAiCompatible => "OpenAI 兼容协议",
        K::OpenAiResponses => "OpenAI Responses",
        K::Anthropic => "Anthropic Messages",
        K::Google => "Google Gemini",
    }
}

/// Human-friendly Chinese label for artifact download states.
pub fn artifact_state_label(s: vedionotes_core::artifact_download::ArtifactState) -> &'static str {
    use vedionotes_core::artifact_download::ArtifactState as A;
    match s {
        A::Missing => "未安装",
        A::Partial => "下载未完成",
        A::Ready => "已就绪",
        A::Failed => "下载失败",
        A::Corrupt => "校验失败",
    }
}

/// Human-friendly Chinese label for local Whisper model states.
pub fn local_model_state_label(s: vedionotes_core::local_models::LocalModelState) -> &'static str {
    use vedionotes_core::local_models::LocalModelState as M;
    match s {
        M::NotDownloaded => "未下载",
        M::Downloading => "下载中",
        M::Ready => "已就绪",
        M::Corrupt => "文件损坏",
        M::Failed => "下载失败",
    }
}

/// Non-overshooting EaseOut curve whose mid-flight reversals scale duration
/// proportionally with zero backward dip or bounce (`Blend::Proportional`).
fn smooth_ease_out(duration_secs: f32, reduce_motion: bool) -> rune::Anim {
    if reduce_motion {
        rune::Anim::new(rune::Curve::Instant)
    } else {
        rune::Curve::tween_proportional(duration_secs, rune::Easing::EASE_OUT)
    }
}

/// Sidebar expand/collapse transition (~200 ms, zero overshoot).
pub fn sidebar_anim(reduce_motion: bool) -> rune::Anim {
    smooth_ease_out(0.20, reduce_motion)
}

/// Page switch transition (~160 ms, zero overshoot).
#[allow(dead_code)]
pub fn page_anim(reduce_motion: bool) -> rune::Anim {
    smooth_ease_out(0.16, reduce_motion)
}

/// Hover feedback transition (~120 ms, zero overshoot).
pub fn hover_anim(reduce_motion: bool) -> rune::Anim {
    smooth_ease_out(0.12, reduce_motion)
}

/// Modal / popover transition (~210 ms, zero overshoot).
#[allow(dead_code)]
pub fn modal_anim(reduce_motion: bool) -> rune::Anim {
    smooth_ease_out(0.21, reduce_motion)
}

pub fn press_anim(reduced: bool) -> rune::Anim { smooth_ease_out(0.085, reduced) }
pub fn release_anim(reduced: bool) -> rune::Anim { smooth_ease_out(0.16, reduced) }
pub fn segment_anim(reduced: bool) -> rune::Anim { smooth_ease_out(0.19, reduced) }
pub fn sidebar_width_anim(reduced: bool) -> rune::Anim { smooth_ease_out(0.245, reduced) }
pub fn switch_anim(reduced: bool) -> rune::Anim { smooth_ease_out(0.12, reduced) }
fn knob_anim(reduced: bool) -> rune::Anim {
    if reduced { rune::Anim::INSTANT }
    else { rune::Anim::new(rune::Curve::Spring(rune::Spring::new(0.205, 0.12))) }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    // Rune stores linear RGB but composites ordinary surfaces in sRGB.
    fn over(fg: Color, bg: Color) -> Color {
        let [r, g, b, a] = fg.premul_srgb(1.0);
        let [x, y, z, _] = bg.premul_srgb(1.0);
        let channel = |c: f32, base: f32| ((c + base * (1.0 - a)) * 255.0).round() as u8;
        Color::srgb_u8(channel(r, x), channel(g, y), channel(b, z))
    }

    fn contrast(fg: Color, bg: Color) -> f32 {
        let l = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b + 0.05;
        l(fg).max(l(bg)) / l(fg).min(l(bg))
    }

    #[test]
    fn primary_press_is_immediate_and_follows_motion_preference() {
        for reduce_motion in [false, true] {
            let t = Tokens { reduce_motion, ..Tokens::resolve(true, 1.0, DensityMode::Compact) };
            let btn = action_btn(t, "test", "提交", true, false, |_: &mut (), _| {});
            let (down, up) = btn.press_motion_curves().unwrap();
            assert!(down.curve.is_instant());
            assert_eq!(up.curve.is_instant(), reduce_motion);
        }
    }

    #[test]
    fn controls_and_semantic_text_are_legible() {
        for dark in [true, false] {
            let t = Tokens::resolve(dark, 1.0, DensityMode::Comfortable);
            for fill in [t.accent_fill(), t.accent_hover, t.accent_pressed] {
                assert!(contrast(t.text_on_accent, fill) >= 4.5);
            }
            for base in [t.bg, t.bg_reader, over(t.bg_card, t.bg), over(t.bg_sidebar, t.bg)] {
                assert!(contrast(t.text_muted, base) >= 4.5);
                assert!(contrast(t.border_focus, base) >= 3.0);
                for (fg, fill) in [
                    (t.accent_text, t.accent_soft),
                    (t.warn, t.warn_soft),
                    (t.err, t.err_soft),
                    (t.ok, t.ok_soft),
                    (t.info, t.info_soft),
                ] {
                    let ratio = contrast(fg, over(fill, base));
                    assert!(ratio >= 4.5, "dark={dark} {fg:?} ratio={ratio}");
                }
            }
        }
    }
}
