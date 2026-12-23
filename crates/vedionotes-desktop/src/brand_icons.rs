//! Offline-bundled AI brand & model-family vector icon system based on `lobehub/lobe-icons` (MIT).
//!
//! Uses Rune's native [`Icon::svg`] rendering: zero React, zero WebView, zero runtime network access,
//! and zero hardcoded model catalog. Provider icons and model-family icons are resolved independently
//! so aggregators (OpenRouter, SiliconFlow, 阿里云百炼, etc.) show the provider logo in the sidebar
//! while each model row shows its actual model-family logo.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use rune::{Color, El, Icon, OwnedIcon, el, icon};

use crate::icons;
use crate::theme::Tokens;

macro_rules! lobe_svg {
    ($name:ident, $id:expr, $file:expr) => {
        pub static $name: Icon = Icon::svg(
            $id,
            include_str!(concat!("../assets/brand-icons/", $file)),
        );
    };
}

// Color icons (multi-color brand marks — vivid in both light and dark themes)
lobe_svg!(CLAUDE_COLOR, "lobe-claude-color", "claude-color.svg");
lobe_svg!(GEMINI_COLOR, "lobe-gemini-color", "gemini-color.svg");
lobe_svg!(GOOGLE_COLOR, "lobe-google-color", "google-color.svg");
lobe_svg!(DEEPSEEK_COLOR, "lobe-deepseek-color", "deepseek-color.svg");
lobe_svg!(SILICONCLOUD_COLOR, "lobe-siliconcloud-color", "siliconcloud-color.svg");
lobe_svg!(BAILIAN_COLOR, "lobe-bailian-color", "bailian-color.svg");
lobe_svg!(QWEN_COLOR, "lobe-qwen-color", "qwen-color.svg");
lobe_svg!(ZHIPU_COLOR, "lobe-zhipu-color", "zhipu-color.svg");
lobe_svg!(DOUBAO_COLOR, "lobe-doubao-color", "doubao-color.svg");
lobe_svg!(VOLCENGINE_COLOR, "lobe-volcengine-color", "volcengine-color.svg");
lobe_svg!(META_COLOR, "lobe-meta-color", "meta-color.svg");
lobe_svg!(MISTRAL_COLOR, "lobe-mistral-color", "mistral-color.svg");
lobe_svg!(TENCENT_COLOR, "lobe-tencent-color", "tencent-color.svg");
lobe_svg!(NVIDIA_COLOR, "lobe-nvidia-color", "nvidia-color.svg");
lobe_svg!(HUGGINGFACE_COLOR, "lobe-huggingface-color", "huggingface-color.svg");

// Monochrome icons (`fill="currentColor"` — automatically adapt to light/dark theme foreground)
lobe_svg!(OPENAI, "lobe-openai", "openai.svg");
lobe_svg!(ANTHROPIC, "lobe-anthropic", "anthropic.svg");
lobe_svg!(XIAOMIMIMO, "lobe-xiaomimimo", "xiaomimimo.svg");
lobe_svg!(OPENROUTER, "lobe-openrouter", "openrouter.svg");
lobe_svg!(MOONSHOT, "lobe-moonshot", "moonshot.svg");
lobe_svg!(KIMI, "lobe-kimi", "kimi.svg");
lobe_svg!(GROQ, "lobe-groq", "groq.svg");
lobe_svg!(OLLAMA, "lobe-ollama", "ollama.svg");
lobe_svg!(LMSTUDIO, "lobe-lmstudio", "lmstudio.svg");
lobe_svg!(BAAI, "lobe-baai", "baai.svg");
// Component logos (Devicon Python MIT, Simple Icons FFmpeg CC0)
lobe_svg!(PYTHON_COLOR, "comp-python-color", "python-color.svg");
lobe_svg!(FFMPEG, "comp-ffmpeg", "ffmpeg.svg");

/// Resolved brand icon descriptor (either full-color SVG or theme-tinted monochrome SVG).
#[derive(Debug, Clone, Copy)]
pub struct BrandIconSpec {
    pub icon: &'static Icon,
    pub is_color: bool,
}

impl BrandIconSpec {
    const fn color(icon: &'static Icon) -> Self {
        Self { icon, is_color: true }
    }

    const fn mono(icon: &'static Icon) -> Self {
        Self { icon, is_color: false }
    }
}

/// Built-in custom icon keys selectable by users for custom providers.
#[allow(dead_code)]
pub const CUSTOM_ICON_KEYS: &[(&str, &str)] = &[
    ("openai", "OpenAI"),
    ("anthropic", "Anthropic"),
    ("claude", "Claude"),
    ("gemini", "Gemini"),
    ("google", "Google"),
    ("deepseek", "DeepSeek"),
    ("xiaomimimo", "MiMo"),
    ("siliconcloud", "SiliconFlow"),
    ("openrouter", "OpenRouter"),
    ("bailian", "阿里云百炼"),
    ("qwen", "通义千问"),
    ("zhipu", "智谱 GLM"),
    ("moonshot", "Moonshot"),
    ("kimi", "Kimi"),
    ("doubao", "豆包"),
    ("volcengine", "火山方舟"),
    ("groq", "Groq"),
    ("ollama", "Ollama"),
    ("lmstudio", "LM Studio"),
    ("meta", "Meta"),
    ("mistral", "Mistral"),
    ("baai", "BAAI"),
    ("tencent", "腾讯"),
    ("nvidia", "NVIDIA"),
    ("huggingface", "Hugging Face"),
];

/// Look up a built-in icon by key.
pub fn icon_by_key(key: &str) -> Option<BrandIconSpec> {
    match key.trim().to_ascii_lowercase().as_str() {
        "openai" | "openai-responses" => Some(BrandIconSpec::mono(&OPENAI)),
        "anthropic" => Some(BrandIconSpec::mono(&ANTHROPIC)),
        "claude" => Some(BrandIconSpec::color(&CLAUDE_COLOR)),
        "gemini" => Some(BrandIconSpec::color(&GEMINI_COLOR)),
        "google" => Some(BrandIconSpec::color(&GOOGLE_COLOR)),
        "deepseek" => Some(BrandIconSpec::color(&DEEPSEEK_COLOR)),
        "xiaomi" | "xiaomimimo" | "mimo" => Some(BrandIconSpec::mono(&XIAOMIMIMO)),
        "siliconflow" | "siliconcloud" => Some(BrandIconSpec::color(&SILICONCLOUD_COLOR)),
        "openrouter" => Some(BrandIconSpec::mono(&OPENROUTER)),
        "aliyun-bailian" | "bailian" | "dashscope" | "alibaba" => {
            Some(BrandIconSpec::color(&BAILIAN_COLOR))
        }
        "qwen" => Some(BrandIconSpec::color(&QWEN_COLOR)),
        "zhipu" | "glm" => Some(BrandIconSpec::color(&ZHIPU_COLOR)),
        "moonshot" => Some(BrandIconSpec::mono(&MOONSHOT)),
        "kimi" => Some(BrandIconSpec::mono(&KIMI)),
        "doubao" => Some(BrandIconSpec::color(&DOUBAO_COLOR)),
        "volcengine" | "ark" => Some(BrandIconSpec::color(&VOLCENGINE_COLOR)),
        "groq" => Some(BrandIconSpec::mono(&GROQ)),
        "ollama" => Some(BrandIconSpec::mono(&OLLAMA)),
        "lmstudio" => Some(BrandIconSpec::mono(&LMSTUDIO)),
        "meta" | "llama" => Some(BrandIconSpec::color(&META_COLOR)),
        "mistral" | "mixtral" => Some(BrandIconSpec::color(&MISTRAL_COLOR)),
        "baai" | "bge" => Some(BrandIconSpec::mono(&BAAI)),
        "tencent" | "hunyuan" => Some(BrandIconSpec::color(&TENCENT_COLOR)),
        "nvidia" | "nemotron" => Some(BrandIconSpec::color(&NVIDIA_COLOR)),
        "huggingface" | "hf" => Some(BrandIconSpec::color(&HUGGINGFACE_COLOR)),
        _ => None,
    }
}

/// Resolve the brand icon for a provider preset or custom provider.
pub fn provider_icon_spec(preset_id: &str, custom_icon: Option<&str>) -> BrandIconSpec {
    if let Some(ci) = custom_icon.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(spec) = icon_by_key(ci) {
            return spec;
        }
    }
    icon_by_key(preset_id).unwrap_or(BrandIconSpec::mono(&icons::SPARKLES))
}

/// Dynamically recognize a model's actual brand/family icon from its model ID.
/// Falls back to the provider icon ONLY if the model family is unrecognized,
/// and finally to a generic AI sparkles icon.
pub fn model_icon_spec(model_id: &str, provider_id: &str) -> BrandIconSpec {
    let lower = model_id.trim().to_ascii_lowercase();
    let from_model = if lower.contains("claude") {
        Some(BrandIconSpec::color(&CLAUDE_COLOR))
    } else if lower.contains("gemini") || lower.contains("gemma") || lower.contains("imagen") {
        Some(BrandIconSpec::color(&GEMINI_COLOR))
    } else if lower.contains("deepseek") {
        Some(BrandIconSpec::color(&DEEPSEEK_COLOR))
    } else if lower.contains("qwen") || lower.contains("qwq") || lower.contains("qvq") || lower.contains("wanx") {
        Some(BrandIconSpec::color(&QWEN_COLOR))
    } else if lower.contains("glm") || lower.contains("chatglm") || lower.contains("cogview") || lower.contains("zhipu") {
        Some(BrandIconSpec::color(&ZHIPU_COLOR))
    } else if lower.contains("kimi") {
        Some(BrandIconSpec::mono(&KIMI))
    } else if lower.contains("moonshot") {
        Some(BrandIconSpec::mono(&MOONSHOT))
    } else if lower.contains("doubao") || lower.contains("seedream") || lower.contains("seed-") {
        Some(BrandIconSpec::color(&DOUBAO_COLOR))
    } else if lower.contains("llama") || lower.contains("meta-") || lower.starts_with("meta/") {
        Some(BrandIconSpec::color(&META_COLOR))
    } else if lower.contains("mistral") || lower.contains("mixtral") || lower.contains("codestral") || lower.contains("pixtral") {
        Some(BrandIconSpec::color(&MISTRAL_COLOR))
    } else if lower.contains("mimo") {
        Some(BrandIconSpec::mono(&XIAOMIMIMO))
    } else if lower.contains("bge") || lower.contains("baai") {
        Some(BrandIconSpec::mono(&BAAI))
    } else if lower.contains("hunyuan") || lower.contains("tencent") {
        Some(BrandIconSpec::color(&TENCENT_COLOR))
    } else if lower.contains("nemotron") || lower.contains("nvidia") {
        Some(BrandIconSpec::color(&NVIDIA_COLOR))
    } else if lower.contains("gpt")
        || lower.contains("dall-e")
        || lower.contains("whisper")
        || lower.contains("tts-1")
        || lower.contains("text-embedding")
        || lower.starts_with("o1")
        || lower.starts_with("o3")
        || lower.starts_with("o4")
        || lower.starts_with("openai/")
    {
        Some(BrandIconSpec::mono(&OPENAI))
    } else if lower.contains("anthropic/") {
        Some(BrandIconSpec::mono(&ANTHROPIC))
    } else if lower.contains("huggingface") || lower.contains("hf-") {
        Some(BrandIconSpec::color(&HUGGINGFACE_COLOR))
    } else if lower.contains("sensevoice") || lower.contains("paraformer") {
        Some(BrandIconSpec::mono(&icons::SENSEVOICE_WAVE))
    } else {
        None
    };

    from_model.unwrap_or_else(|| {
        // Only fall back to provider icon if it isn't a multi-vendor aggregator.
        let pid = provider_id.trim().to_ascii_lowercase();
        if matches!(pid.as_str(), "openrouter" | "siliconflow" | "ollama" | "lmstudio")
            || pid.starts_with("custom-")
        {
            BrandIconSpec::mono(&icons::BOT)
        } else {
            provider_icon_spec(provider_id, None)
        }
    })
}

/// Icon for a transcription engine, local runtime tool, or online ASR provider.
/// Uses accurate component marks (Python, FFmpeg, yt-dlp, Whisper waveform, SenseVoice wave, NVIDIA CUDA, HTTP server).
pub fn engine_icon_spec(engine_id: &str) -> BrandIconSpec {
    match engine_id.trim().to_ascii_lowercase().as_str() {
        "python" | "openai_whisper_python" | "faster_whisper_python" => {
            BrandIconSpec::color(&PYTHON_COLOR)
        }
        "ffmpeg" => BrandIconSpec::mono(&FFMPEG),
        "yt-dlp" | "ytdlp" => BrandIconSpec::mono(&icons::YTDLP),
        "whisper_cpp" | "whisper-cpp" | "local-whisper" | "faster_whisper" | "faster-whisper"
        | "openai_whisper" | "openai-whisper" | "whisper" => {
            BrandIconSpec::mono(&icons::WHISPER_WAVE)
        }
        "sensevoice" | "sensevoice-cpu" | "sherpa-onnx" => {
            BrandIconSpec::mono(&icons::SENSEVOICE_WAVE)
        }
        "groq" | "groq-whisper" => BrandIconSpec::mono(&GROQ),
        "tencent" | "tencent-flash" => BrandIconSpec::color(&TENCENT_COLOR),
        "mimo" | "mimo-asr" | "xiaomi" => BrandIconSpec::mono(&XIAOMIMIMO),
        "cuda" => BrandIconSpec::color(&NVIDIA_COLOR),
        "http" | "local_http" | "ollama" => BrandIconSpec::mono(&icons::SERVER),
        "huggingface" | "hf" => BrandIconSpec::color(&HUGGINGFACE_COLOR),
        _ => BrandIconSpec::mono(&icons::MIC),
    }
}

/// Optional restricted custom SVG icon cache (for user-supplied inline SVG markup).
fn try_custom_svg(raw: &str) -> Option<OwnedIcon> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("<svg") {
        return None;
    }
    static CACHE: OnceLock<Mutex<HashMap<String, Option<OwnedIcon>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().ok()?;
    if let Some(existing) = guard.get(trimmed) {
        return existing.clone();
    }
    let parsed = Icon::from_restricted_svg("vn-custom-brand", trimmed).ok();
    guard.insert(trimmed.to_string(), parsed.clone());
    parsed
}

/// Render a bare brand icon at `size` pt. Color SVGs keep their brand palette;
/// monochrome SVGs automatically tint with `mono_color`.
pub fn render_spec(spec: BrandIconSpec, size: f32, mono_color: Color) -> El {
    if spec.is_color {
        icon(spec.icon, size)
    } else {
        icon(spec.icon, size).color(mono_color)
    }
}

/// Render a provider logo inside a subtle rounded tile (high contrast on light & dark themes).
pub fn provider_badge(
    t: Tokens,
    preset_id: &str,
    custom_icon: Option<&str>,
    box_size: f32,
    icon_size: f32,
) -> El {
    let inner = if let Some(ci) = custom_icon {
        if let Some(owned) = try_custom_svg(ci) {
            icon(owned, icon_size).color(t.text)
        } else {
            render_spec(provider_icon_spec(preset_id, Some(ci)), icon_size, t.text)
        }
    } else {
        render_spec(provider_icon_spec(preset_id, None), icon_size, t.text)
    };

    el().size(box_size, box_size)
        .shrink_by(0.0)
        .radius((box_size * 0.25).max(5.0))
        .fill(t.bg_elevated)
        .border(t.hair, t.border_subtle)
        .items_center()
        .justify_center()
        .child(inner)
}

/// Render a model-family logo (independent of the host aggregator provider).
pub fn model_badge(
    t: Tokens,
    model_id: &str,
    provider_id: &str,
    box_size: f32,
    icon_size: f32,
) -> El {
    let spec = model_icon_spec(model_id, provider_id);
    el().size(box_size, box_size)
        .shrink_by(0.0)
        .radius((box_size * 0.24).max(4.0))
        .fill(t.bg_elevated)
        .border(t.hair, t.border_subtle)
        .items_center()
        .justify_center()
        .child(render_spec(spec, icon_size, t.text))
}

/// Render a transcription engine logo tile.
pub fn engine_badge(t: Tokens, engine_id: &str, box_size: f32, icon_size: f32) -> El {
    let spec = engine_icon_spec(engine_id);
    el().size(box_size, box_size)
        .shrink_by(0.0)
        .radius((box_size * 0.25).max(5.0))
        .fill(t.bg_elevated)
        .border(t.hair, t.border_subtle)
        .items_center()
        .justify_center()
        .child(render_spec(spec, icon_size, t.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bundled_lobe_icons_have_valid_view_boxes() {
        let all: &[&Icon] = &[
            &CLAUDE_COLOR,
            &GEMINI_COLOR,
            &GOOGLE_COLOR,
            &DEEPSEEK_COLOR,
            &SILICONCLOUD_COLOR,
            &BAILIAN_COLOR,
            &QWEN_COLOR,
            &ZHIPU_COLOR,
            &DOUBAO_COLOR,
            &VOLCENGINE_COLOR,
            &META_COLOR,
            &MISTRAL_COLOR,
            &TENCENT_COLOR,
            &NVIDIA_COLOR,
            &HUGGINGFACE_COLOR,
            &OPENAI,
            &ANTHROPIC,
            &XIAOMIMIMO,
            &OPENROUTER,
            &MOONSHOT,
            &KIMI,
            &GROQ,
            &OLLAMA,
            &LMSTUDIO,
            &BAAI,
        ];
        for ic in all {
            assert_eq!(ic.view_box(), Some([0.0, 0.0, 24.0, 24.0]), "invalid viewBox for {}", ic.name);
        }
        assert_eq!(PYTHON_COLOR.view_box(), Some([0.0, 0.0, 128.0, 128.0]));
        assert_eq!(FFMPEG.view_box(), Some([0.0, 0.0, 24.0, 24.0]));
    }

    #[test]
    fn preset_and_model_icons_are_distinguished() {
        // Aggregator provider shows OpenRouter icon, while its hosted models show their own family icons.
        let prov = provider_icon_spec("openrouter", None);
        assert_eq!(prov.icon.name, "lobe-openrouter");

        assert_eq!(model_icon_spec("anthropic/claude-sonnet-4", "openrouter").icon.name, "lobe-claude-color");
        assert_eq!(model_icon_spec("deepseek/deepseek-r1", "openrouter").icon.name, "lobe-deepseek-color");
        assert_eq!(model_icon_spec("openai/gpt-4o-mini", "openrouter").icon.name, "lobe-openai");
        assert_eq!(model_icon_spec("google/gemini-2.5-pro", "openrouter").icon.name, "lobe-gemini-color");
        assert_eq!(model_icon_spec("qwen/qwen3-235b", "siliconflow").icon.name, "lobe-qwen-color");
        assert_eq!(model_icon_spec("BAAI/bge-m3", "siliconflow").icon.name, "lobe-baai");
        assert_eq!(model_icon_spec("mimo-v2.5-flash", "xiaomi").icon.name, "lobe-xiaomimimo");
        assert_eq!(model_icon_spec("whisper-large-v3-turbo", "groq").icon.name, "lobe-openai");
        // Unknown model on aggregator falls back to generic bot icon, not provider icon.
        assert_eq!(model_icon_spec("mystery-x-99", "openrouter").icon.name, "vn-bot");
        // Custom icon override works.
        assert_eq!(provider_icon_spec("custom-123", Some("nvidia")).icon.name, "lobe-nvidia-color");
    }

    #[test]
    fn transcription_engine_icons_resolve() {
        assert_eq!(engine_icon_spec("python").icon.name, "comp-python-color");
        assert_eq!(engine_icon_spec("ffmpeg").icon.name, "comp-ffmpeg");
        assert_eq!(engine_icon_spec("yt-dlp").icon.name, "vn-ytdlp");
        assert_eq!(engine_icon_spec("whisper_cpp").icon.name, "vn-whisper-wave");
        assert_eq!(engine_icon_spec("faster_whisper").icon.name, "vn-whisper-wave");
        assert_eq!(engine_icon_spec("sensevoice").icon.name, "vn-sensevoice-wave");
        assert_eq!(engine_icon_spec("cuda").icon.name, "lobe-nvidia-color");
        assert_eq!(engine_icon_spec("http").icon.name, "vn-server");
        assert_eq!(engine_icon_spec("groq").icon.name, "lobe-groq");
        assert_eq!(engine_icon_spec("tencent").icon.name, "lobe-tencent-color");
    }
}
