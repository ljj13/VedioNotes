use super::GlassQuality;
use crate::state::AppState;
use rune::Cx;
use rune_gpu::{Backend, DeviceType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Opaque,
    Off,
    Fallback,
    Blur,
    Balanced,
    High,
}

pub fn native(backend: Backend, device: DeviceType) -> bool {
    matches!(backend, Backend::Metal | Backend::Vulkan | Backend::Dx12)
        && matches!(device, DeviceType::DiscreteGpu | DeviceType::IntegratedGpu)
}

impl Mode {
    pub fn for_window(s: &AppState, cx: &Cx<AppState>) -> Self {
        let adapter = cx.gpu_adapter_info();
        // CPU-first startup and headless tools may have no adapter yet.
        // Do not present an optimistic quality label before the tier is known.
        let hardware = cx.renderer_kind().is_gpu()
            && cx.blur_allowed()
            && (adapter.is_some() || cx.render_tier().is_some())
            && !cx.render_tier().is_some_and(|tier| tier.is_software())
            && adapter.is_none_or(|a| native(a.backend, a.device_type));
        let fast = adapter.is_some_and(|a| {
            a.device_type == DeviceType::DiscreteGpu || a.backend == Backend::Metal
        });
        let plan = Self::resolve(
            s.nav.glass_quality,
            s.nav.reduce_transparency || cx.system_reduced_transparency(),
            cx.system_increased_contrast(),
            hardware,
            fast,
        );
        match (s.nav.glass_quality, plan, s.glass_feedback.ceiling) {
            (GlassQuality::Auto, Self::High | Self::Balanced, Some(limit)) => limit,
            _ => plan,
        }
    }

    pub fn resolve(
        q: GlassQuality,
        reduced: bool,
        contrast: bool,
        hardware: bool,
        fast: bool,
    ) -> Self {
        match q {
            _ if reduced || contrast => Self::Opaque,
            GlassQuality::Disabled => Self::Off,
            _ if !hardware => Self::Fallback,
            GlassQuality::Low => Self::Blur,
            GlassQuality::Auto if !fast => Self::Balanced,
            GlassQuality::Balanced => Self::Balanced,
            _ => Self::High,
        }
    }

    pub fn active(self) -> bool {
        matches!(self, Self::High | Self::Balanced | Self::Blur)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Opaque => "当前使用不透明表面，优先保证可读性",
            Self::Off => "已关闭背景采样与折射",
            Self::Fallback => "当前渲染后端使用基础外观",
            Self::Blur => "低功耗 · 仅模糊主要浮层与工具栏",
            Self::Balanced => "均衡 · 实时模糊与折射，关闭色散",
            Self::High => "高质量 · 实时模糊、折射与轻微色散",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    Lens(Mode),
    NativeBlur,
    Basic,
    Cpu,
    Failed(&'static str),
}

#[derive(Default)]
pub struct Feedback {
    pub last: Option<Draw>,
    pub ceiling: Option<Mode>,
}

impl Feedback {
    pub fn publish(&mut self, draw: Draw, ceiling: Option<Mode>, visible: bool) -> bool {
        let repaint = self.ceiling != ceiling || (visible && self.last != Some(draw));
        self.last = Some(draw);
        self.ceiling = ceiling;
        repaint
    }
}

// Keep the monitor clock separate from Frame::dt. Inferring Hz from slow
// frames would make a sustained stall look like the display's native cadence.
#[derive(Clone, Copy, Default)]
pub(super) struct Timing {
    pub refresh_hz: Option<f64>,
    pub gpu_us: Option<u32>,
}

impl Timing {
    fn late(self, dt: f64) -> bool {
        // Without a monitor report, allow a normal 30 Hz cadence. A completed
        // GPU pass has no vsync wait, so compare it directly to the budget.
        let hz = self.refresh_hz.filter(|hz| hz.is_finite() && *hz > 0.).unwrap_or(30.);
        let budget = 1. / hz;
        let gpu = self.gpu_us.filter(|&us| us > 0);
        dt > (1.5 * budget).max(0.050)
            || gpu.map_or(dt > 1.25 * budget, |us| f64::from(us) * 1e-6 > budget)
    }
}

// Require two overloaded or five healthy 30-frame windows.
#[derive(Default)]
pub(super) struct Pace {
    pub ceiling: Option<Mode>,
    count: u8,
    late: u8,
    streak: i8,
}

impl Pace {
    pub fn sample(&mut self, dt: f64, auto: bool, draw: Draw, timing: Timing) {
        if !auto {
            *self = Self::default();
            return;
        }
        // A pause between interactions breaks a streak. Keep even very slow
        // interactive frames (e.g. 80–500 ms) in the window.
        if !matches!(draw, Draw::Lens(_) | Draw::NativeBlur) || !(0.002..1.).contains(&dt) {
            self.count = 0;
            self.late = 0;
            self.streak = 0;
            return;
        }
        self.late += u8::from(timing.late(dt));
        self.count += 1;
        if self.count < 30 { return; }
        self.streak = match self.late {
            9.. => self.streak.max(0) + 1,
            0..=1 => self.streak.min(0) - 1,
            _ => 0,
        };
        self.count = 0;
        self.late = 0;
        if self.streak >= 2 {
            self.ceiling = Some(if draw == Draw::Lens(Mode::High) { Mode::Balanced } else { Mode::Blur });
            self.streak = 0;
        } else if self.streak <= -5 {
            self.ceiling = match self.ceiling {
                Some(Mode::Blur) => Some(Mode::Balanced),
                _ => None,
            };
            self.streak = 0;
        }
    }
}

pub fn status(s: &AppState, cx: &Cx<AppState>, plan: Mode) -> String {
    use GlassQuality::*;
    let choice = match s.nav.glass_quality {
        Auto => "自动", High => "高质量", Balanced => "均衡", Low => "低功耗", Disabled => "关闭",
    };
    let adapter = cx.gpu_adapter_info();
    let software = cx.render_tier().is_some_and(|t| t.is_software())
        || adapter.is_some_and(|a| rune_gpu::fallback::is_software_adapter(a));
    let backend = if !cx.renderer_kind().is_gpu() {
        "CPU 软件渲染".to_owned()
    } else {
        let name = adapter.map_or("后端待确认", |a| a.backend.to_str());
        let tier = if software { "软件渲染" }
            else if adapter.is_some_and(|a| native(a.backend, a.device_type)) { "硬件 GPU" }
            else { "设备待确认" };
        format!("{name} · {tier}")
    };
    let (actual, reason) = match plan {
        Mode::Opaque if cx.system_increased_contrast() => ("实色", "系统高对比度"),
        Mode::Opaque if cx.system_reduced_transparency() => ("实色", "系统减少透明度"),
        Mode::Opaque => ("实色", "已减少透明度"),
        Mode::Off => ("关闭", "手动关闭"),
        Mode::Fallback if software || !cx.renderer_kind().is_gpu() => ("基础外观", "软件渲染"),
        Mode::Fallback if !cx.blur_allowed() => ("基础外观", "系统或渲染策略禁用模糊"),
        Mode::Fallback => ("基础外观", "设备未就绪或后端不支持"),
        _ => match s.glass_feedback.last {
            Some(Draw::Failed(reason)) => ("基础外观", reason),
            Some(Draw::Lens(Mode::High)) => ("高质量折射", ""),
            Some(Draw::Lens(Mode::Balanced)) => ("均衡折射", ""),
            Some(Draw::NativeBlur) => ("低功耗 · 原生模糊", ""),
            Some(Draw::Basic) => ("基础外观", "未检测到采样图层"),
            Some(Draw::Cpu) => ("基础外观", "上一帧由 CPU 绘制"),
            _ => ("等待绘制", ""),
        },
    };
    let reason = if reason.is_empty() && s.nav.glass_quality == Auto && s.glass_feedback.ceiling.is_some() {
        "根据连续帧渲染负载自动调整"
    } else { reason };
    let detail = if reason.is_empty() { String::new() } else { format!("  ·  原因 {reason}") };
    format!("选择 {choice}    实际 {actual}    后端 {backend}{detail}")
}
