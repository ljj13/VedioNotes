//! Off-thread native Rust actions dispatching directly into `vedionotes-core`
//! without IPC or WebView serialization.

pub mod capabilities;
pub mod notes;
pub mod settings;
pub mod storage;
pub mod tasks;

use std::sync::mpsc::Sender;
use std::sync::Arc;

use rune::Waker;
use vedionotes_core::app_update;
use vedionotes_core::commands;
use vedionotes_core::BackendRuntime;

use crate::events::CoreEvent;

/// Dispatch helper owning the sender/waker stored inside a lightweight cloneable bridge.
#[derive(Clone)]
pub struct Dispatcher {
    pub backend: Arc<BackendRuntime>,
    pub tokio: Arc<tokio::runtime::Runtime>,
    pub tx: Sender<CoreEvent>,
    pub waker: Waker,
}

impl Dispatcher {
    pub(crate) fn emit(&self, event: CoreEvent) {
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

            let active_summary_id = profiles
                .as_ref()
                .ok()
                .and_then(|p| p.active_summary_profile_id.clone());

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
            d.emit(CoreEvent::ModelServicesLoaded(
                commands::load_model_services_snapshot(svc),
            ));
            d.emit(CoreEvent::LocalModelsLoaded(commands::list_local_models(svc)));
            d.emit(CoreEvent::CudaStatusLoaded(commands::get_cuda_runtime_status(svc)));
            d.emit(CoreEvent::SenseVoiceStatusLoaded(
                commands::get_sensevoice_status(svc),
            ));
            let lr_res = svc.app_data_root().map(|root| {
                let mut store = vedionotes_core::local_resources::LocalResourceStore::load(&root);
                store.refresh_statuses();
                store.sync_global_overrides();
                store
            });
            d.emit(CoreEvent::LocalResourcesLoaded(lr_res));
            let cookies = commands::get_download_cookie_status(svc).ok();
            d.emit(CoreEvent::CookieStatusLoaded(cookies));
            d.emit(CoreEvent::AboutLoaded(commands::get_about_snapshot(svc)));
            d.emit(CoreEvent::CacheUsageLoaded(commands::get_cache_usage(svc)));
            d.emit(CoreEvent::LogsLoaded(commands::list_logs(svc)));

            let cap_settings = commands::get_capability_settings(svc);
            let tts_provider_id = cap_settings
                .as_ref()
                .ok()
                .map(|c| c.tts.provider_id.clone())
                .unwrap_or_else(|| "tts-default".into());
            d.emit(CoreEvent::CapabilitiesLoaded {
                settings: cap_settings,
                status: commands::get_capability_status(svc),
                agents: commands::detect_local_agents(svc).unwrap_or_default(),
            });

            let summary_has = active_summary_id.and_then(|id| {
                commands::has_profile_credential(svc, "summary".into(), id).ok()
            });
            let tts_has =
                commands::has_profile_credential(svc, "capability_tts".into(), tts_provider_id)
                    .ok();
            d.emit(CoreEvent::CredentialPresence {
                summary: summary_has,
                tts: tts_has,
            });

            let legacy_storage =
                commands::get_legacy_storage_migration(&d.backend.app_state, &d.backend.storage);
            d.emit(CoreEvent::LegacyStorageMigrationLoaded(legacy_storage));

            if let Ok(needed) = commands::get_migration_state(svc) {
                d.emit(CoreEvent::LegacyCredentialMigrationChecked(needed));
            }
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

    pub fn complete_legacy_migration(&self, confirmed: bool) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::complete_migration(&d.backend.services, confirmed) {
                Ok(p) => {
                    d.emit(CoreEvent::ProfilesLoaded(Ok(p)));
                    d.emit(CoreEvent::LegacyCredentialMigrationChecked(false));
                    d.emit(CoreEvent::Toast {
                        message: if confirmed {
                            "旧版凭据迁移已完成".into()
                        } else {
                            "已忽略旧版凭据迁移提示".into()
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
}
