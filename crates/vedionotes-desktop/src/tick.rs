//! 4-phase per-frame poll loop (modeled on OpenCode v2.6.0 `tick.rs`: Ingest -> Derive -> React -> Expire).

use std::sync::mpsc::TryRecvError;

use vedionotes_core::storage_layout::StorageBootstrapStatus;

use crate::events::CoreEvent;
use crate::state::{input_source_label, AppState, Route};

/// Process all queued background events and elapsed timers without doing work at rest.
pub fn poll(s: &mut AppState, now: f64, _tx: &mut rune::Tx) -> bool {
    let mut dirty = false;
    s.now_secs = now;

    // 1. Ingest all queued CoreEvents from background tasks.
    let events: Vec<CoreEvent> = if let Some(rt) = &s.runtime {
        let mut drained = Vec::new();
        loop {
            match rt.rx.try_recv() {
                Ok(ev) => drained.push(ev),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        drained
    } else {
        Vec::new()
    };

    for event in events {
        dirty = true;
        apply_event(s, event);
    }

    // 2. Update running elapsed timer (at most once per second while active).
    if s.task.running {
        if let Some(started) = s.task.started_at {
            let secs = started.elapsed().as_secs_f64();
            if (secs - s.task.elapsed_secs).abs() >= 0.5 {
                s.task.elapsed_secs = secs;
                dirty = true;
            }
        }
    }

    // 3. Expire stale toasts (> 4.5s).
    let before = s.toasts.len();
    s.toasts.retain(|t| now - t.created_at < 4.5);
    if s.toasts.len() != before {
        dirty = true;
    }

    dirty
}

fn apply_event(s: &mut AppState, event: CoreEvent) {
    match event {
        CoreEvent::SnapshotLoaded {
            home,
            history,
            tasks,
            profiles,
            preferences,
            note_styles,
            storage,
        } => {
            if let Ok(h) = home {
                s.library.entries = h.recent_notes.clone();
                if s.library.selected_id.is_none() {
                    s.library.selected_id = h.recent_notes.first().map(|e| e.id);
                    if let (Some(id), Some(d)) = (s.library.selected_id, s.dispatcher()) {
                        s.library.selected_loading = true;
                        d.load_history_markdown(id);
                    }
                }
                s.home = Some(h);
            }
            if let Ok(hist) = history {
                s.library.history = hist;
            }
            if let Ok(t) = tasks {
                s.tasks = t;
            }
            if let Ok(p) = profiles {
                s.settings.profiles = Some(p);
            }
            if let Ok(pref) = preferences {
                s.apply_appearance(&pref);
                s.settings.preferences = Some(pref);
            }
            if let Ok(ns) = note_styles {
                s.task.selected_style_id = ns.selected_note_style_id.clone();
                s.settings.note_styles = Some(ns);
            }
            let needs_setup = matches!(
                storage.status,
                StorageBootstrapStatus::StorageSetupRequired
            );
            s.settings.storage_layout = Some(storage);
            s.storage_setup_open = needs_setup && !s.is_headless_scene;
        }
        CoreEvent::HomeAndTasksRefreshed { home, tasks } => {
            if let Ok(h) = home {
                s.home = Some(h);
            }
            if let Ok(t) = tasks {
                s.tasks = t;
            }
        }
        CoreEvent::LibraryRefreshed(res) => match res {
            Ok(snap) => {
                s.library.entries = snap.entries.clone();
                s.library.snapshot = Some(snap);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::HistoryMarkdownLoaded { id, result } => {
            if s.library.selected_id == Some(id) {
                s.library.selected_loading = false;
                match result {
                    Ok(md) => {
                        s.library.selected_markdown = Some(md);
                        s.library.selected_error = None;
                    }
                    Err(e) => {
                        s.library.selected_error = Some(e);
                    }
                }
            }
        }
        CoreEvent::HistoryDetailLoaded(res) => {
            if let Ok(entry) = res {
                if let Some(pos) = s.library.history.iter().position(|h| h.id == entry.id) {
                    s.library.history[pos] = entry;
                } else {
                    s.library.history.insert(0, entry);
                }
            }
        }
        CoreEvent::NoteChatLoaded { history_id, result } => {
            if s.active_note_chat_target() == Some(history_id) {
                match result {
                    Ok(turns) => {
                        s.qa.turns = turns;
                        s.qa.error = None;
                    }
                    Err(e) => {
                        s.qa.error = Some(e);
                    }
                }
            }
        }
        CoreEvent::NoteChatCompleted { history_id, result } => {
            s.qa.asking = false;
            match result {
                Ok(turns) => {
                    s.qa.error = None;
                    s.qa.question_input.clear();
                    s.qa.note_id = Some(history_id);
                    s.qa.turns = turns;
                    s.push_toast("问答已完成", false);
                }
                Err(e) => {
                    s.qa.error = Some(e);
                }
            }
        }
        CoreEvent::NoteActionDone { toast, error } => {
            if let Some(e) = error {
                s.push_toast(e.message, true);
            } else {
                s.push_toast(toast, false);
                s.library.pending_delete_id = None;
                s.library.renaming = false;
                if let Some(d) = s.dispatcher() {
                    d.refresh_library(
                        s.library.search_input.text.clone(),
                        s.library.favorite_only,
                    );
                    d.refresh_home_and_tasks();
                }
            }
        }
        CoreEvent::TaskRetryReady(res) => match res {
            Ok(req) => {
                s.task.local_file = None;
                match &req.source {
                    vedionotes_core::domain::InputSource::File { path } => {
                        s.task.local_file = Some(std::path::PathBuf::from(path));
                        s.task.url_input.clear();
                    }
                    other => {
                        s.task.url_input.replace_text(&input_source_label(other));
                    }
                }
                s.task.selected_style_id = req
                    .options
                    .note_style_id
                    .unwrap_or_else(|| req.options.note_style.as_str().to_string());
                s.task.enable_screenshots = req.options.include_screenshots;
                s.nav.route = Route::Create;
                s.push_toast("已回填历史任务参数，确认后即可重新提炼", false);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::TaskProgress { task_id, progress } => {
            if s.task.active_task_id.as_deref() == Some(&task_id) {
                s.task.progress = Some(progress);
            }
        }
        CoreEvent::TaskComplete { task_id, result } => {
            if s.task.active_task_id.as_deref() == Some(&task_id) {
                s.task.running = false;
                s.task.last_result_source = s.task.active_source_label.clone();
                s.task.last_result_style = s.task.selected_style_id.clone();
                s.task.last_result_template = "core_distillation".into();
                s.task.last_result = Some(result);
                s.task.last_error = None;
                s.nav.route = Route::Result;
                s.push_toast("笔记提炼完成并已保存", false);
                if let Some(d) = s.dispatcher() {
                    d.refresh_library(
                        s.library.search_input.text.clone(),
                        s.library.favorite_only,
                    );
                    d.refresh_home_and_tasks();
                }
            }
        }
        CoreEvent::TaskError { task_id, error } => {
            if s.task.active_task_id.as_deref() == Some(&task_id) {
                s.task.running = false;
                s.task.last_error = Some(error);
                s.nav.route = Route::Error;
                if let Some(d) = s.dispatcher() {
                    d.refresh_home_and_tasks();
                }
            }
        }
        CoreEvent::ProviderFallback { task_id, event } => {
            if s.task.active_task_id.as_deref() == Some(&task_id) {
                s.task.fallback_notice = Some(event);
                s.push_toast("已自动切换备用转写配置档重试", false);
            }
        }
        CoreEvent::ProfilesLoaded(res) => match res {
            Ok(p) => s.settings.profiles = Some(p),
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::CatalogLoaded(res) => {
            if let Ok(list) = res {
                if s.settings.selected_catalog_provider.is_none() {
                    if let Some(first) = list.first() {
                        s.settings.selected_catalog_provider = Some(first.id.clone());
                        s.settings.selected_catalog_model =
                            first.models.first().map(|m| m.id.clone());
                    }
                }
                s.settings.catalog = list;
            }
        }
        CoreEvent::ProfileTestDone(res) => match res {
            Ok(r) => {
                s.settings.profile_test_ok = Some(r.success);
                s.settings.profile_test_status = Some(match r.latency_ms {
                    Some(ms) => format!("{} ({ms} ms)", r.message),
                    None => r.message,
                });
            }
            Err(e) => {
                s.settings.profile_test_ok = Some(false);
                s.settings.profile_test_status = Some(e.message);
            }
        },
        CoreEvent::ModelsDiscovered(res) => match res {
            Ok(list) => {
                s.settings.discovered_models = list;
                s.push_toast("已完成模型列表发现", false);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::PreferencesLoaded(res) => match res {
            Ok(pref) => {
                s.apply_appearance(&pref);
                s.settings.preferences = Some(pref);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::NoteStylesLoaded(res) => {
            if let Ok(ns) = res {
                s.task.selected_style_id = ns.selected_note_style_id.clone();
                s.settings.note_styles = Some(ns);
            }
        }
        CoreEvent::LocalModelsLoaded(res) => {
            if let Ok(models) = res {
                s.settings.local_models = models;
            }
        }
        CoreEvent::LocalModelProgress(p) => {
            s.settings
                .local_model_progress
                .insert(p.model_id, (p.downloaded_bytes, p.total_bytes));
        }
        CoreEvent::LocalModelActionDone(res, ok_msg) => match res {
            Ok(()) => s.push_toast(ok_msg, false),
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::CudaStatusLoaded(res) => {
            if let Ok(st) = res {
                s.settings.cuda_status = Some(st);
            }
        }
        CoreEvent::CudaProgress(p) => {
            s.settings.cuda_progress = Some((p.downloaded_bytes, p.total_bytes));
        }
        CoreEvent::CudaActionDone(res, ok_msg) => {
            s.settings.cuda_progress = None;
            match res {
                Ok(()) => s.push_toast(ok_msg, false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::SenseVoiceStatusLoaded(res) => {
            if let Ok(st) = res {
                s.settings.sensevoice_status = Some(st);
            }
        }
        CoreEvent::SenseVoiceProgress(p) => {
            s.settings.sensevoice_progress_pct = Some((p.overall_percent as f32 / 100.0).clamp(0.0, 1.0));
            s.settings.sensevoice_status_msg = Some(format!(
                "正在获取 {} ({}%)",
                p.artifact_id, p.overall_percent
            ));
        }
        CoreEvent::SenseVoiceActionDone(res, ok_msg) => {
            s.settings.sensevoice_progress_pct = None;
            s.settings.sensevoice_status_msg = None;
            match res {
                Ok(()) => s.push_toast(ok_msg, false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::CapabilitiesLoaded {
            settings,
            status,
            agents,
        } => {
            if let Ok(st) = settings {
                s.settings.capabilities = Some(st);
                s.sync_capability_fields(s.nav.ai_sub_tab);
            }
            if let Ok(ss) = status {
                s.settings.capability_status = Some(ss);
            }
            s.settings.detected_agents = agents;
        }
        CoreEvent::CapabilityTestDone(name, res) => match res {
            Ok(r) => {
                s.settings.cap_test_msg.insert(name, r.message);
            }
            Err(e) => {
                s.settings.cap_test_msg.insert(name, e.message);
            }
        },
        CoreEvent::CookieStatusLoaded(status) => s.settings.cookie_status = status,
        CoreEvent::CacheUsageLoaded(res) => {
            if let Ok(c) = res {
                s.settings.cache_usage = Some(c);
            }
        }
        CoreEvent::LogsLoaded(res) => {
            if let Ok(l) = res {
                s.settings.logs = l;
            }
        }
        CoreEvent::LogTailLoaded(res) => match res {
            Ok(tail) => s.settings.log_tail = Some(tail),
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::AboutLoaded(res) => {
            if let Ok(a) = res {
                s.settings.about = Some(a);
            }
        }
        CoreEvent::UpdateChecked(res) => {
            s.settings.checking_update = false;
            match res {
                Ok(info) => {
                    s.settings.update_error = None;
                    s.settings.update_info = Some(info);
                }
                Err(e) => s.settings.update_error = Some(e.message),
            }
        }
        CoreEvent::StorageLayoutLoaded(layout) => s.settings.storage_layout = Some(layout),
        CoreEvent::StorageMigrationPlan(res) => match res {
            Ok(plan) => s.settings.migration_plan = plan,
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::StorageMigrationProgress(p) => s.settings.migration_progress = Some(p),
        CoreEvent::StorageMigrationFinished(res) => match res {
            Ok(()) => {
                s.settings.migration_progress = None;
                s.push_toast("存储目录迁移完成，重启后生效", false);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::NotesChanged(_, note_id) => {
            if let Some(id) = note_id {
                if s.library.selected_id.is_none() {
                    s.library.selected_id = Some(id);
                }
            }
            if let Some(d) = s.dispatcher() {
                d.refresh_library(
                    s.library.search_input.text.clone(),
                    s.library.favorite_only,
                );
                d.refresh_home_and_tasks();
            }
        }
        CoreEvent::NoteStylesChanged(ns) => s.settings.note_styles = Some(ns),
        CoreEvent::Toast { message, is_error } => s.push_toast(message, is_error),
        CoreEvent::ExportDone(res) => match res {
            Ok(path) => s.push_toast(format!("已导出至 {path}"), false),
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::CopyDone(res) => match res {
            Ok(path) => s.push_toast(format!("已另存为 {path}"), false),
            Err(e) => s.push_toast(e.message, true),
        },
    }
}
