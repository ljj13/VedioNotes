//! Data management, cookies, cache, logs, export defaults, and storage migration actions.

use vedionotes_core::commands;
use vedionotes_core::data_management::{CacheCategory, ExportPreferences, LogLevel};
use vedionotes_core::storage_migration::StorageCategory;

use super::Dispatcher;
use crate::events::CoreEvent;

impl Dispatcher {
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

    pub fn restore_export_preferences(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::restore_export_preferences(&d.backend.services);
            d.emit(CoreEvent::ExportPreferencesRestored(res));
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

    pub fn refresh_cache_and_logs(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            d.emit(CoreEvent::CacheUsageLoaded(commands::get_cache_usage(
                &d.backend.services,
            )));
            d.emit(CoreEvent::LogsLoaded(commands::list_logs(
                &d.backend.services,
            )));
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
            match commands::clear_logs(&d.backend.app_state, &d.backend.services) {
                Ok(_) => {
                    d.emit(CoreEvent::LogsLoaded(commands::list_logs(
                        &d.backend.services,
                    )));
                    d.emit(CoreEvent::Toast {
                        message: "日志已清空".into(),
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

    pub fn set_log_level(&self, level: LogLevel) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            match commands::set_log_level(level, &d.backend.services) {
                Ok(saved) => {
                    let prefs = commands::get_preferences(&d.backend.services);
                    d.emit(CoreEvent::PreferencesLoaded(prefs));
                    d.emit(CoreEvent::Toast {
                        message: format!("日志级别已切换为 {saved:?}"),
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

    pub fn load_legacy_storage_migration(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res =
                commands::get_legacy_storage_migration(&d.backend.app_state, &d.backend.storage);
            d.emit(CoreEvent::LegacyStorageMigrationLoaded(res));
        });
    }

    pub fn plan_storage_migration(&self, category: StorageCategory, target_dir: String) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::plan_storage_migration(
                category,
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

    pub fn cancel_storage_migration(&self) {
        let d = self.clone();
        self.tokio.spawn_blocking(move || {
            let res = commands::cancel_storage_migration(&d.backend.storage);
            d.emit(CoreEvent::StorageMigrationCancelled(res));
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
