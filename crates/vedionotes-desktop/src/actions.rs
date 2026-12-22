//! Off-thread native Rust actions dispatching directly into `vedionotes-core`
//! without IPC or WebView serialization.

use std::sync::mpsc::Sender;
use std::sync::Arc;

use rune::Waker;
use vedionotes_core::app_update;
use vedionotes_core::capability_store::{
    ImageConfig, LocalAgentConfig, RerankConfig, TtsConfig, VectorConfig, WebSearchConfig,
};
use vedionotes_core::commands;
use vedionotes_core::cuda_runtime::LocalComputeMode;
use vedionotes_core::data_management::{
    AppearancePreferences, AppearanceTheme, CacheCategory, ExportFormat, ExportPreferences,
    LogLevel,
};
use vedionotes_core::domain::{
    AppError, InputSource, SecretInput, SenseVoiceLanguage, TaskOptions, TranscriptionMode,
};
use vedionotes_core::history_store::{LibraryQuery, LibrarySort};
use vedionotes_core::note_styles::{CreateNoteStyleInput, UpdateNoteStylePatch};
use vedionotes_core::profiles::{SummaryProfile, TranscriptionProfile};
use vedionotes_core::sensevoice_models::SenseVoiceModelId;
use vedionotes_core::storage_migration::StorageCategory;
use vedionotes_core::BackendRuntime;

use crate::events::CoreEvent;
use crate::theme::DensityMode;

/// Dispatch helper owning the sender/waker stored inside a lightweight cloneable bridge.
#[derive(Clone)]
pub struct Dispatcher {
    pub backend: Arc<BackendRuntime>,
    pub tokio: Arc<tokio::runtime::Runtime>,
    pub tx: Sender<CoreEvent>,
    pub waker: Waker,
}

impl Dispatcher {
    fn emit(&self, event: CoreEvent) {
        if self.tx.send(event).is_ok() {
            (self.waker)();
        }
    }

    pub fn load_initial_snapshot(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let svc = &d.backend.services;
            let home = commands::get_home_snapshot(svc);
            let history = commands::list_history(svc);
            let tasks = commands::list_task_records(svc, String::new());
            let profiles = commands::get_profiles(svc);
            let preferences = commands::get_preferences(svc);
            let note_styles = commands::list_note_styles(svc);
            let storage = commands::get_storage_layout(&d.backend.storage);
            d.emit(CoreEvent::SnapshotLoaded {
                home,
                history,
                tasks,
                profiles,
                preferences,
                note_styles,
                storage,
            });
            // Load secondary panels asynchronously so Frame 1 stays fast.
            let catalog = commands::get_summary_provider_catalog();
            d.emit(CoreEvent::CatalogLoaded(catalog));
            d.emit(CoreEvent::LocalModelsLoaded(commands::list_local_models(svc)));
            d.emit(CoreEvent::CudaStatusLoaded(commands::get_cuda_runtime_status(svc)));
            d.emit(CoreEvent::SenseVoiceStatusLoaded(
                commands::get_sensevoice_status(svc),
            ));
            let cookies = commands::get_download_cookie_status(svc).ok();
            d.emit(CoreEvent::CookieStatusLoaded(cookies));
            d.emit(CoreEvent::AboutLoaded(commands::get_about_snapshot(svc)));
            d.emit(CoreEvent::CacheUsageLoaded(commands::get_cache_usage(svc)));
            d.emit(CoreEvent::LogsLoaded(commands::list_logs(svc)));
            d.emit(CoreEvent::CapabilitiesLoaded {
                settings: commands::get_capability_settings(svc),
                status: commands::get_capability_status(svc),
                agents: commands::detect_local_agents(svc).unwrap_or_default(),
            });
        });
    }

    pub fn refresh_home_and_tasks(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let svc = &d.backend.services;
            d.emit(CoreEvent::HomeAndTasksRefreshed {
                home: commands::get_home_snapshot(svc),
                tasks: commands::list_task_records(svc, String::new()),
            });
        });
    }

    pub fn refresh_library(&self, query_text: String, favorite_only: bool) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let query = LibraryQuery {
                text: query_text.trim().to_string(),
                favorite: favorite_only.then_some(true),
                tag: None,
                sort: LibrarySort::Newest,
                limit: 200,
                offset: 0,
            };
            let result = commands::search_library(&d.backend.services, query);
            d.emit(CoreEvent::LibraryRefreshed(result));
        });
    }

    pub fn load_history_markdown(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::get_history_markdown(&d.backend.services, id);
            d.emit(CoreEvent::HistoryMarkdownLoaded { id, result });
        });
    }

    pub fn load_history_conversation(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let result = commands::list_history_conversation(&d.backend.services, id);
            d.emit(CoreEvent::NoteChatLoaded {
                history_id: id,
                result,
            });
        });
    }

    #[allow(dead_code)]
    pub fn load_history_detail(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::get_history(&d.backend.services, id) {
                Ok(Some(entry)) => d.emit(CoreEvent::HistoryDetailLoaded(Ok(entry))),
                Ok(None) => d.emit(CoreEvent::HistoryDetailLoaded(Err(AppError::new(
                    "history_not_found",
                    "未找到该历史记录。",
                    "请刷新笔记库。",
                )))),
                Err(e) => d.emit(CoreEvent::HistoryDetailLoaded(Err(e))),
            }
        });
    }

    pub fn set_note_favorite(&self, id: i64, favorite: bool) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_note_favorite(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                favorite,
            );
            d.emit(CoreEvent::NoteActionDone {
                toast: if favorite {
                    "已收藏笔记".into()
                } else {
                    "已取消收藏".into()
                },
                error: res.err(),
            });
        });
    }

    pub fn rename_note(&self, id: i64, new_title: String, revision: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::rename_note(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                new_title,
                revision,
            );
            d.emit(CoreEvent::NoteActionDone {
                toast: "已重命名笔记".into(),
                error: res.err(),
            });
        });
    }

    pub fn delete_history(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_history(d.backend.events.clone(), &d.backend.services, id);
            d.emit(CoreEvent::NoteActionDone {
                toast: "已删除笔记".into(),
                error: res.err(),
            });
        });
    }

    pub fn retry_task_record(&self, id: i64) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::retry_task_record(&d.backend.services, id);
            d.emit(CoreEvent::TaskRetryReady(res));
        });
    }

    pub fn ask_note(&self, id: i64, question: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::ask_history_note(&d.backend.services, id, question).await;
            d.emit(CoreEvent::NoteChatCompleted {
                history_id: id,
                result: res,
            });
        });
    }

    pub fn start_distillation(
        &self,
        task_id: String,
        source: InputSource,
        transcription_profile_id: String,
        summary_profile_id: String,
        options: TaskOptions,
    ) {
        let d = self.clone();
        let tid = task_id.clone();
        self.tokio.spawn(async move {
            if let Err(err) = commands::start_distillation(
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.services,
                task_id,
                source,
                transcription_profile_id,
                summary_profile_id,
                Some(options),
            )
            .await
            {
                d.emit(CoreEvent::TaskError {
                    task_id: tid,
                    error: err,
                });
            }
        });
    }

    pub fn cancel_distillation(&self, task_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let _ = commands::cancel_distillation(&d.backend.app_state, task_id).await;
        });
    }

    pub fn save_appearance(&self, dark_mode: Option<bool>, density: DensityMode, reduced: bool) {
        let d = self.clone();
        let theme = match dark_mode {
            Some(true) => AppearanceTheme::Dark,
            Some(false) => AppearanceTheme::Light,
            None => AppearanceTheme::System,
        };
        self.tokio.spawn_blocking(move || {
            let res = commands::save_appearance_preferences(
                AppearancePreferences {
                    theme,
                    compact_density: density == DensityMode::Compact,
                    reduced_motion: reduced,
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
            d.emit(CoreEvent::CudaStatusLoaded(commands::get_cuda_runtime_status(
                &d.backend.services,
            )));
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
            d.emit(CoreEvent::CudaStatusLoaded(commands::get_cuda_runtime_status(
                &d.backend.services,
            )));
        });
    }

    pub fn delete_cuda(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::delete_cuda_runtime(&d.backend.app_state, &d.backend.services);
            d.emit(CoreEvent::CudaActionDone(res, "已移除 CUDA 运行时".into()));
            d.emit(CoreEvent::CudaStatusLoaded(commands::get_cuda_runtime_status(
                &d.backend.services,
            )));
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
        api_key: String,
    ) {
        let d = self.clone();
        let cred = (!api_key.trim().is_empty()).then_some(SecretInput::Bearer { api_key });
        self.tokio.spawn_blocking(move || {
            let res = commands::save_and_activate_catalog_summary_profile(
                provider_id,
                model,
                None,
                cred,
                &d.backend.services,
            );
            match res {
                Ok(p) => {
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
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

    #[allow(dead_code)]
    pub fn save_summary_profile(
        &self,
        profile: SummaryProfile,
        credential: Option<SecretInput>,
    ) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_summary_profile(&d.backend.services, profile, credential);
            d.emit(CoreEvent::ProfilesLoaded(res));
        });
    }

    pub fn set_active_profile(&self, profile_type: &'static str, profile_id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::set_active_profile(
                &d.backend.services,
                profile_type.to_string(),
                profile_id,
            );
            d.emit(CoreEvent::ProfilesLoaded(res));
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

    pub fn save_vector_capability(&self, cfg: VectorConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_vector_config(&d.backend.services, cfg, cred) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "向量能力配置已保存".into(),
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

    pub fn save_rerank_capability(&self, cfg: RerankConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_rerank_config(&d.backend.services, cfg, cred) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "重排能力配置已保存".into(),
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

    pub fn save_web_search_capability(&self, cfg: WebSearchConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_web_search_config(&d.backend.services, cfg, cred) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "联网搜索配置已保存".into(),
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

    pub fn save_tts_capability(&self, cfg: TtsConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_tts_config(&d.backend.services, cfg, cred) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "TTS 语音合成配置已保存".into(),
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

    pub fn save_image_capability(&self, cfg: ImageConfig, cred: Option<SecretInput>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_image_config(&d.backend.services, cfg, cred) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "图像生成配置已保存".into(),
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

    pub fn save_local_agent_capability(&self, cfg: LocalAgentConfig) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_local_agent_config(&d.backend.services, cfg) {
                Ok(_) => {
                    d.emit(CoreEvent::CapabilitiesLoaded {
                        settings: commands::get_capability_settings(&d.backend.services),
                        status: commands::get_capability_status(&d.backend.services),
                        agents: commands::detect_local_agents(&d.backend.services)
                            .unwrap_or_default(),
                    });
                    d.emit(CoreEvent::Toast {
                        message: "本地智能体配置已保存".into(),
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

    pub fn test_capability(&self, kind: &'static str) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = match kind {
                "vector" => commands::test_vector_config(&d.backend.services).await,
                "rerank" => commands::test_rerank_config(&d.backend.services).await,
                "web_search" => commands::test_web_search_config(&d.backend.services).await,
                "tts" => commands::test_tts_config(&d.backend.services).await,
                "image" => commands::test_image_config(&d.backend.services).await,
                _ => commands::test_local_agent_config(&d.backend.services),
            };
            d.emit(CoreEvent::CapabilityTestDone(kind.to_string(), res));
        });
    }

    pub fn save_note_style(&self, name: String, desc: String, prompt: String, expected_revision: u64) {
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

    #[allow(dead_code)]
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
            d.emit(CoreEvent::NoteStylesLoaded(res));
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
            let _ = commands::restore_builtin_note_style(
                d.backend.events.clone(),
                &d.backend.services,
                id,
                revision,
            );
            d.emit(CoreEvent::NoteStylesLoaded(commands::list_note_styles(
                &d.backend.services,
            )));
        });
    }

    pub fn save_cookie(&self, platform: String, cookie: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::save_download_cookie(platform, cookie, &d.backend.services);
            match res {
                Ok(()) => {
                    let status = commands::get_download_cookie_status(&d.backend.services).ok();
                    d.emit(CoreEvent::CookieStatusLoaded(status));
                    d.emit(CoreEvent::Toast {
                        message: "Cookie 已安全保存至系统凭据库".into(),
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

    pub fn delete_cookie(&self, platform: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let _ = commands::delete_download_cookie(platform, &d.backend.services);
            let status = commands::get_download_cookie_status(&d.backend.services).ok();
            d.emit(CoreEvent::CookieStatusLoaded(status));
            d.emit(CoreEvent::Toast {
                message: "已删除该平台 Cookie".into(),
                is_error: false,
            });
        });
    }

    pub fn save_export_preferences(&self, prefs: ExportPreferences) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::save_export_preferences(prefs, &d.backend.services) {
                Ok(_) => d.emit(CoreEvent::Toast {
                    message: "导出偏好已保存".into(),
                    is_error: false,
                }),
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn set_export_dir(&self, dir: Option<String>) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::set_markdown_output_dir(&d.backend.services, dir) {
                Ok(p) => {
                    d.emit(CoreEvent::PreferencesLoaded(Ok(p)));
                    d.emit(CoreEvent::Toast {
                        message: "默认保存目录已更新".into(),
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

    pub fn export_note(&self, title: String, markdown: String, format: ExportFormat) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::export_note(title, markdown, format, &d.backend.services);
            d.emit(CoreEvent::ExportDone(res));
        });
    }

    pub fn copy_result_file(&self, src: String, dst: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::copy_markdown_result(src, dst);
            d.emit(CoreEvent::CopyDone(res));
        });
    }

    pub fn clear_cache(&self, category: CacheCategory) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::clear_cache(category, &d.backend.app_state, &d.backend.services) {
                Ok(res) => {
                    d.emit(CoreEvent::Toast {
                        message: format!(
                            "已清理 {} 个文件（释放 {:.1} MB）",
                            res.removed_files,
                            res.removed_bytes as f64 / 1024.0 / 1024.0
                        ),
                        is_error: false,
                    });
                    d.emit(CoreEvent::CacheUsageLoaded(commands::get_cache_usage(
                        &d.backend.services,
                    )));
                }
                Err(e) => d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                }),
            }
        });
    }

    pub fn load_log_tail(&self, id: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::read_log(id, None, &d.backend.services);
            d.emit(CoreEvent::LogTailLoaded(res));
        });
    }

    pub fn clear_logs(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let _ = commands::clear_logs(&d.backend.app_state, &d.backend.services);
            d.emit(CoreEvent::LogsLoaded(commands::list_logs(&d.backend.services)));
            d.emit(CoreEvent::Toast {
                message: "日志已清空".into(),
                is_error: false,
            });
        });
    }

    pub fn set_log_level(&self, level: LogLevel) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let _ = commands::set_log_level(level, &d.backend.services);
            d.emit(CoreEvent::Toast {
                message: format!("日志级别已切换为 {level:?}"),
                is_error: false,
            });
        });
    }

    pub fn check_for_update(&self) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = app_update::check_for_update().await;
            d.emit(CoreEvent::UpdateChecked(res));
        });
    }

    pub fn open_dir(&self, kind: &'static str) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = match kind {
                "app_data" => {
                    commands::open_app_data_directory(d.backend.events.clone(), &d.backend.services)
                }
                "export" => {
                    commands::open_export_directory(d.backend.events.clone(), &d.backend.services)
                }
                "log" => {
                    commands::open_log_directory(d.backend.events.clone(), &d.backend.services)
                }
                _ => commands::open_documentation(d.backend.events.clone(), &d.backend.services),
            };
            if let Err(e) = res {
                d.emit(CoreEvent::Toast {
                    message: e.message,
                    is_error: true,
                });
            }
        });
    }

    pub fn plan_storage_migration(&self, target_dir: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::plan_storage_migration(
                StorageCategory::AllLegacy,
                target_dir,
                &d.backend.app_state,
                &d.backend.storage,
            )
            .map(Some);
            d.emit(CoreEvent::StorageMigrationPlan(res));
        });
    }

    pub fn execute_storage_migration(&self, migration_id: String) {
        let d = self.clone();
        self.tokio.spawn(async move {
            let res = commands::execute_storage_migration(
                migration_id,
                d.backend.events.clone(),
                &d.backend.app_state,
                &d.backend.storage,
            )
            .await;
            d.emit(CoreEvent::StorageMigrationFinished(res));
        });
    }

    pub fn initialize_storage_layout(&self, root: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::initialize_storage_layout(
                root,
                d.backend.events.clone(),
                &d.backend.storage,
            ) {
                Ok(()) => {
                    let layout = commands::get_storage_layout(&d.backend.storage);
                    d.emit(CoreEvent::StorageLayoutLoaded(layout));
                    d.emit(CoreEvent::Toast {
                        message: "存储目录已初始化，重启应用后全面生效".into(),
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
