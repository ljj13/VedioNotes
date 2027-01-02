//! 4-phase per-frame poll loop (modeled on OpenCode v2.6.0 `tick.rs`: Ingest -> Derive -> React -> Expire).

use std::sync::mpsc::TryRecvError;

use vedionotes_core::storage_layout::StorageBootstrapStatus;

use crate::events::CoreEvent;
use crate::state::{input_source_label, AppState, Route};

/// Process all queued background events and elapsed timers without doing work at rest.
pub fn poll(s: &mut AppState, now: f64, tx: &mut rune::Tx) -> bool {
    let mut dirty = false;
    s.now_secs = now;
    if let Some(lab) = &mut s.glass_lab {
        return !s.nav.reduce_motion && lab.advance(now, tx);
    }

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
    // One deadline for the next expiry, even when no further input arrives.
    if let Some(toast) = s.toasts.first() {
        tx.wake_at(toast.created_at + 4.5);
    }
    if s.toasts.len() != before {
        dirty = true;
    }

    dirty
}

fn apply_note_styles(s: &mut AppState, ns: vedionotes_core::note_styles::NoteStylesState) {
    if s.settings.note_styles.as_ref().is_some_and(|old| old.revision > ns.revision) {
        return;
    }
    // Saving a prompt or another preference must not replace a valid draft style.
    if !ns.styles.iter().any(|style| style.enabled && s.task.style_matches(&style.id)) {
        s.task.selected_style_id = ns.selected_note_style_id.clone();
    }
    s.settings.note_styles = Some(ns);
}

pub(crate) fn apply_event(s: &mut AppState, event: CoreEvent) {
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
            s.home_error = home.as_ref().err().map(|e| e.message.clone());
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
                s.refresh_credentials();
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
            s.home_error = home.as_ref().err().map(|e| e.message.clone());
            if let Ok(h) = home {
                s.home = Some(h);
            }
            if let Ok(t) = tasks {
                s.tasks = t;
            }
        }
        CoreEvent::TasksRefreshed(res) => match res {
            Ok(list) => s.tasks = list,
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::LibraryRefreshed(res) => match res {
            Ok(snap) => {
                s.library.entries = snap.entries.clone();
                s.library.snapshot = Some(snap);
                let waker = s.runtime.as_ref().map(|r| r.dispatcher.waker.clone());
                s.library.preload_selected_screenshots(waker);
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
        CoreEvent::NoteOpened { id, result } => {
            if s.library.selected_id == Some(id) {
                s.library.opened_entry = result.as_ref().ok().cloned();
            }
            if let Ok(updated) = result {
                if let Some(pos) = s.library.entries.iter().position(|e| e.id == id) {
                    s.library.entries[pos] = updated;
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
                s.library.editing_tags = false;
                s.refresh_library_now();
                if let Some(d) = s.dispatcher() {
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
                s.task.last_result_style = s.task.active_style_id.clone();
                s.task.last_result_template = "core_distillation".into();
                s.task.last_result = Some(result);
                s.task.last_error = None;
                s.nav.route = Route::Result;
                s.push_toast("笔记提炼完成并已保存", false);
                s.refresh_library_now();
                if let Some(d) = s.dispatcher() {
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
            Ok(p) => {
                s.settings.profiles = Some(p);
                s.refresh_credentials();
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::CatalogLoaded(res) => match res {
            Ok(list) => s.settings.catalog = list,
            Err(e) => s.push_toast(format!("读取服务商预设失败：{}", e.message), true),
        },
        CoreEvent::ModelServicesLoaded(res) => match res {
            Ok(snap) => {
                s.settings.model_service_prefs = snap.prefs;
                s.settings.model_cache = snap.cache;
                s.settings.provider_has_cred = snap.has_credentials;
                s.settings.resolved_cache_keys = snap.resolved_cache_keys;
                s.settings.resolved_scope_keys = snap.resolved_scope_keys;
                for w in snap.warnings {
                    s.push_toast(w, true);
                }
                if s.settings.selected_catalog_provider.is_none() {
                    crate::views::settings::ai::llm::restore_provider_form(s);
                }
            }
            Err(e) => s.push_toast(format!("加载模型服务状态失败：{}", e.message), true),
        },
        CoreEvent::ProviderModelsFetched(res) => {
            if res.request_id < s.settings.discovery_request_id
                || s.settings.selected_catalog_provider.as_deref() != Some(res.provider_id.as_str())
            {
                return;
            }
            s.settings.provider_models_loading = false;
            s.settings.provider_cache_from_disk = res.from_cache;
            s.settings.provider_cache_stale = res.stale;
            s.settings.provider_last_fetched_secs = res.fetched_at_epoch_secs;
            if !res.cache_key.is_empty() {
                s.settings
                    .resolved_cache_keys
                    .insert(res.provider_id.clone(), res.cache_key.clone());
                s.settings
                    .resolved_cache_keys
                    .insert(res.profile_id.clone(), res.cache_key.clone());
            }
            if !res.scope_key.is_empty() {
                s.settings
                    .resolved_scope_keys
                    .insert(res.provider_id.clone(), res.scope_key.clone());
                s.settings
                    .resolved_scope_keys
                    .insert(res.profile_id.clone(), res.scope_key.clone());
            }
            s.settings.provider_unsupported_or_update(&res);
            s.settings.provider_live_models = res.models.clone();

            // Never auto-select an incompatible model (e.g. mimo-v2-tts, ASR, embedding).
            let current_valid = s
                .settings
                .selected_catalog_model
                .as_deref()
                .map(|cur| !cur.trim().is_empty())
                .unwrap_or(false);
            if !current_valid {
                if let Some(safe) =
                    vedionotes_core::model_services::pick_default_summary_model(&res.models)
                {
                    s.settings.selected_catalog_model = Some(safe.id.clone());
                }
            }

            if !res.from_cache {
                if let Some(err) = &res.error {
                    if !res.unsupported {
                        s.push_toast(err.clone(), true);
                    }
                } else {
                    let suffix = if res.deduplicated { "（复用并发请求）" } else { "" };
                    s.push_toast(format!("已获取 {} 个模型{suffix}", res.models.len()), false);
                }
            }
        }
        CoreEvent::ProviderCacheUpdated(res) => match res {
            Ok(cache) => {
                s.settings.model_cache = cache;
                if let Some(pid) = s.settings.selected_catalog_provider.clone() {
                    let lookup = s
                        .settings
                        .selected_profile_id
                        .as_deref()
                        .unwrap_or(&pid);
                    let eff_base = s
                        .settings
                        .model_service_prefs
                        .all_providers()
                        .into_iter()
                        .find(|p| p.id == pid)
                        .map(|p| s.settings.model_service_prefs.effective_base_url(&p))
                        .unwrap_or_default();
                    let scope = s
                        .settings
                        .resolved_scope_keys
                        .get(lookup)
                        .or_else(|| s.settings.resolved_scope_keys.get(&pid))
                        .cloned()
                        .unwrap_or_else(|| {
                            vedionotes_core::model_services::manual_scope_key(&pid, &eff_base)
                        });
                    let key = s
                        .settings
                        .resolved_cache_keys
                        .get(lookup)
                        .or_else(|| s.settings.resolved_cache_keys.get(&pid))
                        .cloned()
                        .unwrap_or_default();
                    let mut merged = s.settings.model_cache.merged_models(&key, &scope);
                    for m in &s.settings.provider_live_models {
                        if m.source == vedionotes_core::model_services::ModelSource::Remote
                            && !merged.iter().any(|x| x.id == m.id)
                        {
                            let mut item = m.clone();
                            item.capability_override = s
                                .settings
                                .model_cache
                                .capability_overrides
                                .get(&format!("{scope}:{}", item.id))
                                .copied();
                            merged.push(item);
                        }
                    }
                    s.settings.provider_live_models = merged;
                }
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::ProviderCredSaved {
            provider_id,
            result,
        } => match result {
            Ok(has) => {
                if has {
                    s.settings.provider_has_cred.insert(provider_id);
                }
                s.refresh_credentials();
                s.push_toast("已保存服务商凭据与地址", false);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::ConnectionTestDone { request_id, result } => {
            if s.settings.connection_test_id == request_id {
                s.settings.connection_testing = false;
                let message = match result.latency_ms {
                    Some(ms) => format!("{} ({ms} ms)", result.message),
                    None => result.message,
                };
                s.settings.connection_status = Some((result.success, message));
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
        CoreEvent::CredentialPresence { check, summary, asr } => {
            if check == s.settings.credential_check {
                s.settings.has_active_summary_cred = summary;
                s.settings.has_active_asr_cred = asr;
            }
        }
        CoreEvent::TtsCredentialPresence(has) => s.settings.has_tts_cred = has,
        CoreEvent::SetupSaved(target) => {
            let pending = match target {
                crate::state::SetupTarget::Summary => &mut s.settings.summary_saves,
                crate::state::SetupTarget::Transcription => &mut s.settings.asr_saves,
                crate::state::SetupTarget::Style => return,
            };
            *pending = pending.saturating_sub(1);
        }
        CoreEvent::CredentialRevealed { label, result } => match result {
            Ok(val) => {
                s.settings.revealed_secret_label = Some(label);
                s.settings.revealed_secret_value = Some(val);
            }
            Err(e) => {
                s.settings.clear_revealed_secret();
                s.push_toast(e.message, true);
            }
        },
        CoreEvent::PreferencesLoaded(res) => match res {
            Ok(pref) => {
                s.apply_appearance(&pref);
                s.settings.preferences = Some(pref);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::ExportPreferencesRestored(res) => match res {
            Ok(exp) => {
                s.settings.export_format = exp.format;
                s.settings.export_include_screenshots = exp.include_screenshots;
                s.settings.export_include_subtitles = exp.include_subtitles;
                s.settings.export_include_metadata = exp.include_source_metadata;
                s.settings.export_include_logs = exp.include_diagnostic_log;
                s.push_toast("导出偏好已恢复默认", false);
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::NoteStylesLoaded(res) => {
            s.settings.style_saves = s.settings.style_saves.saturating_sub(1);
            match res {
                Ok(ns) => apply_note_styles(s, ns),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::BuiltinNoteStyleDefaultLoaded { id, result } => match result {
            Ok(def) => {
                if s.settings.editing_prompt_id.as_deref() == Some(id.as_str()) {
                    s.settings.prompt_name_input.replace_text(&def.name);
                    s.settings.prompt_desc_input.replace_text(&def.description);
                    s.settings.prompt_body_input.replace_text(&def.prompt);
                    s.push_toast("已载入内置默认提示词（点击保存生效）", false);
                }
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::LocalModelsLoaded(res) => match res {
            Ok(models) => {
                s.settings.local_models_loaded = true;
                s.settings.local_models = models;
                s.settings.local_model_progress.retain(|id, _| {
                    !s.settings.local_models.iter().any(|m| &m.id == id
                        && m.state == vedionotes_core::local_models::LocalModelState::Ready)
                });
            }
            Err(e) => s.push_toast(format!("读取本地 Whisper 模型状态失败：{}", e.message), true),
        },
        CoreEvent::LocalModelProgress(p) => {
            s.settings
                .local_model_progress
                .insert(p.model_id, (p.downloaded_bytes, p.total_bytes));
        }
        CoreEvent::LocalModelActionDone(res, ok_msg) => {
            s.settings.local_model_progress.clear();
            match res {
                Ok(()) => s.push_toast(ok_msg, false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::CudaStatusLoaded(res) => match res {
            Ok(st) => s.settings.cuda_status = Some(st),
            Err(e) => s.push_toast(format!("读取 CUDA 状态失败：{}", e.message), true),
        },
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
        CoreEvent::SenseVoiceStatusLoaded(res) => match res {
            Ok(st) => {
                s.settings.sensevoice_status = Some(st);
                s.settings.sensevoice_error = None;
            }
            Err(e) => {
                s.settings.sensevoice_error = Some(e.message.clone());
                s.push_toast(format!("SenseVoice 操作失败：{}", e.message), true);
            }
        },
        CoreEvent::SenseVoiceSelectionSaved(model, result) => {
            s.settings.sensevoice_saving = false;
            let requested = s.current_sensevoice_model();
            match result {
                Ok(status) => {
                    s.settings.sensevoice_status = Some(status);
                    if let Some(prefs) = &mut s.settings.preferences {
                        prefs.sensevoice_model = model;
                    }
                    if requested == model {
                        s.push_toast(format!("已保存 SenseVoice 首选模型 {}", model.as_str()), false);
                    }
                }
                Err(error) if requested == model => {
                    s.settings.sensevoice_preferred_model = None;
                    s.settings.sensevoice_error = Some(error.message.clone());
                    s.push_toast(format!("未保存模型选择：{}", error.message), true);
                }
                Err(_) => {}
            }
            if requested != model {
                s.select_sensevoice_model(requested);
            }
        }
        CoreEvent::SenseVoiceProgress(p) => {
            s.settings.sensevoice_downloading_model = Some(p.model_id);
            s.settings.sensevoice_progress_pct =
                Some((p.overall_percent as f32 / 100.0).clamp(0.0, 1.0));
            s.settings.sensevoice_status_msg = Some(format!(
                "正在获取 {} / {} ({}%)",
                p.model_id.as_str(),
                p.artifact_id,
                p.overall_percent
            ));
        }
        CoreEvent::SenseVoiceActionDone(res, ok_msg) => {
            s.settings.sensevoice_progress_pct = None;
            s.settings.sensevoice_downloading_model = None;
            s.settings.sensevoice_status_msg = None;
            match res {
                Ok(()) => {
                    s.settings.sensevoice_error = None;
                    if !ok_msg.is_empty() {
                        s.push_toast(ok_msg, false);
                    }
                }
                Err(e) => {
                    s.settings.sensevoice_error = Some(e.message.clone());
                    s.push_toast(e.message, true);
                }
            }
        }
        CoreEvent::LocalResourcesLoaded(res) => match res {
            Ok(store) => {
                s.settings
                    .scanned_candidates
                    .retain(|c| !store.contains_equivalent(c.kind, &c.path));
                s.settings.local_resources = store;
            }
            Err(e) => s.push_toast(format!("读取本地资源清单失败：{}", e.message), true),
        },
        CoreEvent::LocalResourcesScanned { candidates, silent } => {
            s.settings.scanning_resources = false;
            let filtered: Vec<_> = candidates
                .into_iter()
                .filter(|c| !s.settings.local_resources.contains_equivalent(c.kind, &c.path))
                .collect();
            let count = filtered.len();
            s.settings.scanned_candidates = filtered;
            if !silent {
                s.push_toast(
                    if count > 0 {
                        format!("检测完成，发现 {count} 项未引用资源")
                    } else {
                        "在指定范围内未检测到额外的未引用资源".into()
                    },
                    false,
                );
            }
        }
        CoreEvent::LocalResourceActionDone {
            store,
            toast,
            busy_key,
            rescan_silent,
        } => {
            if let Some(k) = &busy_key {
                s.settings.resource_busy_keys.remove(k);
            }
            match store {
                Ok(new_store) => {
                    s.settings
                        .scanned_candidates
                        .retain(|c| !new_store.contains_equivalent(c.kind, &c.path));
                    if let Some(id) = busy_key
                        .as_deref()
                        .and_then(|key| key.strip_prefix("rel:").or_else(|| key.strip_prefix("rm:")))
                    {
                        s.settings.resource_verify_msg.remove(id);
                    }
                    s.settings.local_resources = new_store;
                    s.settings.relocating_resource_id = None;
                    s.settings.relocate_path_input.clear();
                    if !toast.is_empty() {
                        s.push_toast(toast, false);
                    }
                    if rescan_silent {
                        if let Some(d) = s.dispatcher() {
                            d.scan_local_resources_silent(vec![]);
                        }
                    }
                }
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::LocalResourceVerified { result, store } => {
            s.settings
                .resource_busy_keys
                .remove(&format!("ver:{}", result.id));
            s.settings.local_resources = match store {
                Ok(new_store) => new_store,
                Err(e) => {
                    s.push_toast(format!("未保存验证结果：{}", e.message), true);
                    return;
                }
            };
            s.settings
                .resource_verify_msg
                .insert(result.id.clone(), (result.ok, result.message.clone()));
            s.push_toast(
                if result.ok {
                    format!("验证通过：{}", result.message)
                } else {
                    format!("验证未通过：{}", result.message)
                },
                !result.ok,
            );
        }
        CoreEvent::TestTranscribeDone(res) => {
            s.settings.tt_running = false;
            let ok = res.ok;
            let ms = res.elapsed_ms;
            s.settings.tt_result = Some(res);
            s.push_toast(
                if ok {
                    format!("测试转写执行成功（{ms} ms）")
                } else {
                    "测试转写未通过，请查看下方详细原因".into()
                },
                !ok,
            );
        }
        CoreEvent::ProviderProfileDeleted(res) => match res {
            Ok(p) => {
                s.settings.profiles = Some(p);
                s.refresh_credentials();
                s.settings.selected_profile_id = None;
            }
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::CapabilitiesLoaded {
            settings,
            status,
            agents,
        } => {
            match settings {
                Ok(st) => {
                    s.settings.capabilities = Some(st);
                    s.sync_capability_fields(s.nav.ai_sub_tab);
                }
                Err(e) => s.push_toast(format!("读取扩展能力设置失败：{}", e.message), true),
            }
            match status {
                Ok(ss) => s.settings.capability_status = Some(ss),
                Err(e) => s.push_toast(format!("读取扩展能力状态失败：{}", e.message), true),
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
        CoreEvent::NoteIndexed(res) => {
            s.library.indexing_note_id = None;
            match res {
                Ok(()) => s.push_toast("已完成当前笔记向量索引", false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::SemanticSearchDoneTracked { request_id, query, result } => {
            if request_id != s.library.semantic_request_id || query != s.library.semantic_query
                || !s.library.submitted_query() || !s.library.semantic_busy
            {
                return;
            }
            s.library.semantic_busy = false;
            match result {
                Ok(hits) => s.library.semantic_hits = hits,
                Err(e) => s.library.semantic_error = Some(e),
            }
        }
        CoreEvent::WebSearchDone(res) => {
            s.qa.web_searching = false;
            match res {
                Ok(items) => {
                    s.qa.web_search_results = items;
                    s.push_toast("已完成联网参考检索", false);
                }
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::AttachmentReady { task_id, kind, request_id, result } => {
            let Some(item) = s.library.attachments.get_mut(&(task_id, kind)) else { return };
            if !item.busy || request_id != item.request_id {
                return;
            }
            item.busy = false;
            match result {
                Ok(path) => {
                    item.path = Some(path);
                    item.retry_input = None;
                }
                Err(err) => item.error = Some(err.message),
            }
        }
        CoreEvent::LocalAgentRunDone(res) => {
            s.settings.local_agent_running = false;
            match res {
                Ok(r) => {
                    s.settings.local_agent_output = Some(r.answer);
                    s.push_toast("本地智能体执行完成", false);
                }
                Err(e) => {
                    s.settings.local_agent_output = Some(format!("错误：{}", e.message));
                    s.push_toast(e.message, true);
                }
            }
        }
        CoreEvent::CookieStatusLoaded(status) => s.settings.cookie_status = status,
        CoreEvent::CacheUsageLoaded(res) => match res {
            Ok(c) => s.settings.cache_usage = Some(c),
            Err(e) => s.push_toast(format!("读取缓存占用失败：{}", e.message), true),
        },
        CoreEvent::LogsLoaded(res) => match res {
            Ok(l) => s.settings.logs = l,
            Err(e) => s.push_toast(format!("读取日志列表失败：{}", e.message), true),
        },
        CoreEvent::LogTailLoaded(res) => match res {
            Ok(tail) => s.settings.log_tail = Some(tail),
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::AboutLoaded(res) => match res {
            Ok(a) => s.settings.about = Some(a),
            Err(e) => s.push_toast(format!("读取应用信息失败：{}", e.message), true),
        },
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
        CoreEvent::LegacyStorageMigrationLoaded(res) => match res {
            Ok(plan) => s.settings.legacy_migration_plan = plan,
            Err(e) => s.push_toast(format!("检查旧版数据迁移失败：{}", e.message), true),
        },
        CoreEvent::StorageMigrationPlan(res) => match res {
            Ok(plan) => s.settings.migration_plan = plan,
            Err(e) => s.push_toast(e.message, true),
        },
        CoreEvent::StorageMigrationProgress(p) => s.settings.migration_progress = Some(p),
        CoreEvent::StorageMigrationFinished(res) => {
            s.settings.migration_progress = None;
            match res {
                Ok(()) => s.push_toast("存储目录迁移完成，重启后生效", false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::StorageMigrationCancelled(res) => {
            s.settings.migration_progress = None;
            match res {
                Ok(()) => s.push_toast("已取消存储目录迁移", false),
                Err(e) => s.push_toast(e.message, true),
            }
        }
        CoreEvent::LegacyCredentialMigrationChecked(needed) => {
            s.settings.legacy_credential_migration_needed = needed;
        }
        CoreEvent::NotesChanged(_, note_id) => {
            if let Some(id) = note_id {
                if s.library.selected_id.is_none() {
                    s.library.selected_id = Some(id);
                }
            }
            s.refresh_library_now();
            if let Some(d) = s.dispatcher() {
                d.refresh_home_and_tasks();
            }
        }
        CoreEvent::NoteStylesChanged(ns) => apply_note_styles(s, ns),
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
