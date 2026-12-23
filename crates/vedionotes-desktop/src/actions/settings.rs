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

impl Dispatcher {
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
            d.emit(CoreEvent::PreferencesLoaded(res));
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
            d.emit(CoreEvent::SenseVoiceActionDone(
                res.map(|_| ()),
                "SenseVoice 组件与模型已就绪".into(),
            ));
            d.emit(CoreEvent::SenseVoiceStatusLoaded(
                commands::get_sensevoice_status(&d.backend.services),
            ));
        });
    }

    pub fn cancel_sensevoice(&self) {
        let _ = commands::cancel_sensevoice_download(&self.backend.app_state);
    }

    pub fn set_sensevoice_model(&self, model: SenseVoiceModelId) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::set_sensevoice_model(model, &d.backend.app_state, &d.backend.services);
            d.emit(CoreEvent::SenseVoiceStatusLoaded(res));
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
            d.emit(CoreEvent::SenseVoiceStatusLoaded(res));
        });
    }

    pub fn save_and_activate_catalog(
        &self,
        provider_id: String,
        model: String,
        base_url_override: Option<String>,
        api_key: String,
    ) {
        let d = self.clone();
        let cred = (!api_key.trim().is_empty()).then_some(SecretInput::Bearer { api_key });
        self.tokio.spawn_blocking(move || {
            let res = commands::save_and_activate_catalog_summary_profile(
                provider_id,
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
                    d.emit(CoreEvent::Toast {
                        message: "已保存并启用总结服务配置".into(),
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
