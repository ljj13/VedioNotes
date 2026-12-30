//! Settings, profiles, catalog, local runtimes, capabilities, and data management state.

use std::collections::BTreeMap;

use rune::TextEdit;
use vedionotes_core::app_update::AppUpdateInfo;
use vedionotes_core::capability_store::CapabilitySettings;
use vedionotes_core::commands::{
    CapabilityStatus, DownloadCookieStatus, LocalAgentDetection,
};
use vedionotes_core::cuda_runtime::CudaRuntimeStatus;
use vedionotes_core::data_management::{
    AboutSnapshot, CacheUsage, ExportFormat, LogDescriptor, LogTail,
};
use vedionotes_core::local_models::LocalModelStatus;
use vedionotes_core::note_styles::NoteStylesState;
use vedionotes_core::preferences::AppPreferences;
use vedionotes_core::profiles::AppProfiles;
use vedionotes_core::provider_catalog::SummaryProviderCatalogEntry;
use vedionotes_core::sensevoice_models::SenseVoiceStatus;
use vedionotes_core::storage_layout::StorageLayoutSnapshot;
use vedionotes_core::storage_migration::{
    StorageCategory, StorageMigrationPlan, StorageMigrationProgress,
};

/// Settings, profiles, catalog, local runtimes, and data management state.
pub struct SettingsState {
    pub profiles: Option<AppProfiles>,
    pub preferences: Option<AppPreferences>,
    pub note_styles: Option<NoteStylesState>,
    pub catalog: Vec<SummaryProviderCatalogEntry>,
    pub catalog_search: TextEdit,
    pub catalog_model_search: TextEdit,
    pub catalog_base_url_override: TextEdit,
    pub selected_catalog_provider: Option<String>,
    pub selected_catalog_model: Option<String>,
    pub catalog_api_key: TextEdit,
    #[allow(dead_code)]
    pub custom_model_input: TextEdit,
    pub profile_test_status: Option<String>,
    pub profile_test_ok: Option<bool>,
    pub discovered_models: Vec<String>,

    // Cherry Studio-style Model Services state (no static 3,926-model dependency)
    pub model_service_prefs: vedionotes_core::model_services::ProviderServicePrefs,
    pub model_cache: vedionotes_core::model_services::ModelCacheStore,
    pub provider_has_cred: std::collections::BTreeSet<String>,
    pub provider_sort_idx: usize, // 0=已配置优先, 1=收藏优先, 2=名称
    pub provider_picker_open: bool,
    pub provider_advanced_open: bool,
    pub model_filter: usize,
    pub connection_testing: bool,
    pub connection_test_id: u64,
    pub connection_status: Option<(bool, String)>,
    pub provider_cap_filter: Option<vedionotes_core::model_services::ModelCapability>,
    pub provider_models_loading: bool,
    pub provider_discovery_error: Option<String>,
    pub provider_discovery_unsupported: bool,
    pub provider_cache_from_disk: bool,
    pub provider_cache_stale: bool,
    pub provider_last_fetched_secs: u64,
    pub discovery_request_id: u64,
    pub discovery_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub manual_model_input: TextEdit,
    pub manual_model_cap: Option<vedionotes_core::model_services::ModelCapability>,
    pub add_provider_open: bool,
    pub new_provider_name: TextEdit,
    pub new_provider_url: TextEdit,
    pub new_provider_protocol_idx: usize, // 0=OpenAI兼容, 1=Responses, 2=Anthropic, 3=Google
    pub new_provider_key: TextEdit,
    pub provider_live_models: Vec<vedionotes_core::model_services::DiscoveredModel>,
    /// Backend-resolved canonical cache keys keyed by `profile_id` and `provider_id`.
    pub resolved_cache_keys: BTreeMap<String, String>,
    /// Backend-resolved manual scope keys keyed by `profile_id` and `provider_id`.
    pub resolved_scope_keys: BTreeMap<String, String>,
    /// Currently selected profile ID under the active provider (multi-profile support).
    pub selected_profile_id: Option<String>,
    pub adding_profile_open: bool,
    pub new_profile_name: TextEdit,

    // Integrated local resource reference & verification state
    pub local_resources: vedionotes_core::local_resources::LocalResourceStore,
    pub scanned_candidates: Vec<vedionotes_core::local_resources::DiscoveredResourceCandidate>,
    pub scanning_resources: bool,
    pub resource_busy_keys: std::collections::BTreeSet<String>,
    pub resource_verify_msg: BTreeMap<String, (bool, String)>,
    pub resource_scan_dir_input: TextEdit,
    pub cpu_resources_open: bool,
    pub gpu_resources_open: bool,
    pub relocating_resource_id: Option<String>,
    pub relocate_path_input: TextEdit,
    pub http_name_input: TextEdit,
    pub http_url_input: TextEdit,
    pub cpu_manual_path_input: TextEdit,
    pub cpu_manual_kind: vedionotes_core::local_resources::ResourceKind,
    pub gpu_manual_path_input: TextEdit,
    pub gpu_manual_kind: vedionotes_core::local_resources::ResourceKind,
    pub media_manual_path_input: TextEdit,
    pub media_manual_kind: vedionotes_core::local_resources::ResourceKind,

    // Inline transcription test-transcribe status
    pub tt_running: bool,
    pub tt_result: Option<vedionotes_core::local_resources::TestTranscribeResult>,

    // Custom / existing summary profile editor (legacy compat)
    #[allow(dead_code)]
    pub editing_summary_id: Option<String>,
    #[allow(dead_code)]
    pub summary_provider_kind: usize, // 0=OpenAI-compatible, 1=DeepSeek, 2=MiMo, 3=Responses, 4=Anthropic, 5=Google
    #[allow(dead_code)]
    pub summary_name_input: TextEdit,
    #[allow(dead_code)]
    pub summary_base_url_input: TextEdit,
    #[allow(dead_code)]
    pub summary_model_input: TextEdit,
    pub summary_api_key_input: TextEdit,

    // Transient revealed credential state (cleared on tab/route switch)
    pub credential_check: u64,
    pub summary_saves: usize,
    pub asr_saves: usize,
    pub style_saves: usize,
    pub local_models_loaded: bool,
    pub has_active_summary_cred: Option<bool>,
    pub has_active_asr_cred: Option<bool>,
    pub has_tts_cred: Option<bool>,
    pub revealed_secret_label: Option<String>,
    pub revealed_secret_value: Option<String>,

    // Online ASR / custom profile editing
    pub editing_asr_id: Option<String>,
    pub asr_provider_kind: usize, // 0=OpenAI-compatible, 1=MiMo ASR, 2=Tencent Flash
    pub asr_name_input: TextEdit,
    pub asr_base_url_input: TextEdit,
    pub asr_model_input: TextEdit,
    pub asr_lang_idx: usize, // 0=Auto, 1=Zh, 2=En, 3=Ja, 4=Ko, 5=Yue
    pub asr_timeout_input: TextEdit,
    pub asr_concurrency_input: TextEdit,
    pub asr_key_input: TextEdit,
    pub asr_secret_id_input: TextEdit,
    pub asr_secret_key_input: TextEdit,
    pub asr_app_id_input: TextEdit,

    // Local runtimes
    pub local_models: Vec<LocalModelStatus>,
    pub local_model_progress: BTreeMap<String, (u64, u64)>,
    pub cuda_status: Option<CudaRuntimeStatus>,
    pub cuda_progress: Option<(u64, u64)>,
    pub sensevoice_status: Option<SenseVoiceStatus>,
    pub sensevoice_saving: bool,
    pub sensevoice_preferred_model: Option<vedionotes_core::sensevoice_models::SenseVoiceModelId>,
    pub sensevoice_downloading_model: Option<vedionotes_core::sensevoice_models::SenseVoiceModelId>,
    pub sensevoice_progress_pct: Option<f32>,
    pub sensevoice_status_msg: Option<String>,
    pub sensevoice_error: Option<String>,

    // Extended AI capabilities
    pub capabilities: Option<CapabilitySettings>,
    pub capability_status: Option<CapabilityStatus>,
    pub detected_agents: Vec<LocalAgentDetection>,
    pub cap_enabled: bool,
    pub cap_url_input: TextEdit,
    pub cap_model_input: TextEdit,
    pub cap_key_input: TextEdit,
    pub cap_extra_input: TextEdit,
    pub cap_test_msg: BTreeMap<String, String>,
    pub local_agent_prompt_input: TextEdit,
    pub local_agent_output: Option<String>,
    pub local_agent_running: bool,

    // Prompt manager (create + edit builtin/custom)
    pub prompt_name_input: TextEdit,
    pub prompt_desc_input: TextEdit,
    pub prompt_body_input: TextEdit,
    pub editing_prompt_id: Option<String>,
    pub editing_prompt_is_builtin: bool,

    // Data management
    pub cookie_status: Option<DownloadCookieStatus>,
    pub cookie_platform_idx: usize,
    pub cookie_input: TextEdit,
    pub cache_usage: Option<CacheUsage>,
    pub logs: Vec<LogDescriptor>,
    pub selected_log_id: Option<String>,
    pub log_tail: Option<LogTail>,
    pub export_dir_input: TextEdit,
    pub export_format: ExportFormat,
    pub export_include_screenshots: bool,
    pub export_include_subtitles: bool,
    pub export_include_metadata: bool,
    pub export_include_logs: bool,

    // About & Updates
    pub about: Option<AboutSnapshot>,
    pub update_info: Option<AppUpdateInfo>,
    pub checking_update: bool,
    pub update_error: Option<String>,

    // Storage layout & migration
    pub storage_layout: Option<StorageLayoutSnapshot>,
    pub migration_category: StorageCategory,
    pub legacy_migration_plan: Option<StorageMigrationPlan>,
    pub migration_plan: Option<StorageMigrationPlan>,
    pub migration_progress: Option<StorageMigrationProgress>,
    pub storage_root_input: TextEdit,

    // Legacy credential migration banner
    pub legacy_credential_migration_needed: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            profiles: None,
            preferences: None,
            note_styles: None,
            catalog: Vec::new(),
            catalog_search: TextEdit::new(""),
            catalog_model_search: TextEdit::new(""),
            catalog_base_url_override: TextEdit::new(""),
            selected_catalog_provider: None,
            selected_catalog_model: None,
            catalog_api_key: TextEdit::new(""),
            custom_model_input: TextEdit::new(""),
            profile_test_status: None,
            profile_test_ok: None,
            discovered_models: Vec::new(),
            model_service_prefs: vedionotes_core::model_services::ProviderServicePrefs::default(),
            model_cache: vedionotes_core::model_services::ModelCacheStore::default(),
            provider_has_cred: std::collections::BTreeSet::new(),
            provider_sort_idx: 0,
            provider_picker_open: false,
            provider_advanced_open: false,
            model_filter: 0,
            connection_testing: false,
            connection_test_id: 0,
            connection_status: None,
            provider_cap_filter: None,
            provider_models_loading: false,
            provider_discovery_error: None,
            provider_discovery_unsupported: false,
            provider_cache_from_disk: false,
            provider_cache_stale: false,
            provider_last_fetched_secs: 0,
            discovery_request_id: 0,
            discovery_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            manual_model_input: TextEdit::new(""),
            manual_model_cap: None,
            add_provider_open: false,
            new_provider_name: TextEdit::new(""),
            new_provider_url: TextEdit::new(""),
            new_provider_protocol_idx: 0,
            new_provider_key: TextEdit::new(""),
            provider_live_models: Vec::new(),
            resolved_cache_keys: BTreeMap::new(),
            resolved_scope_keys: BTreeMap::new(),
            selected_profile_id: None,
            adding_profile_open: false,
            new_profile_name: TextEdit::new(""),
            local_resources: vedionotes_core::local_resources::LocalResourceStore::default(),
            scanned_candidates: Vec::new(),
            scanning_resources: false,
            resource_busy_keys: std::collections::BTreeSet::new(),
            resource_verify_msg: BTreeMap::new(),
            resource_scan_dir_input: TextEdit::new(""),
            cpu_resources_open: false,
            gpu_resources_open: false,
            relocating_resource_id: None,
            relocate_path_input: TextEdit::new(""),
            http_name_input: TextEdit::new(""),
            http_url_input: TextEdit::new("http://127.0.0.1:8080/v1"),
            cpu_manual_path_input: TextEdit::new(""),
            cpu_manual_kind: vedionotes_core::local_resources::ResourceKind::FasterWhisperModel,
            gpu_manual_path_input: TextEdit::new(""),
            gpu_manual_kind: vedionotes_core::local_resources::ResourceKind::WhisperCppModel,
            media_manual_path_input: TextEdit::new(""),
            media_manual_kind: vedionotes_core::local_resources::ResourceKind::Ffmpeg,
            tt_running: false,
            tt_result: None,
            editing_summary_id: None,
            summary_provider_kind: 0,
            summary_name_input: TextEdit::new(""),
            summary_base_url_input: TextEdit::new(""),
            summary_model_input: TextEdit::new(""),
            summary_api_key_input: TextEdit::new(""),
            credential_check: 0,
            summary_saves: 0,
            asr_saves: 0,
            style_saves: 0,
            local_models_loaded: false,
            has_active_summary_cred: None,
            has_active_asr_cred: None,
            has_tts_cred: None,
            revealed_secret_label: None,
            revealed_secret_value: None,
            editing_asr_id: None,
            asr_provider_kind: 0,
            asr_name_input: TextEdit::new(""),
            asr_base_url_input: TextEdit::new(""),
            asr_model_input: TextEdit::new(""),
            asr_lang_idx: 0,
            asr_timeout_input: TextEdit::new("60000"),
            asr_concurrency_input: TextEdit::new("2"),
            asr_key_input: TextEdit::new(""),
            asr_secret_id_input: TextEdit::new(""),
            asr_secret_key_input: TextEdit::new(""),
            asr_app_id_input: TextEdit::new(""),
            local_models: Vec::new(),
            local_model_progress: BTreeMap::new(),
            cuda_status: None,
            cuda_progress: None,
            sensevoice_status: None,
            sensevoice_saving: false,
            sensevoice_preferred_model: None,
            sensevoice_downloading_model: None,
            sensevoice_progress_pct: None,
            sensevoice_status_msg: None,
            sensevoice_error: None,
            capabilities: None,
            capability_status: None,
            detected_agents: Vec::new(),
            cap_enabled: false,
            cap_url_input: TextEdit::new(""),
            cap_model_input: TextEdit::new(""),
            cap_key_input: TextEdit::new(""),
            cap_extra_input: TextEdit::new(""),
            cap_test_msg: BTreeMap::new(),
            local_agent_prompt_input: TextEdit::new(""),
            local_agent_output: None,
            local_agent_running: false,
            prompt_name_input: TextEdit::new(""),
            prompt_desc_input: TextEdit::new(""),
            prompt_body_input: TextEdit::new(""),
            editing_prompt_id: None,
            editing_prompt_is_builtin: false,
            cookie_status: None,
            cookie_platform_idx: 0,
            cookie_input: TextEdit::new(""),
            cache_usage: None,
            logs: Vec::new(),
            selected_log_id: None,
            log_tail: None,
            export_dir_input: TextEdit::new(""),
            export_format: ExportFormat::Markdown,
            export_include_screenshots: true,
            export_include_subtitles: true,
            export_include_metadata: true,
            export_include_logs: false,
            about: None,
            update_info: None,
            checking_update: false,
            update_error: None,
            storage_layout: None,
            migration_category: StorageCategory::AllLegacy,
            legacy_migration_plan: None,
            migration_plan: None,
            migration_progress: None,
            storage_root_input: TextEdit::new(""),
            legacy_credential_migration_needed: false,
        }
    }
}

impl SettingsState {
    pub fn reset_connection_test(&mut self) {
        self.connection_test_id = self.connection_test_id.wrapping_add(1);
        self.connection_testing = false;
        self.connection_status = None;
    }

    pub fn clear_revealed_secret(&mut self) {
        self.revealed_secret_label = None;
        self.revealed_secret_value = None;
    }

    pub fn provider_unsupported_or_update(
        &mut self,
        res: &vedionotes_core::commands::CachedDiscoveryResult,
    ) {
        self.provider_discovery_unsupported = res.unsupported;
        self.provider_discovery_error = res.error.clone();
    }

    pub fn clear_asr_editor(&mut self) {
        self.editing_asr_id = None;
        self.asr_provider_kind = 0;
        self.asr_name_input.clear();
        self.asr_base_url_input.clear();
        self.asr_model_input.clear();
        self.asr_lang_idx = 0;
        self.asr_timeout_input.replace_text("60000");
        self.asr_concurrency_input.replace_text("2");
        self.asr_key_input.clear();
        self.asr_secret_id_input.clear();
        self.asr_secret_key_input.clear();
        self.asr_app_id_input.clear();
    }

    #[allow(dead_code)]
    pub fn clear_summary_editor(&mut self) {
        self.editing_summary_id = None;
        self.summary_provider_kind = 0;
        self.summary_name_input.clear();
        self.summary_base_url_input.clear();
        self.summary_model_input.clear();
        self.summary_api_key_input.clear();
    }

    pub fn clear_prompt_editor(&mut self) {
        self.editing_prompt_id = None;
        self.editing_prompt_is_builtin = false;
        self.prompt_name_input.clear();
        self.prompt_desc_input.clear();
        self.prompt_body_input.clear();
    }
}
