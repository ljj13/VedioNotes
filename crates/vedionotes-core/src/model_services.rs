//! Cherry Studio-style AI provider presets, capability classification,
//! persistent 24-hour model cache (credential-isolated without plaintext keys),
//! manual model overrides, and legacy profile compatibility migration.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::AppError;
use crate::profiles::{AppProfiles, SummaryProviderKind};
use crate::provider_catalog::SummaryProtocolKind;

/// Default model list cache TTL: 24 hours.
pub const MODEL_CACHE_TTL_SECS: u64 = 24 * 60 * 60;

/// Current epoch timestamp in seconds.
pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Lightweight provider preset (NO hardcoded model list or model count).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPreset {
    pub id: String,
    pub display_name: String,
    pub short_badge: String,
    pub description: String,
    pub protocol: SummaryProtocolKind,
    pub default_base_url: String,
    #[serde(default = "default_true")]
    pub supports_model_discovery: bool,
    #[serde(default = "default_true")]
    pub requires_api_key: bool,
    #[serde(default)]
    pub documentation_url: Option<String>,
    #[serde(default)]
    pub is_custom: bool,
}

fn default_true() -> bool {
    true
}

/// Minimal built-in provider presets (protocol + endpoint metadata only — NO model lists).
pub fn builtin_provider_presets() -> Vec<ProviderPreset> {
    vec![
        ProviderPreset {
            id: "openai".into(),
            display_name: "OpenAI".into(),
            short_badge: "OA".into(),
            description: "OpenAI 官方 Chat Completions 协议".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.openai.com/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://platform.openai.com/docs/models".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "openai-responses".into(),
            display_name: "OpenAI Responses".into(),
            short_badge: "OR".into(),
            description: "OpenAI Responses 新协议端点".into(),
            protocol: SummaryProtocolKind::OpenAiResponses,
            default_base_url: "https://api.openai.com/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://platform.openai.com/docs/api-reference/responses".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "anthropic".into(),
            display_name: "Anthropic".into(),
            short_badge: "CL".into(),
            description: "Claude Messages 原生协议".into(),
            protocol: SummaryProtocolKind::Anthropic,
            default_base_url: "https://api.anthropic.com/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://docs.anthropic.com/en/api/models-list".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "google".into(),
            display_name: "Google Gemini".into(),
            short_badge: "GM".into(),
            description: "Gemini generateContent 原生协议".into(),
            protocol: SummaryProtocolKind::Google,
            default_base_url: "https://generativelanguage.googleapis.com/v1beta".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://ai.google.dev/api/models".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "deepseek".into(),
            display_name: "DeepSeek".into(),
            short_badge: "DS".into(),
            description: "DeepSeek 官方兼容接口".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.deepseek.com/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://api-docs.deepseek.com/".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "xiaomi".into(),
            display_name: "Xiaomi MiMo".into(),
            short_badge: "XM".into(),
            description: "小米 MiMo 开放平台（自动过滤 TTS/ASR 模型）".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.xiaomimimo.com/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://platform.xiaomimimo.com/".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "siliconflow".into(),
            display_name: "SiliconFlow".into(),
            short_badge: "SF".into(),
            description: "硅基流动聚合服务（支持对话/向量/重排/语音）".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.siliconflow.cn/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://docs.siliconflow.cn/".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "openrouter".into(),
            display_name: "OpenRouter".into(),
            short_badge: "RT".into(),
            description: "OpenRouter 多模型聚合网关".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://openrouter.ai/api/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://openrouter.ai/docs".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "aliyun-bailian".into(),
            display_name: "阿里云百炼".into(),
            short_badge: "BL".into(),
            description: "通义千问 DashScope OpenAI 兼容端点".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://help.aliyun.com/zh/model-studio/".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "zhipu".into(),
            display_name: "智谱 GLM".into(),
            short_badge: "ZP".into(),
            description: "智谱开放平台 OpenAI 兼容接口".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://open.bigmodel.cn/api/paas/v4".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://open.bigmodel.cn/dev/api".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "moonshot".into(),
            display_name: "Moonshot Kimi".into(),
            short_badge: "KM".into(),
            description: "月之暗面 Kimi 开放平台".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.moonshot.cn/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://platform.moonshot.cn/docs".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "volcengine".into(),
            display_name: "火山方舟".into(),
            short_badge: "VF".into(),
            description: "豆包 / 火山引擎 Ark 兼容端点".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://ark.cn-beijing.volces.com/api/v3".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://www.volcengine.com/docs/82379".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "groq".into(),
            display_name: "Groq".into(),
            short_badge: "GQ".into(),
            description: "Groq 高速推理 API".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "https://api.groq.com/openai/v1".into(),
            supports_model_discovery: true,
            requires_api_key: true,
            documentation_url: Some("https://console.groq.com/docs".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "ollama".into(),
            display_name: "Ollama (本地)".into(),
            short_badge: "OL".into(),
            description: "本地 Ollama 服务（OpenAI 兼容，默认免 Key）".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:11434/v1".into(),
            supports_model_discovery: true,
            requires_api_key: false,
            documentation_url: Some("https://ollama.com/".into()),
            is_custom: false,
        },
        ProviderPreset {
            id: "lmstudio".into(),
            display_name: "LM Studio (本地)".into(),
            short_badge: "LM".into(),
            description: "本地 LM Studio 服务（默认免 Key）".into(),
            protocol: SummaryProtocolKind::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:1234/v1".into(),
            supports_model_discovery: true,
            requires_api_key: false,
            documentation_url: Some("https://lmstudio.ai/".into()),
            is_custom: false,
        },
    ]
}

/// Map a `SummaryProtocolKind` to `SummaryProviderKind` for profile persistence.
pub fn protocol_to_summary_provider(protocol: SummaryProtocolKind, preset_id: &str) -> SummaryProviderKind {
    match (preset_id, protocol) {
        ("deepseek", SummaryProtocolKind::OpenAiCompatible) => SummaryProviderKind::DeepSeek,
        ("xiaomi", SummaryProtocolKind::OpenAiCompatible) => SummaryProviderKind::Mimo,
        (_, SummaryProtocolKind::OpenAiResponses) => SummaryProviderKind::OpenAiResponses,
        (_, SummaryProtocolKind::Anthropic) => SummaryProviderKind::Anthropic,
        (_, SummaryProtocolKind::Google) => SummaryProviderKind::Google,
        _ => SummaryProviderKind::OpenAiCompatible,
    }
}

/// Map a `SummaryProviderKind` back to its wire protocol.
pub fn summary_provider_to_protocol(provider: &SummaryProviderKind) -> SummaryProtocolKind {
    match provider {
        SummaryProviderKind::DeepSeek
        | SummaryProviderKind::Mimo
        | SummaryProviderKind::OpenAiCompatible => SummaryProtocolKind::OpenAiCompatible,
        SummaryProviderKind::OpenAiResponses => SummaryProtocolKind::OpenAiResponses,
        SummaryProviderKind::Anthropic => SummaryProtocolKind::Anthropic,
        SummaryProviderKind::Google => SummaryProtocolKind::Google,
    }
}

/// Model capability categories used for filtering & compatibility guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    Chat,
    Multimodal,
    Embedding,
    Rerank,
    Tts,
    Asr,
    ImageGen,
    #[default]
    Unknown,
}

impl ModelCapability {
    pub const ALL: [Self; 8] = [
        Self::Chat,
        Self::Multimodal,
        Self::Embedding,
        Self::Rerank,
        Self::Tts,
        Self::Asr,
        Self::ImageGen,
        Self::Unknown,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Chat => "文本对话",
            Self::Multimodal => "多模态",
            Self::Embedding => "Embedding",
            Self::Rerank => "Rerank",
            Self::Tts => "TTS 语音合成",
            Self::Asr => "ASR 语音识别",
            Self::ImageGen => "图像生成",
            Self::Unknown => "未知",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Chat => "对话",
            Self::Multimodal => "多模态",
            Self::Embedding => "向量",
            Self::Rerank => "重排",
            Self::Tts => "TTS",
            Self::Asr => "ASR",
            Self::ImageGen => "图像",
            Self::Unknown => "未知",
        }
    }

    /// True if this model can safely be used for text summarization / note QA.
    pub fn is_summary_compatible(self) -> bool {
        matches!(self, Self::Chat | Self::Multimodal | Self::Unknown)
    }

    /// Cycle to the next capability when the user clicks the badge to override.
    pub fn next_manual(self) -> Self {
        match self {
            Self::Unknown => Self::Chat,
            Self::Chat => Self::Multimodal,
            Self::Multimodal => Self::Embedding,
            Self::Embedding => Self::Rerank,
            Self::Rerank => Self::Tts,
            Self::Tts => Self::Asr,
            Self::Asr => Self::ImageGen,
            Self::ImageGen => Self::Unknown,
        }
    }
}

/// Source origin of a model row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    #[default]
    Remote,
    Manual,
}

/// One model entry returned by provider discovery or added manually by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredModel {
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub capability: ModelCapability,
    #[serde(default)]
    pub capability_override: Option<ModelCapability>,
    #[serde(default)]
    pub source: ModelSource,
    #[serde(default)]
    pub context_length: Option<u64>,
}

impl DiscoveredModel {
    pub fn effective_capability(&self) -> ModelCapability {
        self.capability_override.unwrap_or(self.capability)
    }

    pub fn is_summary_compatible(&self) -> bool {
        self.effective_capability().is_summary_compatible()
    }
}

/// Classify a model from provider-supplied metadata first, then safe ID heuristics.
/// Explicitly rejects `mimo-v2-tts` and other TTS/ASR/Embedding/Rerank/Image models
/// from being classified as chat/summary models.
pub fn classify_model(id: &str, raw_meta: Option<&serde_json::Value>) -> ModelCapability {
    if let Some(meta) = raw_meta {
        // Google Gemini `supportedGenerationMethods`
        if let Some(methods) = meta.get("supportedGenerationMethods").and_then(|v| v.as_array()) {
            let names: Vec<&str> = methods.iter().filter_map(|v| v.as_str()).collect();
            if names.iter().any(|m| *m == "embedContent" || *m == "batchEmbedContents")
                && !names.iter().any(|m| *m == "generateContent")
            {
                return ModelCapability::Embedding;
            }
            if names.iter().any(|m| *m == "predict")
                && !names.iter().any(|m| *m == "generateContent")
            {
                return ModelCapability::ImageGen;
            }
        }

        // SiliconFlow / OpenAI-like `type` / `sub_type`
        for field in ["type", "sub_type", "task"] {
            if let Some(kind) = meta.get(field).and_then(|v| v.as_str()) {
                let k = kind.to_ascii_lowercase();
                if k.contains("tts") || k.contains("speech") || k.contains("text-to-speech") {
                    return ModelCapability::Tts;
                }
                if k.contains("asr") || k.contains("stt") || k.contains("transcription") {
                    return ModelCapability::Asr;
                }
                if k.contains("embed") {
                    return ModelCapability::Embedding;
                }
                if k.contains("rerank") {
                    return ModelCapability::Rerank;
                }
                if k.contains("image") || k.contains("text-to-image") {
                    return ModelCapability::ImageGen;
                }
            }
        }

        // OpenRouter `architecture.modality`
        if let Some(mod_str) = meta
            .get("architecture")
            .and_then(|a| a.get("modality"))
            .and_then(|v| v.as_str())
        {
            let m = mod_str.to_ascii_lowercase();
            if m.contains("->image") {
                return ModelCapability::ImageGen;
            }
            if m.contains("->audio") && !m.contains("->text") {
                return ModelCapability::Tts;
            }
            if m.contains("image") && m.contains("->text") {
                return ModelCapability::Multimodal;
            }
            if m == "text->text" {
                return ModelCapability::Chat;
            }
        }
    }

    let lower = id.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return ModelCapability::Unknown;
    }

    // Specialized non-chat modalities MUST be checked first (catches `mimo-v2-tts`, etc.).
    let has_token = |pat: &str| {
        lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == pat)
    };
    if has_token("tts")
        || lower.contains("-tts")
        || lower.contains("_tts")
        || lower.contains("text-to-speech")
        || lower.contains("kokoro")
        || lower.contains("cosyvoice")
        || lower.contains("fish-speech")
        || lower.contains("indextts")
        || has_token("speech")
    {
        return ModelCapability::Tts;
    }
    if has_token("asr")
        || has_token("stt")
        || lower.contains("-asr")
        || lower.contains("_asr")
        || lower.contains("whisper")
        || lower.contains("sensevoice")
        || lower.contains("paraformer")
        || lower.contains("transcribe")
    {
        return ModelCapability::Asr;
    }
    if lower.contains("rerank") || lower.contains("bge-reranker") {
        return ModelCapability::Rerank;
    }
    if lower.contains("embedding")
        || lower.contains("text-embed")
        || lower.contains("bge-m3")
        || lower.contains("bge-large")
        || lower.contains("bge-base")
        || lower.contains("bge-small")
        || lower.contains("embed-v")
    {
        return ModelCapability::Embedding;
    }
    if lower.contains("dall-e")
        || lower.contains("imagen")
        || lower.contains("midjourney")
        || lower.contains("stable-diffusion")
        || lower.contains("sdxl")
        || lower.contains("kolors")
        || has_token("flux")
        || lower.contains("-image")
        || lower.contains("image-gen")
        || lower.contains("wanx")
        || lower.contains("seedream")
    {
        return ModelCapability::ImageGen;
    }

    // Multimodal hints
    if lower.contains("-vl")
        || lower.contains("vision")
        || lower.contains("gpt-4o")
        || lower.contains("gpt-4.1")
        || lower.contains("gemini")
        || lower.contains("claude-3")
        || lower.contains("claude-4")
        || lower.contains("claude-sonnet")
        || lower.contains("claude-opus")
        || lower.contains("claude-haiku")
    {
        return ModelCapability::Multimodal;
    }

    // Well-known text/chat model families
    if lower.contains("deepseek")
        || lower.contains("gpt-")
        || lower.contains("qwen")
        || lower.contains("glm")
        || lower.contains("kimi")
        || lower.contains("moonshot")
        || lower.contains("doubao")
        || lower.contains("llama")
        || lower.contains("mistral")
        || lower.contains("mixtral")
        || lower.contains("yi-")
        || lower.contains("baichuan")
        || lower.contains("ernie")
        || lower.contains("hunyuan")
        || lower.contains("mimo")
        || lower.starts_with("o1")
        || lower.starts_with("o3")
        || lower.starts_with("o4")
    {
        return ModelCapability::Chat;
    }

    ModelCapability::Unknown
}

/// Strictly pick the best default summary-compatible model from a discovered list.
/// Prefers `Chat`, then `Multimodal`, then `Unknown` — NEVER picks TTS/ASR/Embedding/Rerank/ImageGen.
pub fn pick_default_summary_model(models: &[DiscoveredModel]) -> Option<&DiscoveredModel> {
    models
        .iter()
        .find(|m| m.effective_capability() == ModelCapability::Chat)
        .or_else(|| {
            models
                .iter()
                .find(|m| m.effective_capability() == ModelCapability::Multimodal)
        })
        .or_else(|| {
            models
                .iter()
                .find(|m| m.effective_capability() == ModelCapability::Unknown)
        })
}

/// Normalize a base URL consistently for cache isolation keys.
pub fn normalize_base_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

/// Compute a non-reversible SHA-256 fingerprint of an API key (never exposes plaintext).
pub fn credential_fingerprint(api_key: &str) -> String {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return "none".into();
    }
    let digest = Sha256::digest(trimmed.as_bytes());
    hex_lower(&digest[..16])
}

/// Build an isolated cache key scoped by provider ID, protocol, normalized base URL,
/// and non-reversible credential fingerprint.
pub fn cache_key(
    provider_id: &str,
    protocol: SummaryProtocolKind,
    base_url: &str,
    api_key: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider_id.trim().as_bytes());
    hasher.update([0u8]);
    hasher.update(format!("{protocol:?}").as_bytes());
    hasher.update([0u8]);
    hasher.update(normalize_base_url(base_url).as_bytes());
    hasher.update([0u8]);
    hasher.update(credential_fingerprint(api_key).as_bytes());
    hex_lower(&hasher.finalize()[..16])
}

/// Key for manual models & manual capability overrides (survives credential rotation & refresh).
pub fn manual_scope_key(provider_id: &str, base_url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider_id.trim().as_bytes());
    hasher.update([0u8]);
    hasher.update(normalize_base_url(base_url).as_bytes());
    hex_lower(&hasher.finalize()[..12])
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// One cached discovery snapshot for a specific `(provider, protocol, base_url, cred_fp)`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModelCacheEntry {
    pub models: Vec<DiscoveredModel>,
    pub fetched_at_epoch_secs: u64,
    #[serde(default)]
    pub last_attempt_epoch_secs: u64,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub unsupported: bool,
}

impl ModelCacheEntry {
    pub fn is_expired(&self, now_secs: u64, ttl_secs: u64) -> bool {
        if self.fetched_at_epoch_secs == 0 {
            return true;
        }
        now_secs.saturating_sub(self.fetched_at_epoch_secs) >= ttl_secs
    }
}

/// Persistent model cache document (`<app_data_dir>/model_service_cache.json`).
/// Never stores plaintext API keys.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCacheStore {
    pub schema_version: u32,
    #[serde(default = "default_ttl")]
    pub ttl_secs: u64,
    #[serde(default)]
    pub entries: BTreeMap<String, ModelCacheEntry>,
    /// User-added manual model IDs keyed by `manual_scope_key(provider_id, base_url)`.
    #[serde(default)]
    pub manual_models: BTreeMap<String, Vec<DiscoveredModel>>,
    /// User capability overrides keyed by `"{scope_key}:{model_id}"`.
    #[serde(default)]
    pub capability_overrides: BTreeMap<String, ModelCapability>,
}

fn default_ttl() -> u64 {
    MODEL_CACHE_TTL_SECS
}

impl Default for ModelCacheStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            ttl_secs: MODEL_CACHE_TTL_SECS,
            entries: BTreeMap::new(),
            manual_models: BTreeMap::new(),
            capability_overrides: BTreeMap::new(),
        }
    }
}

impl ModelCacheStore {
    pub fn path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("model_service_cache.json")
    }

    pub fn load(app_data_dir: &Path) -> Self {
        let p = Self::path(app_data_dir);
        let Ok(bytes) = std::fs::read(&p) else {
            return Self::default();
        };
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|s| s.schema_version == 1)
            .unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), AppError> {
        write_json_atomic(&Self::path(app_data_dir), self, "model_cache_io_error")
    }

    /// Record a successful remote refresh while preserving manual models and overrides.
    pub fn put_success(
        &mut self,
        key: String,
        scope_key: &str,
        mut remote_models: Vec<DiscoveredModel>,
        now_secs: u64,
    ) {
        for m in &mut remote_models {
            m.source = ModelSource::Remote;
            let ov_key = format!("{scope_key}:{}", m.id);
            if let Some(ov) = self.capability_overrides.get(&ov_key).copied() {
                m.capability_override = Some(ov);
            }
        }
        self.entries.insert(
            key,
            ModelCacheEntry {
                models: remote_models,
                fetched_at_epoch_secs: now_secs,
                last_attempt_epoch_secs: now_secs,
                last_error: None,
                unsupported: false,
            },
        );
    }

    /// Mark an endpoint as not supporting model enumeration (404/405), preserving prior models if any.
    pub fn put_unsupported(&mut self, key: String, now_secs: u64) {
        let entry = self.entries.entry(key).or_default();
        entry.unsupported = true;
        entry.last_attempt_epoch_secs = now_secs;
        entry.last_error = Some("该服务商不支持自动枚举模型列表，请手动添加模型 ID。".into());
    }

    /// Record a fetch failure WITHOUT wiping previously cached models.
    pub fn put_failure(&mut self, key: String, err_msg: String, now_secs: u64) {
        let entry = self.entries.entry(key).or_default();
        entry.last_attempt_epoch_secs = now_secs;
        entry.last_error = Some(err_msg);
    }

    /// Add or update a manual model ID (never overwritten by remote refresh).
    pub fn add_manual_model(
        &mut self,
        scope_key: &str,
        model_id: String,
        capability: Option<ModelCapability>,
    ) -> DiscoveredModel {
        let id = model_id.trim().to_string();
        let detected = classify_model(&id, None);
        if let Some(cap) = capability {
            self.capability_overrides
                .insert(format!("{scope_key}:{id}"), cap);
        }
        let item = DiscoveredModel {
            id: id.clone(),
            display_name: None,
            capability: detected,
            capability_override: capability,
            source: ModelSource::Manual,
            context_length: None,
        };
        let list = self.manual_models.entry(scope_key.to_string()).or_default();
        if let Some(existing) = list.iter_mut().find(|m| m.id == id) {
            *existing = item.clone();
        } else {
            list.push(item.clone());
        }
        item
    }

    /// Remove a manual model entry.
    pub fn remove_manual_model(&mut self, scope_key: &str, model_id: &str) {
        if let Some(list) = self.manual_models.get_mut(scope_key) {
            list.retain(|m| m.id != model_id);
        }
        self.capability_overrides
            .remove(&format!("{scope_key}:{model_id}"));
    }

    /// Set or clear a manual capability override for any model.
    pub fn set_capability_override(
        &mut self,
        scope_key: &str,
        model_id: &str,
        cap: Option<ModelCapability>,
    ) {
        let ov_key = format!("{scope_key}:{model_id}");
        match cap {
            Some(c) => {
                self.capability_overrides.insert(ov_key, c);
            }
            None => {
                self.capability_overrides.remove(&ov_key);
            }
        }
        if let Some(list) = self.manual_models.get_mut(scope_key) {
            if let Some(m) = list.iter_mut().find(|m| m.id == model_id) {
                m.capability_override = cap;
            }
        }
    }

    /// Merge remote cached models + manual models with manual overrides applied.
    /// Manual entries are never dropped on refresh.
    pub fn merged_models(&self, key: &str, scope_key: &str) -> Vec<DiscoveredModel> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if let Some(list) = self.manual_models.get(scope_key) {
            for m in list {
                let mut item = m.clone();
                let ov_key = format!("{scope_key}:{}", item.id);
                if let Some(ov) = self.capability_overrides.get(&ov_key).copied() {
                    item.capability_override = Some(ov);
                }
                if seen.insert(item.id.clone()) {
                    out.push(item);
                }
            }
        }
        if let Some(entry) = self.entries.get(key) {
            for m in &entry.models {
                if seen.insert(m.id.clone()) {
                    let mut item = m.clone();
                    let ov_key = format!("{scope_key}:{}", item.id);
                    if let Some(ov) = self.capability_overrides.get(&ov_key).copied() {
                        item.capability_override = Some(ov);
                    }
                    out.push(item);
                }
            }
        }
        out
    }
}

/// Per-provider user preferences (favorite, enabled, custom base URL, selected model).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderServiceSetting {
    #[serde(default)]
    pub favorite: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub custom_base_url: Option<String>,
    #[serde(default)]
    pub selected_model: Option<String>,
    #[serde(default)]
    pub last_used_at: Option<u64>,
}

impl Default for ProviderServiceSetting {
    fn default() -> Self {
        Self {
            favorite: false,
            enabled: true,
            custom_base_url: None,
            selected_model: None,
            last_used_at: None,
        }
    }
}

/// Persistent provider service settings (`<app_data_dir>/provider_services.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderServicePrefs {
    pub schema_version: u32,
    #[serde(default)]
    pub settings: BTreeMap<String, ProviderServiceSetting>,
    #[serde(default)]
    pub custom_providers: Vec<ProviderPreset>,
}

impl Default for ProviderServicePrefs {
    fn default() -> Self {
        Self {
            schema_version: 1,
            settings: BTreeMap::new(),
            custom_providers: Vec::new(),
        }
    }
}

impl ProviderServicePrefs {
    pub fn path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("provider_services.json")
    }

    pub fn load(app_data_dir: &Path) -> Self {
        let p = Self::path(app_data_dir);
        let Ok(bytes) = std::fs::read(&p) else {
            return Self::default();
        };
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|s| s.schema_version == 1)
            .unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), AppError> {
        write_json_atomic(&Self::path(app_data_dir), self, "provider_services_io_error")
    }

    /// All visible providers = built-in presets + user-created custom providers.
    pub fn all_providers(&self) -> Vec<ProviderPreset> {
        let mut list = builtin_provider_presets();
        for cp in &self.custom_providers {
            if !list.iter().any(|p| p.id == cp.id) {
                list.push(cp.clone());
            }
        }
        list
    }

    /// Backward-compatibility migration: ensure every existing configured summary profile
    /// from v0.1.0/v0.1.1 surfaces automatically without requiring user reconfiguration.
    pub fn merge_legacy_profiles(&mut self, profiles: &AppProfiles) -> bool {
        let mut changed = false;
        let known_presets = builtin_provider_presets();
        for sp in &profiles.summary_profiles {
            if !sp.enabled && profiles.active_summary_profile_id.as_deref() != Some(sp.id.as_str())
            {
                continue;
            }
            let target_id = sp
                .catalog_provider_id
                .clone()
                .unwrap_or_else(|| match sp.provider {
                    SummaryProviderKind::DeepSeek => "deepseek".into(),
                    SummaryProviderKind::Mimo => "xiaomi".into(),
                    _ => sp.id.clone(),
                });
            let is_builtin = known_presets.iter().any(|p| p.id == target_id);
            if !is_builtin && !self.custom_providers.iter().any(|p| p.id == target_id) {
                let badge = sp
                    .name
                    .chars()
                    .take(2)
                    .collect::<String>()
                    .to_ascii_uppercase();
                self.custom_providers.push(ProviderPreset {
                    id: target_id.clone(),
                    display_name: sp.name.clone(),
                    short_badge: if badge.is_empty() { "AI".into() } else { badge },
                    description: "从旧版配置自动迁移的自定义服务商".into(),
                    protocol: summary_provider_to_protocol(&sp.provider),
                    default_base_url: sp.base_url.clone(),
                    supports_model_discovery: true,
                    requires_api_key: true,
                    documentation_url: None,
                    is_custom: true,
                });
                changed = true;
            }
            let entry = self.settings.entry(target_id.clone()).or_default();
            if entry.selected_model.is_none() && !sp.model.trim().is_empty() {
                entry.selected_model = Some(sp.model.clone());
                changed = true;
            }
            if entry.custom_base_url.is_none() {
                let preset_default = known_presets
                    .iter()
                    .find(|p| p.id == target_id)
                    .map(|p| normalize_base_url(&p.default_base_url));
                if preset_default.as_deref() != Some(normalize_base_url(&sp.base_url).as_str())
                    && !sp.base_url.trim().is_empty()
                {
                    entry.custom_base_url = Some(sp.base_url.clone());
                    changed = true;
                }
            }
            if !entry.enabled && profiles.active_summary_profile_id.as_deref() == Some(sp.id.as_str())
            {
                entry.enabled = true;
                changed = true;
            }
        }
        changed
    }
}

/// Deduplicates concurrent model-discovery requests for the same cache key.
#[derive(Default)]
pub struct InFlightDiscoveryRegistry {
    active: Mutex<HashSet<String>>,
}

impl InFlightDiscoveryRegistry {
    pub fn try_begin(&self, key: &str) -> bool {
        self.active
            .lock()
            .map(|mut set| set.insert(key.to_string()))
            .unwrap_or(true)
    }

    pub fn finish(&self, key: &str) {
        if let Ok(mut set) = self.active.lock() {
            set.remove(key);
        }
    }
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T, err_code: &str) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::new(
                err_code,
                format!("无法创建配置目录：{e}"),
                "请检查磁盘空间和目录权限。",
            )
        })?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| {
        AppError::new(
            err_code,
            format!("无法序列化配置数据：{e}"),
            "请重试。",
        )
    })?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::Builder::new()
        .prefix(".vn-model-svc-")
        .tempfile_in(parent)
        .map_err(|e| {
            AppError::new(
                err_code,
                format!("无法写入临时文件：{e}"),
                "请检查磁盘空间和目录权限。",
            )
        })?;
    tmp.write_all(&bytes).map_err(|e| {
        AppError::new(
            err_code,
            format!("写入配置数据失败：{e}"),
            "请检查磁盘空间。",
        )
    })?;
    tmp.flush().map_err(|e| {
        AppError::new(err_code, format!("刷新配置缓存失败：{e}"), "请重试。")
    })?;
    let _ = tmp.as_file().sync_all();
    tmp.persist(path).map_err(|e| {
        AppError::new(
            err_code,
            format!("保存配置文件失败：{}", e.error),
            "请检查文件权限后重试。",
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_mimo_tts_and_specialized_models_as_non_summary() {
        assert_eq!(classify_model("mimo-v2-tts", None), ModelCapability::Tts);
        assert_eq!(classify_model("tts-1-hd", None), ModelCapability::Tts);
        assert_eq!(classify_model("whisper-large-v3", None), ModelCapability::Asr);
        assert_eq!(classify_model("mimo-v2.5-asr", None), ModelCapability::Asr);
        assert_eq!(
            classify_model("text-embedding-3-small", None),
            ModelCapability::Embedding
        );
        assert_eq!(
            classify_model("BAAI/bge-reranker-v2-m3", None),
            ModelCapability::Rerank
        );
        assert_eq!(classify_model("dall-e-3", None), ModelCapability::ImageGen);
        assert_eq!(classify_model("deepseek-chat", None), ModelCapability::Chat);
        assert_eq!(classify_model("gpt-4o-mini", None), ModelCapability::Multimodal);
        assert!(!ModelCapability::Tts.is_summary_compatible());
        assert!(!ModelCapability::Asr.is_summary_compatible());
        assert!(!ModelCapability::Embedding.is_summary_compatible());
        assert!(!ModelCapability::Rerank.is_summary_compatible());
        assert!(!ModelCapability::ImageGen.is_summary_compatible());
        assert!(ModelCapability::Chat.is_summary_compatible());
    }

    #[test]
    fn default_summary_picker_never_chooses_mimo_v2_tts() {
        let models = vec![
            DiscoveredModel {
                id: "mimo-v2-tts".into(),
                display_name: None,
                capability: classify_model("mimo-v2-tts", None),
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
            DiscoveredModel {
                id: "mimo-v2.5-asr".into(),
                display_name: None,
                capability: classify_model("mimo-v2.5-asr", None),
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
            DiscoveredModel {
                id: "mimo-v2.5-flash".into(),
                display_name: None,
                capability: classify_model("mimo-v2.5-flash", None),
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            },
        ];
        assert_eq!(
            pick_default_summary_model(&models).map(|m| m.id.as_str()),
            Some("mimo-v2.5-flash")
        );

        let only_tts = &models[..2];
        assert!(pick_default_summary_model(only_tts).is_none());
    }

    #[test]
    fn cache_isolates_credentials_preserves_manual_models_and_survives_failures() {
        let k1 = cache_key("openai", SummaryProtocolKind::OpenAiCompatible, "https://api.openai.com/v1/", "sk-secret-A");
        let k2 = cache_key("openai", SummaryProtocolKind::OpenAiCompatible, "https://api.openai.com/v1", "sk-secret-B");
        assert_ne!(k1, k2);
        assert!(!k1.contains("secret"));

        let scope = manual_scope_key("openai", "https://api.openai.com/v1");
        let mut store = ModelCacheStore::default();
        store.add_manual_model(&scope, "my-custom-model".into(), Some(ModelCapability::Chat));
        store.put_success(
            k1.clone(),
            &scope,
            vec![DiscoveredModel {
                id: "gpt-4o-mini".into(),
                display_name: None,
                capability: ModelCapability::Multimodal,
                capability_override: None,
                source: ModelSource::Remote,
                context_length: None,
            }],
            1_000,
        );
        // Simulate failure — cached models MUST be preserved.
        store.put_failure(k1.clone(), "timeout".into(), 90_000);
        assert!(store.entries[&k1].is_expired(90_000, MODEL_CACHE_TTL_SECS));
        let merged = store.merged_models(&k1, &scope);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].id, "my-custom-model");
        assert_eq!(merged[0].source, ModelSource::Manual);
        assert_eq!(merged[1].id, "gpt-4o-mini");

        // Ensure JSON serialization never contains plaintext API key.
        let json = serde_json::to_string(&store).unwrap();
        assert!(!json.contains("sk-secret-A"));
    }

    #[test]
    fn legacy_profiles_migrate_automatically_without_data_loss() {
        let mut profiles = AppProfiles::defaults();
        profiles.summary_profiles[0].enabled = true;
        profiles.summary_profiles[0].model = "deepseek-reasoner".into();
        profiles.active_summary_profile_id = Some("deepseek-main".into());

        let mut prefs = ProviderServicePrefs::default();
        assert!(prefs.merge_legacy_profiles(&profiles));
        assert_eq!(
            prefs.settings["deepseek"].selected_model.as_deref(),
            Some("deepseek-reasoner")
        );
        assert!(prefs.settings["deepseek"].enabled);
    }
}
