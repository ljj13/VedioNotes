//! Protocol enum and lightweight preset compatibility shim.
//!
//! Static 3,926-model catalog dumps have been replaced by live per-provider
//! model discovery + 24-hour isolated caching in [`crate::model_services`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::AppError;

static CATALOG: OnceLock<SummaryProviderCatalog> = OnceLock::new();

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
/// SummaryProtocolKind
pub enum SummaryProtocolKind {
    #[serde(rename = "openai-compatible")]
    OpenAiCompatible,
    #[serde(rename = "openai-responses")]
    OpenAiResponses,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "google")]
    Google,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// SummaryModelCatalogEntry
pub struct SummaryModelCatalogEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary_eligible: bool,
    #[serde(default)]
    pub summary_ineligible_reason: Option<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub modalities: Value,
    #[serde(default)]
    pub capabilities: Value,
    #[serde(default)]
    pub limit: Value,
    #[serde(default)]
    pub cost: Value,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, rename = "release_date")]
    pub release_date: Option<String>,
    #[serde(default, rename = "last_updated")]
    pub last_updated: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// SummaryProviderCatalogEntry
pub struct SummaryProviderCatalogEntry {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub protocol: SummaryProtocolKind,
    pub base_url: String,
    pub documentation_url: Option<String>,
    pub npm_package: String,
    pub models: Vec<SummaryModelCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// SummaryProviderCatalog
pub struct SummaryProviderCatalog {
    pub schema_version: u32,
    pub source: String,
    pub source_sha256: String,
    pub provider_count: usize,
    pub model_count: usize,
    pub providers: Vec<SummaryProviderCatalogEntry>,
}

fn build_preset_catalog() -> SummaryProviderCatalog {
    let presets = crate::model_services::builtin_provider_presets();
    let count = presets.len();
    let providers = presets
        .into_iter()
        .map(|p| SummaryProviderCatalogEntry {
            id: p.id,
            display_name: p.display_name,
            description: p.description,
            protocol: p.protocol,
            base_url: p.default_base_url,
            documentation_url: p.documentation_url,
            npm_package: String::new(),
            // No hardcoded static model list — models are fetched live & cached.
            models: Vec::new(),
        })
        .collect();
    SummaryProviderCatalog {
        schema_version: 2,
        source: "dynamic-provider-presets".into(),
        source_sha256: String::new(),
        provider_count: count,
        model_count: 0,
        providers,
    }
}

/// Lightweight preset catalog (zero static models).
pub fn catalog() -> Result<&'static SummaryProviderCatalog, AppError> {
    Ok(CATALOG.get_or_init(build_preset_catalog))
}

/// Look up a built-in provider preset by ID.
pub fn provider(id: &str) -> Result<&'static SummaryProviderCatalogEntry, AppError> {
    let normalized = id.trim();
    catalog()?
        .providers
        .iter()
        .find(|provider| provider.id == normalized)
        .ok_or_else(|| {
            AppError::new(
                "summary_provider_not_found",
                "未找到该 AI 服务商。",
                "请选择内置预设或添加自定义服务商。",
            )
        })
}