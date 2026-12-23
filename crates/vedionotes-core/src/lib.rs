//! VedioNotes 核心库——完全独立于 UI 框架与 Tauri 的领域模型、存储、提供商适配器与业务编排。

pub mod ai_capabilities;
pub mod app_update;
pub mod artifact_download;
pub mod capability_store;
pub mod commands;
pub mod credential_store;
pub mod cuda_runtime;
pub mod data_management;
pub mod diagnostics;
pub mod domain;
pub mod download_cookies;
pub mod events;
pub mod history_store;
pub mod local_models;
pub mod local_resources;
pub mod model_services;
pub mod note_chat;
pub mod note_styles;
pub mod preferences;
pub mod process_utils;
pub mod profile_store;
pub mod profiles;
pub mod provider_catalog;
pub mod providers;
pub mod sensevoice_models;
pub mod services;
pub mod storage_layout;
pub mod storage_migration;
pub mod subtitles;
pub mod task_store;
pub mod verified_file_cache;

use std::path::PathBuf;
use std::sync::Arc;

use commands::{AppState, ManagedServices, StorageRuntime};
use credential_store::CredentialBackend;
use events::EventSink;

/// Runtime bundle holding all core backend services and state for a UI shell.
pub struct BackendRuntime {
    pub app_state: Arc<AppState>,
    pub services: Arc<ManagedServices>,
    pub storage: Arc<StorageRuntime>,
    pub events: Arc<dyn EventSink>,
}

/// Resolve the legacy app-data probe location without Tauri's path resolver.
fn default_legacy_app_data_dir() -> PathBuf {
    dirs::data_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.local.videodistiller")
}

/// Bootstrap storage layout, finalize any pending migration, initialize diagnostics,
/// and return the fully wired [`BackendRuntime`].
pub fn bootstrap_runtime(
    credential_backend: Box<dyn CredentialBackend>,
    events: Arc<dyn EventSink>,
) -> std::io::Result<BackendRuntime> {
    let executable = std::env::current_exe()?;
    bootstrap_runtime_at(executable, default_legacy_app_data_dir(), credential_backend, events)
}

/// Bootstrap with explicit executable and legacy app-data paths (useful for headless/tests).
pub fn bootstrap_runtime_at(
    executable: PathBuf,
    legacy_app_data: PathBuf,
    credential_backend: Box<dyn CredentialBackend>,
    events: Arc<dyn EventSink>,
) -> std::io::Result<BackendRuntime> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut layout_store = storage_layout::StorageLayoutStore::from_executable(&executable)
        .map_err(|error| std::io::Error::other(error.message))?;
    #[cfg(windows)]
    {
        layout_store = layout_store.with_fallback(Arc::new(
            storage_layout::WindowsRegistryLayoutBackend,
        ));
    }

    let legacy_default_markdown = dirs::video_dir()
        .unwrap_or_else(|| {
            executable
                .parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        })
        .join("video-distiller");
    let legacy_probe = storage_layout::LegacyStorageProbe {
        app_data_dir: legacy_app_data,
        old_default_markdown_dir: legacy_default_markdown,
    };
    let _initial = layout_store
        .resolve_bootstrap(&legacy_probe)
        .map_err(|error| std::io::Error::other(error.message))?;
    let migration = Arc::new(storage_migration::StorageMigrationService::new_system(
        layout_store.clone(),
    ));
    migration
        .finalize_pending_migration()
        .map_err(|error| std::io::Error::other(error.message))?;
    let bootstrap = layout_store
        .resolve_bootstrap(&legacy_probe)
        .map_err(|error| std::io::Error::other(error.message))?;

    let services = if let Some(layout) = bootstrap.layout.clone() {
        std::fs::create_dir_all(&layout.paths.app_data_dir)?;
        std::fs::create_dir_all(&layout.paths.markdown_dir)?;
        std::fs::create_dir_all(&layout.paths.log_dir)?;
        ManagedServices::from_storage_layout_with_backend(layout, credential_backend)
    } else {
        ManagedServices::unconfigured_with_backend(bootstrap.defaults.clone(), credential_backend)
    };

    if services.storage_ready() {
        if let Ok(data_root) = services.app_data_root() {
            local_resources::LocalResourceStore::load(&data_root).sync_global_overrides();
        }
        if let Ok(log_root) = services.log_root() {
            if diagnostics::initialize(&log_root).is_ok() {
                diagnostics::record(diagnostics::DiagnosticRecord {
                    level: diagnostics::DiagnosticLevel::Info,
                    event: diagnostics::DiagnosticEventKind::AppStarted,
                    task_id: None,
                    stage: None,
                    percent: None,
                    elapsed_ms: None,
                    exit_code: None,
                    output_exists: None,
                    output_bytes: None,
                });
            }
        }
    }

    Ok(BackendRuntime {
        app_state: Arc::new(AppState::new()),
        services: Arc::new(services),
        storage: Arc::new(StorageRuntime::new(bootstrap, layout_store, migration)),
        events,
    })
}

/// Resolve a bundled or user-referenced sidecar binary across Windows, Linux, and macOS.
pub fn resolve_sidecar_binary(base_name: &str) -> Option<PathBuf> {
    if let Some(override_path) = local_resources::resolve_active_sidecar_override(base_name) {
        return Some(override_path);
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from));
    let mut candidates = Vec::new();
    #[cfg(windows)]
    let names: Vec<String> = vec![
        format!("{base_name}-x86_64-pc-windows-msvc.exe"),
        format!("binaries/{base_name}-x86_64-pc-windows-msvc.exe"),
        format!("{base_name}.exe"),
        format!("binaries/{base_name}.exe"),
    ];
    #[cfg(all(unix, target_os = "macos"))]
    let names: Vec<String> = vec![
        format!("{base_name}-aarch64-apple-darwin"),
        format!("{base_name}-x86_64-apple-darwin"),
        format!("binaries/{base_name}"),
        base_name.to_string(),
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    let names: Vec<String> = vec![
        format!("{base_name}-x86_64-unknown-linux-gnu"),
        format!("binaries/{base_name}-x86_64-unknown-linux-gnu"),
        format!("binaries/{base_name}"),
        base_name.to_string(),
    ];

    if let Some(dir) = exe_dir {
        for name in &names {
            candidates.push(dir.join(name));
        }
    }
    for name in &names {
        candidates.push(PathBuf::from(name));
    }

    candidates.into_iter().find(|path| path.is_file())
}
