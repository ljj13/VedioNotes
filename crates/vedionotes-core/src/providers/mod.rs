//! AI 服务商适配器模块入口——声明 endpoint/error/local_whisper/sensevoice/summary 子模块.

pub mod discovery;
pub mod endpoint;
pub mod error;
pub mod local_whisper;
pub mod sensevoice;
pub mod summary;
pub mod transcription;

use crate::credential_store::SecretPayload;
use crate::profiles::{SummaryProfile, TranscriptionProfile};
use async_trait::async_trait;
use error::ProviderError;
use std::path::Path;
use std::sync::atomic::AtomicBool;

// ---------------------------------------------------------------------------
// Transcription adapter trait
// ---------------------------------------------------------------------------

/// Contract for all transcription (ASR) providers.
#[async_trait]
pub trait TranscriptionAdapter: Send + Sync {
    /// Transcribe audio at `audio_path` and return the transcript text.
    ///
    /// Cancellation is checked:
    /// - before reading audio,
    /// - before sending HTTP,
    /// - after receiving a response.
    async fn transcribe(
        &self,
        audio_path: &Path,
        profile: &TranscriptionProfile,
        secret: &SecretPayload,
        cancel: &AtomicBool,
    ) -> Result<String, ProviderError>;
}

// ---------------------------------------------------------------------------
// Summary adapter trait
// ---------------------------------------------------------------------------

/// Contract for all summary (LLM distillation) providers.
#[async_trait]
pub trait SummaryAdapter: Send + Sync {
    /// Send a chat-completion request with the transcript, parse the
    /// response through `parse_distillation`, and return a validated
    /// `Distillation` with the original transcript attached.
    async fn summarize(
        &self,
        transcript: &str,
        style: crate::domain::NoteStyle,
        profile: &SummaryProfile,
        secret: &SecretPayload,
        cancel: &AtomicBool,
    ) -> Result<crate::domain::Distillation, ProviderError>;

    async fn summarize_with_style_prompt(
        &self,
        transcript: &str,
        style: crate::domain::NoteStyle,
        style_prompt: &str,
        profile: &SummaryProfile,
        secret: &SecretPayload,
        cancel: &AtomicBool,
    ) -> Result<crate::domain::Distillation, ProviderError> {
        let _ = style_prompt;
        self.summarize(transcript, style, profile, secret, cancel).await
    }
}

// ---------------------------------------------------------------------------
// Model discovery
// ---------------------------------------------------------------------------

/// Result of a model discovery call.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelDiscoveryResult {
    /// Successfully fetched and parsed models, sorted ascending.
    Success(Vec<String>),
    /// The provider does not support model discovery (404/405).
    Unsupported,
}

// ---------------------------------------------------------------------------
// Transcription Registry
// ---------------------------------------------------------------------------

/// Resolves transcription adapters by provider kind.
///
/// Usage:
///   let registry = TranscriptionRegistry::new();
///   let adapter = registry.get(&profile.provider)?;
///   let transcript = adapter.transcribe(&audio, &profile, &secret, &cancel).await?;
pub struct TranscriptionRegistry {
    adapters: Vec<(
        crate::profiles::TranscriptionProviderKind,
        Box<dyn TranscriptionAdapter>,
    )>,
}

impl TranscriptionRegistry {
    /// Create a new registry with all built-in adapters registered.
    pub fn new() -> Self {
        Self {
            adapters: vec![
                (
                    crate::profiles::TranscriptionProviderKind::OpenAiCompatible,
                    Box::new(transcription::OpenAiCompatibleAsrAdapter),
                ),
                (
                    crate::profiles::TranscriptionProviderKind::MimoAsr,
                    Box::new(transcription::MiMoAsrAdapter),
                ),
                (
                    crate::profiles::TranscriptionProviderKind::TencentFlash,
                    Box::new(transcription::TencentFlashAsrAdapter),
                ),
                (
                    crate::profiles::TranscriptionProviderKind::LocalWhisperCpp,
                    Box::new(local_whisper::LocalWhisperCppAdapter::new(
                        std::sync::Arc::new(local_whisper::CommandWhisperProcessRunner::default()),
                        std::path::PathBuf::new(),
                        std::path::PathBuf::from("whisper-cli.exe"),
                    )),
                ),
            ],
        }
    }

    /// Replace the built-in local adapter with an app-path-aware instance.
    /// Online adapters remain fixed and local execution never gains a network path.
    pub fn with_local_adapter(adapter: local_whisper::LocalWhisperCppAdapter) -> Self {
        let mut registry = Self::new();
        if let Some((_, slot)) = registry
            .adapters
            .iter_mut()
            .find(|(kind, _)| *kind == crate::profiles::TranscriptionProviderKind::LocalWhisperCpp)
        {
            *slot = Box::new(adapter);
        }
        registry
    }

    /// Get the adapter for the given provider kind.
    ///
    /// Returns `Err(ProviderError)` with kind `ProviderError` if the kind is
    /// not registered (should not happen with built-in adapters).
    pub fn get(
        &self,
        kind: &crate::profiles::TranscriptionProviderKind,
    ) -> Result<&dyn TranscriptionAdapter, ProviderError> {
        self.adapters
            .iter()
            .find(|(k, _)| k == kind)
            .map(|(_, a)| a.as_ref())
            .ok_or_else(|| {
                ProviderError::new(
                    error::ProviderErrorKind::ProviderError,
                    format!("未注册的转写提供商: {:?}", kind),
                    "请检查配置。",
                )
            })
    }
}

impl Default for TranscriptionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Summary Registry
// ---------------------------------------------------------------------------

/// Resolves summary adapters by provider kind and provides model discovery.
pub struct SummaryRegistry {
    adapters: Vec<(
        crate::profiles::SummaryProviderKind,
        Box<dyn SummaryAdapter>,
    )>,
}

impl SummaryRegistry {
    /// Create a new registry with all built-in adapters registered.
    pub fn new() -> Self {
        Self {
            adapters: vec![
                (
                    crate::profiles::SummaryProviderKind::DeepSeek,
                    Box::new(summary::OpenAiCompatibleSummaryAdapter),
                ),
                (
                    crate::profiles::SummaryProviderKind::Mimo,
                    Box::new(summary::OpenAiCompatibleSummaryAdapter),
                ),
                (
                    crate::profiles::SummaryProviderKind::OpenAiCompatible,
                    Box::new(summary::OpenAiCompatibleSummaryAdapter),
                ),
                (
                    crate::profiles::SummaryProviderKind::OpenAiResponses,
                    Box::new(summary::OpenAiResponsesSummaryAdapter),
                ),
                (
                    crate::profiles::SummaryProviderKind::Anthropic,
                    Box::new(summary::AnthropicSummaryAdapter),
                ),
                (
                    crate::profiles::SummaryProviderKind::Google,
                    Box::new(summary::GoogleSummaryAdapter),
                ),
            ],
        }
    }

    /// Get the adapter for the given provider kind.
    pub fn get(
        &self,
        kind: &crate::profiles::SummaryProviderKind,
    ) -> Result<&dyn SummaryAdapter, ProviderError> {
        self.adapters
            .iter()
            .find(|(k, _)| k == kind)
            .map(|(_, a)| a.as_ref())
            .ok_or_else(|| {
                ProviderError::new(
                    error::ProviderErrorKind::ProviderError,
                    format!("未注册的总结提供商: {:?}", kind),
                    "请检查配置。",
                )
            })
    }

    /// Discover available models from a provider's `/v1/models` endpoint.
    ///
    /// - Authenticated GET `<base>/v1/models`.
    /// - Parses and deduplicates `data[].id`, sorts ascending.
    /// - Returns `ModelDiscoveryResult::Unsupported` for 404/405.
    /// - Authentication/network failures return distinct errors.
    /// - This method is never called automatically during task execution.
    pub async fn discover_models(
        &self,
        profile: &SummaryProfile,
        secret: &SecretPayload,
        cancel: &AtomicBool,
    ) -> Result<ModelDiscoveryResult, ProviderError> {
        let api_key = match secret {
            SecretPayload::Bearer { api_key } => api_key.as_str(),
            _ => {
                return Err(ProviderError::new(
                    error::ProviderErrorKind::AuthenticationFailed,
                    "该配置档的凭据类型不支持模型发现。",
                    "请使用 Bearer 凭据。",
                ))
            }
        };
        let protocol = crate::model_services::summary_provider_to_protocol(&profile.provider);
        match discovery::fetch_provider_models(protocol, &profile.base_url, api_key, cancel).await? {
            discovery::LiveDiscoveryOutcome::Success(models) => {
                Ok(ModelDiscoveryResult::Success(
                    models.into_iter().map(|m| m.id).collect(),
                ))
            }
            discovery::LiveDiscoveryOutcome::Unsupported => Ok(ModelDiscoveryResult::Unsupported),
        }
    }
}

impl Default for SummaryRegistry {
    fn default() -> Self {
        Self::new()
    }
}
