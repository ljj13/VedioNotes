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
        && device != DeviceType::Cpu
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
        Self::resolve(
            s.nav.glass_quality,
            s.nav.reduce_transparency || cx.system_reduced_transparency(),
            cx.system_increased_contrast(),
            hardware,
            fast,
        )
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
