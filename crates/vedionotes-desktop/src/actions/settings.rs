//! Appearance, transcription runtimes, profiles, fallback selection, credentials, and note styles.

use vedionotes_core::commands;
use vedionotes_core::cuda_runtime::LocalComputeMode;
use vedionotes_core::data_management::{AppearancePreferences, AppearanceTheme};
use vedionotes_core::domain::{SecretInput, SenseVoiceLanguage, TranscriptionMode};
use vedionotes_core::note_styles::{CreateNoteStyleInput, UpdateNoteStylePatch};
use vedionotes_core::profiles::{SummaryProfile, TranscriptionProfile};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;

use super::Dispatcher;
use crate::events::CoreEvent;
use crate::theme::DensityMode;

// Serialize each read/modify/save cycle through event delivery so UI snapshots
// arrive in commit order. Probes and directory scans run outside this lock.
static RESOURCE_IO: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Dispatcher {
    fn resource_action(&self, action: impl FnOnce(Self) + Send + 'static) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let _guard = RESOURCE_IO.lock().unwrap_or_else(|e| e.into_inner());
            action(d);
        });
    }

    pub fn save_appearance(
        &self,
        dark_mode: Option<bool>,
        density: DensityMode,
        reduced: bool,
        sidebar_collapsed: bool,
        sidebar_width: f32,
    ) {
        let d = self.clone();
        let theme = match dark_mode {
            Some(true) => AppearanceTheme::Dark,
            Some(false) => AppearanceTheme::Light,
            None => AppearanceTheme::System,
        };
        let clamped_w = sidebar_width.clamp(176.0, 320.0).round() as u16;
        self.tokio.spawn_blocking(move || {
            let res = commands::save_appearance_preferences(
                AppearancePreferences {
                    theme,
                    compact_density: density == DensityMode::Compact,
                    reduced_motion: reduced,
                    sidebar_collapsed,
                    sidebar_width: clamped_w,
                },
                &d.backend.services,
            );
            d.emit(CoreEvent::PreferencesLoaded(res));
        });
    }

    pub fn set_transcription_preferences(
        &self,
        mode: TranscriptionMode,
        languages: Vec<SenseVoiceLanguage>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::set_transcription_preferences(mode, languages, &d.backend.services);
            let ok = res.is_ok();
            d.emit(CoreEvent::PreferencesLoaded(res));
            if ok {
                let label = match mode {
                    TranscriptionMode::SensevoiceCpu => "SenseVoice CPU 模式",
                    TranscriptionMode::WhisperLocal => "Whisper 本地模式",
                    TranscriptionMode::OnlineProfile => "在线转写模式",
                };
                d.emit(CoreEvent::Toast {
                    message: format!("已保存转写偏好（{label}）"),
                    is_error: false,
                });
            }
        });
    }

    pub fn set_local_compute_mode(&self, mode: LocalComputeMode) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_local_compute_mode(mode, &d.backend.services);
            d.emit(CoreEvent::PreferencesLoaded(res));
            d.emit(CoreEvent::CudaStatusLoaded(
                commands::get_cuda_runtime_status(&d.backend.services),
            ));
        });
    }

    pub fn download_local_model(&self, model_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::download_local_model(
                model_id.clone(),
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.services,
            )
            .await;
            d.emit(CoreEvent::LocalModelActionDone(
                res,
                format!("模型 {model_id} 下载完成"),
            ));
            d.emit(CoreEvent::LocalModelsLoaded(commands::list_local_models(
                &d.backend.services,
            )));
        });
    }

    pub fn delete_local_model(&self, model_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_local_model(
                model_id.clone(),
                true,
                &d.backend.app_state,
                &d.backend.services,
            );
            d.emit(CoreEvent::LocalModelActionDone(
                res,
                format!("已删除模型 {model_id}"),
            ));
            d.emit(CoreEvent::LocalModelsLoaded(commands::list_local_models(
                &d.backend.services,
            )));
        });
    }

    pub fn download_cuda(&self) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::download_cuda_runtime(
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.services,
            )
            .await;
            d.emit(CoreEvent::CudaActionDone(res, "CUDA 运行时已安装".into()));
            d.emit(CoreEvent::CudaStatusLoaded(
                commands::get_cuda_runtime_status(&d.backend.services),
            ));
        });
    }

    pub fn delete_cuda(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_cuda_runtime(&d.backend.app_state, &d.backend.services);
            d.emit(CoreEvent::CudaActionDone(res, "已移除 CUDA 运行时".into()));
            d.emit(CoreEvent::CudaStatusLoaded(
                commands::get_cuda_runtime_status(&d.backend.services),
            ));
        });
    }

    pub fn download_sensevoice(&self, model: SenseVoiceModelId) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::download_sensevoice(
                model,
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.services,
            )
            .await;
            let ok_msg = format!("SenseVoice {} 模型已下载并校验就绪", model.as_str());
            d.emit(CoreEvent::SenseVoiceActionDone(res.map(|_| ()), ok_msg));
            d.emit(CoreEvent::SenseVoiceStatusLoaded(
                commands::get_sensevoice_status(&d.backend.services),
            ));
        });
    }

    pub fn verify_sensevoice(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::get_sensevoice_status(&d.backend.services);
            let toast = match &res {
                Ok(_) => Ok(()),
                Err(e) => Err(e.clone()),
            };
            d.emit(CoreEvent::SenseVoiceStatusLoaded(res));
            d.emit(CoreEvent::SenseVoiceActionDone(
                toast,
                "SenseVoice 本地文件校验完成".into(),
            ));
        });
    }

    pub fn cancel_sensevoice(&self) {
        match commands::cancel_sensevoice_download(&self.backend.app_state) {
            Ok(()) => self.emit(CoreEvent::Toast {
                message: "已发送 SenseVoice 取消下载请求".into(),
                is_error: false,
            }),
            Err(e) => self.emit(CoreEvent::Toast {
                message: e.message,
                is_error: true,
            }),
        }
    }

    pub fn set_sensevoice_model(&self, model: SenseVoiceModelId) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::set_sensevoice_model(model, &d.backend.app_state, &d.backend.services);
            match res {
                Ok(status) => {
                    d.emit(CoreEvent::SenseVoiceStatusLoaded(Ok(status)));
                    d.emit(CoreEvent::SenseVoiceActionDone(
                        Ok(()),
                        format!("已启用 SenseVoice {} 模型", model.as_str()),
                    ));
                }
                Err(err) => {
                    d.emit(CoreEvent::SenseVoiceActionDone(Err(err), String::new()));
                    d.emit(CoreEvent::SenseVoiceStatusLoaded(
                        commands::get_sensevoice_status(&d.backend.services),
                    ));
                }
            }
        });
    }

    pub fn delete_sensevoice(&self, model: SenseVoiceModelId) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_sensevoice(
                model,
                true,
                &d.backend.app_state,
                &d.backend.services,
            );
            match res {
                Ok(status) => {
                    d.emit(CoreEvent::SenseVoiceStatusLoaded(Ok(status)));
                    d.emit(CoreEvent::SenseVoiceActionDone(
                        Ok(()),
                        format!("已删除 SenseVoice {} 模型文件", model.as_str()),
                    ));
                }
                Err(err) => {
                    d.emit(CoreEvent::SenseVoiceActionDone(Err(err), String::new()));
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_and_activate_provider_profile(
        &self,
        provider_id: String,
        profile_id_override: Option<String>,
        display_name_override: Option<String>,
        protocol_override: Option<vedionotes_core::provider_catalog::SummaryProtocolKind>,
        model: String,
        base_url_override: Option<String>,
        api_key: String,
    ) {
        let d = self.clone();
        let cred = (!api_key.trim().is_empty()).then_some(SecretInput::Bearer { api_key });
        self.tokio.spawn_blocking(move || {
            let res = commands::save_and_activate_provider_profile_with_services(
                provider_id,
                profile_id_override,
                display_name_override,
                protocol_override,
                model,
                base_url_override.filter(|s| !s.trim().is_empty()),
                cred,
                &d.backend.services,
            );
            match res {
                Ok(p) => {
                    let active_id = p.active_summary_profile_id.clone();
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
                    if let Some(id) = active_id {
                        let has = commands::has_profile_credential(
                            &d.backend.services,
                            "summary".into(),
                            id,
                        )
                        .ok();
                        d.emit(CoreEvent::CredentialPresence {
                            summary: has,
                            tts: None,
                        });
                    }
                    if let Ok(snap) = commands::load_model_services_snapshot(&d.backend.services) {
                        d.emit(CoreEvent::ModelServicesLoaded(Ok(snap)));
                    }
                    d.emit(CoreEvent::Toast {
                        message: "已保存并启用模型服务配置".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn delete_provider_profile(&self, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_provider_profile(&d.backend.services, &profile_id);
            let ok = res.is_ok();
            d.emit(CoreEvent::ProviderProfileDeleted(res));
            if ok {
                if let Ok(snap) = commands::load_model_services_snapshot(&d.backend.services) {
                    d.emit(CoreEvent::ModelServicesLoaded(Ok(snap)));
                }
                d.emit(CoreEvent::Toast {
                    message: "已删除该服务商配置档".into(),
                    is_error: false,
                });
            }
        });
    }

    pub fn save_provider_service_prefs(
        &self,
        prefs: vedionotes_core::model_services::ProviderServicePrefs,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            if let Err(e) = commands::save_provider_service_prefs(&d.backend.services, &prefs) {
                d.emit(CoreEvent::Toast {
                    message: format!("保存服务商偏好失败：{}", e.message),
                    is_error: true,
                });
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_provider_profile_key_only(
        &self,
        provider_id: String,
        profile_id_override: Option<String>,
        display_name_override: Option<String>,
        protocol_override: Option<vedionotes_core::provider_catalog::SummaryProtocolKind>,
        base_url_override: Option<String>,
        api_key: String,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_provider_profile_credential_only(
                &d.backend.services,
                &provider_id,
                profile_id_override,
                display_name_override,
                protocol_override,
                base_url_override,
                api_key,
            );
            let ok = res.is_ok();
            d.emit(CoreEvent::ProviderCredSaved {
                provider_id,
                result: res,
            });
            if ok {
                if let Ok(snap) = commands::load_model_services_snapshot(&d.backend.services) {
                    d.emit(CoreEvent::ModelServicesLoaded(Ok(snap)));
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn discover_provider_models(
        &self,
        provider_id: String,
        profile_id: Option<String>,
        protocol: vedionotes_core::provider_catalog::SummaryProtocolKind,
        base_url: String,
        api_key_override: Option<String>,
        force_refresh: bool,
        request_id: u64,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let result = commands::discover_provider_profile_models_cached(
                &d.backend.services,
                provider_id,
                profile_id,
                protocol,
                base_url,
                api_key_override,
                force_refresh,
                request_id,
                cancel,
            )
            .await;
            d.emit(CoreEvent::ProviderModelsFetched(result));
        });
    }

    pub fn add_manual_model(
        &self,
        provider_id: String,
        base_url: String,
        model_id: String,
        cap: Option<vedionotes_core::model_services::ModelCapability>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::add_manual_provider_model(
                &d.backend.services,
                &provider_id,
                &base_url,
                model_id,
                cap,
            );
            let ok = res.is_ok();
            d.emit(CoreEvent::ProviderCacheUpdated(res));
            if ok {
                d.emit(CoreEvent::Toast {
                    message: "已添加自定义模型（刷新时不会覆盖）".into(),
                    is_error: false,
                });
            }
        });
    }

    pub fn remove_manual_model(&self, provider_id: String, base_url: String, model_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::remove_manual_provider_model(
                &d.backend.services,
                &provider_id,
                &base_url,
                &model_id,
            );
            d.emit(CoreEvent::ProviderCacheUpdated(res));
        });
    }

    pub fn set_model_capability_override(
        &self,
        provider_id: String,
        base_url: String,
        model_id: String,
        cap: Option<vedionotes_core::model_services::ModelCapability>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_model_capability_override(
                &d.backend.services,
                &provider_id,
                &base_url,
                &model_id,
                cap,
            );
            d.emit(CoreEvent::ProviderCacheUpdated(res));
        });
    }

    pub fn test_provider_service_connection(
        &self,
        provider_id: String,
        profile_id: Option<String>,
        protocol: vedionotes_core::provider_catalog::SummaryProtocolKind,
        base_url: String,
        api_key_override: Option<String>,
    ) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::test_provider_profile_connection(
                &d.backend.services,
                provider_id,
                profile_id,
                protocol,
                base_url,
                api_key_override,
            )
            .await;
            d.emit(CoreEvent::ProfileTestDone(Ok(res)));
            if let Ok(snap) = commands::load_model_services_snapshot(&d.backend.services) {
                d.emit(CoreEvent::ModelServicesLoaded(Ok(snap)));
            }
        });
    }

    // -----------------------------------------------------------------------
    // Local Resource Reference & Management + Real "测试转写"
    // -----------------------------------------------------------------------

    pub fn load_local_resources(&self) {
        self.resource_action(move |d| {
            let res = d.backend.services.app_data_root().and_then(|root| {
                let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                store.refresh_statuses();
                store.sync_global_overrides();
                Ok(store)
            });
            d.emit(CoreEvent::LocalResourcesLoaded(res));
        });
    }

    pub fn scan_local_resources(&self, extra_dirs: Vec<std::path::PathBuf>) {
        self.scan_local_resources_inner(extra_dirs, false);
    }

    pub fn scan_local_resources_silent(&self, extra_dirs: Vec<std::path::PathBuf>) {
        self.scan_local_resources_inner(extra_dirs, true);
    }

    fn scan_local_resources_inner(&self, extra_dirs: Vec<std::path::PathBuf>, silent: bool) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let mut dirs = extra_dirs;
            let store = if let Ok(root) = d.backend.services.app_data_root() {
                let s = vedionotes_core::local_resources::LocalResourceStore::load(&root);
                for sd in &s.custom_scan_dirs {
                    let p = std::path::PathBuf::from(sd);
                    if !dirs.contains(&p) {
                        dirs.push(p);
                    }
                }
                s
            } else {
                vedionotes_core::local_resources::LocalResourceStore::default()
            };
            let candidates =
                vedionotes_core::local_resources::scan_local_resources_filtered(&dirs, &store);
            d.emit(CoreEvent::LocalResourcesScanned { candidates, silent });
        });
    }

    pub fn add_local_resource(
        &self,
        name: Option<String>,
        kind: vedionotes_core::local_resources::ResourceKind,
        origin: vedionotes_core::local_resources::ResourceOrigin,
        path: String,
        note: Option<String>,
        set_active: bool,
        busy_key: Option<String>,
    ) {
        self.resource_action(move |d| {
            let res = (|| -> Result<(vedionotes_core::local_resources::LocalResourceStore, bool), vedionotes_core::domain::AppError> {
                let root = d.backend.services.app_data_root()?;
                let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                let (_entry, changed) =
                    store.add_reference_dedup(name, kind, origin, &path, note, set_active)?;
                if changed {
                    store.save(&root)?;
                }
                Ok((store, changed))
            })();
            match res {
                Ok((store, changed)) => d.emit(CoreEvent::LocalResourceActionDone {
                    store: Ok(store),
                    toast: if changed {
                        "已添加本地资源引用（不会复制或修改原文件）".into()
                    } else {
                        String::new()
                    },
                    busy_key,
                    rescan_silent: false,
                }),
                Err(e) => d.emit(CoreEvent::LocalResourceActionDone {
                    store: Err(e),
                    toast: String::new(),
                    busy_key,
                    rescan_silent: false,
                }),
            }
        });
    }

    pub fn remove_local_resource(&self, id: String) {
        let d = self.clone();
        let busy_key = Some(format!("rm:{id}"));
        self.tokio.spawn_blocking(move || {
            let res = (|| -> Result<vedionotes_core::local_resources::LocalResourceStore, vedionotes_core::domain::AppError> {
                let root = d.backend.services.app_data_root()?;
                let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                store.remove_reference(&id);
                store.save(&root)?;
                Ok(store)
            })();
            d.emit(CoreEvent::LocalResourceActionDone {
                store: res,
                toast: "已解除引用（原始外部文件未被删除或修改）".into(),
                busy_key,
                rescan_silent: true,
            });
        });
    }

    pub fn set_local_resource_active(&self, id: String) {
        let d = self.clone();
        let busy_key = Some(format!("act:{id}"));
        self.tokio.spawn_blocking(move || {
            let res = (|| -> Result<vedionotes_core::local_resources::LocalResourceStore, vedionotes_core::domain::AppError> {
                let root = d.backend.services.app_data_root()?;
                let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                store.set_active(&id)?;
                store.save(&root)?;
                Ok(store)
            })();
            d.emit(CoreEvent::LocalResourceActionDone {
                store: res,
                toast: "已切换当前使用的资源".into(),
                busy_key,
                rescan_silent: false,
            });
        });
    }

    pub fn relocate_local_resource(&self, id: String, new_path: String) {
        let d = self.clone();
        let busy_key = Some(format!("rel:{id}"));
        self.tokio.spawn_blocking(move || {
            let res = (|| -> Result<vedionotes_core::local_resources::LocalResourceStore, vedionotes_core::domain::AppError> {
                let root = d.backend.services.app_data_root()?;
                let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                store.relocate_reference(&id, &new_path)?;
                store.save(&root)?;
                Ok(store)
            })();
            d.emit(CoreEvent::LocalResourceActionDone {
                store: res,
                toast: "已修复引用路径（请点击测试可用性确认）".into(),
                busy_key,
                rescan_silent: true,
            });
        });
    }

    pub fn verify_local_resource(
        &self,
        entry: vedionotes_core::local_resources::LocalResourceEntry,
    ) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let path = entry.path.clone();
            let result = vedionotes_core::local_resources::verify_local_resource(entry).await;
            d.resource_action(move |d| {
                let store_res = (|| -> Result<vedionotes_core::local_resources::LocalResourceStore, vedionotes_core::domain::AppError> {
                    let root = d.backend.services.app_data_root()?;
                    let mut store = vedionotes_core::local_resources::LocalResourceStore::try_load(&root)?;
                    store.apply_probe_result(&path, &result)?;
                    store.save(&root)?;
                    Ok(store)
                })();
                d.emit(CoreEvent::LocalResourceVerified {
                    result,
                    store: store_res,
                });
            });
        });
    }

    pub fn run_test_transcribe(&self, req: vedionotes_core::local_resources::TestTranscribeRequest) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = vedionotes_core::local_resources::run_test_transcribe(req).await;
            d.emit(CoreEvent::TestTranscribeDone(res));
        });
    }

    pub fn save_transcription_profile(
        &self,
        profile: TranscriptionProfile,
        credential: Option<SecretInput>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::save_transcription_profile(&d.backend.services, profile, credential);
            match res {
                Ok(p) => {
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
                    d.emit(CoreEvent::Toast {
                        message: "已保存转写配置档".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    #[allow(dead_code)]
    pub fn save_summary_profile(
        &self,
        profile: SummaryProfile,
        credential: Option<SecretInput>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_summary_profile(&d.backend.services, profile, credential);
            match res {
                Ok(p) => {
                    let active_id = p.active_summary_profile_id.clone();
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
                    if let Some(id) = active_id {
                        let has = commands::has_profile_credential(
                            &d.backend.services,
                            "summary".into(),
                            id,
                        )
                        .ok();
                        d.emit(CoreEvent::CredentialPresence {
                            summary: has,
                            tts: None,
                        });
                    }
                    d.emit(CoreEvent::Toast {
                        message: "已保存总结配置档".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn set_active_profile(&self, profile_type: &'static str, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_active_profile(
                &d.backend.services,
                profile_type.to_string(),
                profile_id.clone(),
            );
            d.emit(CoreEvent::ProfilesLoaded(res));
            if profile_type == "summary" {
                let has = commands::has_profile_credential(
                    &d.backend.services,
                    "summary".into(),
                    profile_id,
                )
                .ok();
                d.emit(CoreEvent::CredentialPresence {
                    summary: has,
                    tts: None,
                });
            }
        });
    }

    pub fn set_fallback_transcription_profile(&self, profile_id: Option<String>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_fallback_transcription_profile(
                &d.backend.services,
                profile_id.clone(),
            );
            match res {
                Ok(p) => {
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
                    d.emit(CoreEvent::Toast {
                        message: if profile_id.is_some() {
                            "已设置备用转写配置档".into()
                        } else {
                            "已清除备用转写配置档".into()
                        },
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn delete_profile(&self, profile_type: &'static str, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_profile(
                &d.backend.services,
                profile_type.to_string(),
                profile_id,
            );
            d.emit(CoreEvent::ProfilesLoaded(res));
        });
    }

    pub fn test_profile(&self, profile_type: &'static str, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::test_profile(
                &d.backend.services,
                profile_type.to_string(),
                profile_id,
            )
            .await;
            d.emit(CoreEvent::ProfileTestDone(res));
        });
    }

    #[allow(dead_code)]
    pub fn discover_models(&self, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::discover_summary_models(&d.backend.services, profile_id).await;
            d.emit(CoreEvent::ModelsDiscovered(res));
        });
    }

    pub fn reveal_summary_credential(&self, profile_id: String, label: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::reveal_summary_profile_credential(
                &d.backend.services,
                profile_id,
            );
            d.emit(CoreEvent::CredentialRevealed { label, result });
        });
    }

    pub fn reveal_tts_credential(&self, provider_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::reveal_tts_credential(&d.backend.services, provider_id);
            d.emit(CoreEvent::CredentialRevealed {
                label: "TTS API Key".into(),
                result,
            });
        });
    }

    pub fn save_note_style(
        &self,
        name: String,
        desc: String,
        prompt: String,
        expected_revision: u64,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::create_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                CreateNoteStyleInput {
                    name,
                    description: desc,
                    prompt,
                    enabled: true,
                },
                expected_revision,
            );
            match res {
                Ok(state) => {
                    d.emit(CoreEvent::NoteStylesLoaded(Ok(state)));
                    d.emit(CoreEvent::Toast {
                        message: "已创建自定义笔记风格".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn update_note_style(&self, id: String, patch: UpdateNoteStylePatch, revision: u64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::update_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                patch,
                revision,
            );
            match res {
                Ok(state) => {
                    d.emit(CoreEvent::NoteStylesLoaded(Ok(state)));
                    d.emit(CoreEvent::Toast {
                        message: "已保存风格提示词修改".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn load_builtin_note_style_default(&self, id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::get_builtin_note_style_default(id.clone());
            d.emit(CoreEvent::BuiltinNoteStyleDefaultLoaded { id, result });
        });
    }

    pub fn set_note_style_enabled(&self, id: String, enabled: bool, revision: u64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_note_style_enabled(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                enabled,
                revision,
            );
            d.emit(CoreEvent::NoteStylesLoaded(res));
        });
    }

    pub fn delete_custom_style(&self, id: String, revision: u64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_custom_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                revision,
            );
            d.emit(CoreEvent::NoteStylesLoaded(res));
        });
    }

    #[allow(dead_code)]
    pub fn select_note_style(&self, id: String, revision: u64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::select_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                revision,
            );
            d.emit(CoreEvent::NoteStylesLoaded(res));
        });
    }

    pub fn restore_builtin_style(&self, id: String, revision: u64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::restore_builtin_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                revision,
            ) {
                Ok(state) => {
                    d.emit(CoreEvent::NoteStylesLoaded(Ok(state)));
                    d.emit(CoreEvent::Toast {
                        message: "已恢复内置默认提示词".into(),
                        is_error: false,
                    });
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }
}
