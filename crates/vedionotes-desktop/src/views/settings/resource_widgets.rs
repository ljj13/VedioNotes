//! Shared compact widgets for integrated local resource management across Settings pages
//! (CPU transcription, GPU/CUDA transcription, Online ASR / local HTTP, Data & Storage media tools).
//!
//! Design principles:
//! - Strictly read-only reference semantics for external files/engines/HTTP services.
//! - Zero path/button overlap: middle ellipsis (`…`), full-path hover tooltip, copy & reveal-in-folder icon buttons.
//! - Single concise status pill per entry (distinguishing 已检测 / 已引用 / 已验证 / 当前使用 / 路径失效 / 不可用 / 待验证).
//! - Ordinary secondary button for `解除引用`; danger button + confirm modal ONLY for deleting app-managed files.
//! - Missing executable `PATH` hint shown ONLY for executables, never for model files or directories.

use std::path::{Path, PathBuf};

use rune::{El, FileDialogOptions, TextEdit, col, row, text};
use vedionotes_core::local_resources::{
    ComputeDevice, DiscoveredResourceCandidate, LocalResourceEntry, ResourceKind, ResourceOrigin,
    ResourceStatus, TestTranscribeRequest, TranscriptionEngineKind,
};

use crate::brand_icons;
use crate::events::reveal_in_folder;
use crate::icons;
use crate::state::AppState;
use crate::theme::{self, ControlFeedback, Tokens};

/// Truncate long filesystem paths in the middle (`…`), preserving the root/drive prefix and filename.
pub fn middle_ellipsis(input: &str, max_chars: usize) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() <= max_chars || max_chars < 12 {
        return input.to_string();
    }
    let tail_budget = (max_chars * 45 / 100).max(8);
    let head_budget = max_chars.saturating_sub(tail_budget + 1);
    let head: String = chars[..head_budget].iter().collect();
    let tail: String = chars[chars.len() - tail_budget..].iter().collect();
    format!("{head}…{tail}")
}

pub fn fmt_size(bytes: Option<u64>) -> String {
    match bytes {
        Some(b) if b >= 1_073_741_824 => format!("{:.2} GiB", b as f64 / 1_073_741_824.0),
        Some(b) if b >= 1_048_576 => format!("{:.1} MiB", b as f64 / 1_048_576.0),
        Some(b) if b >= 1024 => format!("{:.0} KiB", b as f64 / 1024.0),
        Some(b) => format!("{b} B"),
        None => String::new(),
    }
}

fn single_status_pill(t: Tokens, entry: &LocalResourceEntry) -> El {
    let (label, fg, bg) = match entry.status {
        ResourceStatus::Missing => ("路径失效", t.err, t.err_soft),
        ResourceStatus::Invalid => ("不可用", t.err, t.err_soft),
        ResourceStatus::Valid if entry.active => ("当前使用 · 已验证", t.ok, t.ok_soft),
        ResourceStatus::Valid => ("已验证", t.ok, t.ok_soft),
        _ if entry.active => ("当前使用", t.info, t.info_soft),
        ResourceStatus::Detected => ("已检测", t.text_secondary, t.bg_active),
        ResourceStatus::Unchecked => ("待验证", t.warn, t.warn_soft),
    };
    theme::pill(t, label, fg, bg)
}

fn path_line_with_actions(t: Tokens, key_prefix: &str, full_path: &str, is_http: bool) -> El {
    let shown = middle_ellipsis(full_path, 58);
    let copy_val = full_path.to_string();
    let reveal_val = full_path.to_string();
    let mut r = row()
        .w_full()
        .items_center()
        .gap(4.0)
        .min_w(0.0)
        .child(
            text(shown)
                .font(t.mono())
                .color(t.text_muted)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help(full_path),
        )
        .child(theme::icon_btn(
            t,
            &format!("{key_prefix}-copy"),
            &icons::COPY,
            "复制完整路径",
            false,
            false,
            move |s: &mut AppState, tx: &mut rune::Tx| {
                tx.copy(copy_val.clone());
                s.push_toast("已复制路径到剪贴板", false);
            },
        ));
    if !is_http {
        r = r.child(theme::icon_btn(
            t,
            &format!("{key_prefix}-reveal"),
            &icons::FOLDER_OPEN,
            "打开所在目录",
            false,
            false,
            move |s: &mut AppState, _| {
                if let Err(e) = reveal_in_folder(Path::new(&reveal_val)) {
                    s.push_toast(e.message, true);
                }
            },
        ));
    }
    r
}

fn origin_summary(entry: &LocalResourceEntry) -> String {
    let mut parts = vec![match entry.origin {
        ResourceOrigin::Managed => "应用托管",
        ResourceOrigin::ExternalFile => "外部引用",
        ResourceOrigin::ExternalEngine => "外部引擎",
        ResourceOrigin::ExternalHttp => "本地 HTTP",
    }
    .to_string()];
    let sz = fmt_size(entry.size_bytes);
    if !sz.is_empty() {
        parts.push(sz);
    }
    if let Some(ref v) = entry.version {
        let short_v: String = v.chars().take(28).collect();
        parts.push(short_v);
    } else if !entry.hardware_support.is_empty()
        && entry.hardware_support != "本机"
        && entry.hardware_support != "服务端决定"
    {
        parts.push(entry.hardware_support.clone());
    }
    if entry.is_launcher_stub && entry.status != ResourceStatus::Valid {
        parts.push("小型启动器（需验证）".into());
    }
    parts.join(" · ")
}

/// Renders a single compact referenced-resource row with middle-ellipsis path,
/// hover tooltip, copy & open-folder actions, single status pill, real verify button,
/// inline relocate flow, and ordinary (non-danger) `解除引用` button.
pub fn resource_entry_row(s: &AppState, t: Tokens, entry: &LocalResourceEntry) -> El {
    let is_http = entry.origin == ResourceOrigin::ExternalHttp;
    let id = entry.id.clone();
    let id_act = entry.id.clone();
    let id_rel = entry.id.clone();
    let id_rel_save = entry.id.clone();
    let id_rm = entry.id.clone();
    let entry_verify = entry.clone();
    let relocating = s.settings.relocating_resource_id.as_deref() == Some(entry.id.as_str());
    let ver_busy = s.settings.resource_busy_keys.contains(&format!("ver:{id}"));
    let act_busy = s.settings.resource_busy_keys.contains(&format!("act:{id}"));
    let rm_busy = s.settings.resource_busy_keys.contains(&format!("rm:{id}"));
    let verify_label = entry.kind.verify_action_label();
    let pick_dir = entry.kind == ResourceKind::FasterWhisperModel
        || entry.kind == ResourceKind::CudaRuntime;
    let verify_feedback = s
        .settings
        .resource_verify_msg
        .get(&entry.id)
        .cloned()
        .or_else(|| entry.last_error.clone().map(|e| (false, e)));

    let mut action_row = row().w_full().items_center().justify_end().gap(6.0).flex_wrap();
    if !entry.active && entry.status.is_usable_candidate() {
        action_row = action_row.child(theme::action_btn(
            t,
            &format!("res-use-{id}"),
            "设为当前",
            false,
            act_busy,
            move |s: &mut AppState, _| {
                if s.settings.resource_busy_keys.contains(&format!("act:{id_act}")) {
                    return;
                }
                if let Some(d) = s.dispatcher() {
                    s.settings.resource_busy_keys.insert(format!("act:{id_act}"));
                    d.set_local_resource_active(id_act.clone());
                } else {
                    if let Ok(()) = s.settings.local_resources.set_active(&id_act) {
                        s.push_toast("已切换当前使用的资源", false);
                    }
                }
            },
        ));
    }

    let is_transcribe_entry = matches!(
        entry.kind,
        ResourceKind::WhisperCppCli
            | ResourceKind::WhisperCppModel
            | ResourceKind::OpenAiWhisperModel
            | ResourceKind::FasterWhisperModel
            | ResourceKind::SenseVoiceRuntime
            | ResourceKind::SenseVoiceModel
            | ResourceKind::LocalHttpService
    );
    action_row = action_row.child(theme::action_btn(
        t,
        &format!("res-verify-{id}"),
        if ver_busy { "验证中…" } else { verify_label },
        false,
        ver_busy,
        move |s: &mut AppState, _| {
            let bkey = format!("ver:{}", entry_verify.id);
            if s.settings.resource_busy_keys.contains(&bkey) {
                return;
            }
            if let Some(d) = s.dispatcher() {
                s.settings.resource_busy_keys.insert(bkey);
                if is_transcribe_entry && try_dispatch_real_transcribe(s, &d, &entry_verify) {
                    // `try_dispatch_real_transcribe` dispatched a real transcription smoke test.
                    s.settings
                        .resource_busy_keys
                        .remove(&format!("ver:{}", entry_verify.id));
                } else {
                    d.verify_local_resource(entry_verify.clone());
                }
            } else {
                s.push_toast(format!("演示模式下跳过{verify_label}"), false);
            }
        },
    ));

    if !is_http {
        action_row = action_row.child(theme::action_btn(
            t,
            &format!("res-relocate-{id}"),
            if relocating { "收起定位" } else { "重新定位" },
            false,
            false,
            move |s: &mut AppState, _| {
                if s.settings.relocating_resource_id.as_deref() == Some(id_rel.as_str()) {
                    s.settings.relocating_resource_id = None;
                    s.settings.relocate_path_input.clear();
                } else {
                    s.settings.relocating_resource_id = Some(id_rel.clone());
                    s.settings.relocate_path_input.clear();
                }
            },
        ));
    }

    // Ordinary secondary button for `解除引用` (NEVER danger_btn for read-only external references).
    action_row = action_row.child(theme::action_btn(
        t,
        &format!("res-deref-{id}"),
        "解除引用",
        false,
        rm_busy,
        move |s: &mut AppState, _| {
            let bkey = format!("rm:{id_rm}");
            if s.settings.resource_busy_keys.contains(&bkey) {
                return;
            }
            if let Some(d) = s.dispatcher() {
                s.settings.resource_busy_keys.insert(bkey);
                d.remove_local_resource(id_rm.clone());
            } else {
                s.settings.local_resources.remove_reference(&id_rm);
                s.push_toast("已解除引用（原文件未修改）", false);
            }
        },
    ));

    let mut box_el = col()
        .key(format!("res-entry-{id}"))
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(t.r_sm())
        .fill(t.bg_elevated)
        .border(
            t.hair,
            if matches!(entry.status, ResourceStatus::Missing | ResourceStatus::Invalid) {
                t.err.alpha(0.42)
            } else if entry.active {
                t.ok.alpha(0.25)
            } else {
                rune::Color::TRANSPARENT
            },
        )
        .gap(5.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .min_w(0.0)
                .child(brand_icons::engine_badge(t, entry.kind.icon_key(), 24.0, 14.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(&entry.name)
                                .font(t.body_medium())
                                .color(t.text)
                                .truncate()
                                .help(&entry.name),
                        )
                        .child(
                            text(origin_summary(entry))
                                .font(t.caption())
                                .color(t.text_muted)
                                .truncate(),
                        ),
                )
                .child(single_status_pill(t, entry)),
        )
        .child(path_line_with_actions(t, &format!("res-entry-{id}"), &entry.path, is_http));

    if let Some((ok, msg)) = verify_feedback {
        let fb_color = if ok {
            t.ok
        } else if matches!(entry.status, ResourceStatus::Detected | ResourceStatus::Unchecked) {
            t.warn
        } else {
            t.err
        };
        box_el = box_el.child(text(msg).font(t.caption()).color(fb_color).wrap());
    }

    if relocating {
        let pick_id = id_rel_save.clone();
        box_el = box_el.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.relocate_path_input)
                            .width(None)
                            .placeholder("输入或选择新的本地路径…")
                            .on_edit(|s: &mut AppState| &mut s.settings.relocate_path_input)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    &format!("res-rel-pick-{id}"),
                    if pick_dir { "选目录" } else { "选文件" },
                    false,
                    false,
                    move |_: &mut AppState, tx: &mut rune::Tx| {
                        let opts = FileDialogOptions {
                            title: "重新定位本地资源".into(),
                            ..Default::default()
                        };
                        if pick_dir {
                            tx.open_folder(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(p)) = res {
                                    s.settings
                                        .relocate_path_input
                                        .replace_text(p.to_string_lossy().as_ref());
                                }
                            });
                        } else {
                            tx.open_file(opts, |s: &mut AppState, res, _| {
                                if let Ok(Some(p)) = res {
                                    s.settings
                                        .relocate_path_input
                                        .replace_text(p.to_string_lossy().as_ref());
                                }
                            });
                        }
                    },
                ))
                .child(theme::action_btn(
                    t,
                    &format!("res-rel-save-{id}"),
                    "更新路径",
                    true,
                    false,
                    move |s: &mut AppState, _| {
                        let np = s.settings.relocate_path_input.text.trim().to_string();
                        if np.is_empty() {
                            s.push_toast("请先填写新路径", true);
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            d.relocate_local_resource(pick_id.clone(), np);
                        } else if let Ok(_) = s.settings.local_resources.relocate_reference(&pick_id, &np) {
                            s.settings.relocating_resource_id = None;
                            s.settings.relocate_path_input.clear();
                            s.push_toast("已更新引用路径", false);
                        }
                    },
                )),
        );
    }

    box_el.child(action_row)
}

fn try_dispatch_real_transcribe(
    s: &mut AppState,
    d: &crate::actions::Dispatcher,
    entry: &LocalResourceEntry,
) -> bool {
    let store = &s.settings.local_resources;
    let req = match entry.kind {
        ResourceKind::LocalHttpService => Some(TestTranscribeRequest {
            engine: TranscriptionEngineKind::LocalHttp,
            device: ComputeDevice::Auto,
            runtime_path: None,
            model_path: entry.path.clone(),
            tokens_path: None,
            audio_path: None,
            timeout_secs: 20,
        }),
        ResourceKind::WhisperCppModel => {
            let cli = store
                .active_path(ResourceKind::WhisperCppCli)
                .map(|p| p.to_string_lossy().into_owned())
                .or_else(|| {
                    vedionotes_core::resolve_sidecar_binary("whisper-cli")
                        .map(|p| p.to_string_lossy().into_owned())
                });
            cli.map(|rt| TestTranscribeRequest {
                engine: TranscriptionEngineKind::WhisperCpp,
                device: ComputeDevice::Auto,
                runtime_path: Some(rt),
                model_path: entry.path.clone(),
                tokens_path: None,
                audio_path: None,
                timeout_secs: 45,
            })
        }
        ResourceKind::WhisperCppCli => store.active_path(ResourceKind::WhisperCppModel).map(|m| {
            TestTranscribeRequest {
                engine: TranscriptionEngineKind::WhisperCpp,
                device: ComputeDevice::Auto,
                runtime_path: Some(entry.path.clone()),
                model_path: m.to_string_lossy().into_owned(),
                tokens_path: None,
                audio_path: None,
                timeout_secs: 45,
            }
        }),
        ResourceKind::FasterWhisperModel => {
            store.active_path(ResourceKind::FasterWhisperPython).map(|py| {
                TestTranscribeRequest {
                    engine: TranscriptionEngineKind::FasterWhisper,
                    device: ComputeDevice::Cpu,
                    runtime_path: Some(py.to_string_lossy().into_owned()),
                    model_path: entry.path.clone(),
                    tokens_path: None,
                    audio_path: None,
                    timeout_secs: 60,
                }
            })
        }
        ResourceKind::OpenAiWhisperModel => {
            store.active_path(ResourceKind::OpenAiWhisperPython).map(|py| {
                TestTranscribeRequest {
                    engine: TranscriptionEngineKind::OpenAiWhisper,
                    device: ComputeDevice::Cpu,
                    runtime_path: Some(py.to_string_lossy().into_owned()),
                    model_path: entry.path.clone(),
                    tokens_path: None,
                    audio_path: None,
                    timeout_secs: 60,
                }
            })
        }
        ResourceKind::SenseVoiceModel => {
            let rt = store.active_path(ResourceKind::SenseVoiceRuntime);
            let tok = store.active_path(ResourceKind::SenseVoiceTokens);
            match (rt, tok) {
                (Some(rt), Some(tok)) => Some(TestTranscribeRequest {
                    engine: TranscriptionEngineKind::SenseVoice,
                    device: ComputeDevice::Cpu,
                    runtime_path: Some(rt.to_string_lossy().into_owned()),
                    model_path: entry.path.clone(),
                    tokens_path: Some(tok.to_string_lossy().into_owned()),
                    audio_path: None,
                    timeout_secs: 45,
                }),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(r) = req {
        s.settings.tt_running = true;
        s.settings.tt_result = None;
        d.run_test_transcribe(r);
        true
    } else {
        false
    }
}

/// Deterministic slash-free Rune element key ID for a discovered candidate.
pub fn candidate_dom_id(kind: ResourceKind, canonical_key: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in canonical_key.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{kind:?}-{hash:016x}")
}

/// Renders a filtered candidate row (never shows already-referenced resources).
pub fn candidate_row(s: &AppState, t: Tokens, cand: &DiscoveredResourceCandidate) -> El {
    let dom_id = candidate_dom_id(cand.kind, &cand.canonical_key);
    let bkey = format!("add:{dom_id}");
    let busy = s.settings.resource_busy_keys.contains(&bkey);
    let cand_clone = cand.clone();
    let mut meta = vec![cand.source_label.clone()];
    let sz = fmt_size(cand.size_bytes);
    if !sz.is_empty() {
        meta.push(sz);
    }
    if cand.is_launcher_stub {
        meta.push("小型启动器，引用后请测试可用性".into());
    } else if !cand.compatibility_note.is_empty() {
        meta.push(cand.compatibility_note.clone());
    }

    let dom_id_btn = dom_id.clone();
    col()
        .key(format!("cand-{dom_id}"))
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(t.r_sm())
        .border_sides([0.0, 0.0, t.hair, 0.0], t.border_subtle)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .min_w(0.0)
                .child(brand_icons::engine_badge(t, cand.kind.icon_key(), 22.0, 13.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(&cand.name)
                                .font(t.body_medium())
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(meta.join(" · "))
                                .font(t.caption())
                                .color(if cand.is_launcher_stub { t.warn } else { t.text_muted })
                                .truncate(),
                        ),
                )
                .child(theme::pill(t, "已检测", t.text_secondary, t.bg_active))
                .child(theme::action_btn(
                    t,
                    &format!("cand-add-{dom_id}"),
                    if busy { "引用中…" } else { "引用" },
                    true,
                    busy,
                    move |s: &mut AppState, _| {
                        let key = format!("add:{dom_id_btn}");
                        if s.settings.resource_busy_keys.contains(&key) {
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            s.settings.resource_busy_keys.insert(key.clone());
                            d.add_local_resource(
                                Some(cand_clone.name.clone()),
                                cand_clone.kind,
                                cand_clone.origin,
                                cand_clone.path.clone(),
                                Some(cand_clone.compatibility_note.clone()),
                                true,
                                Some(key),
                            );
                        } else {
                            let _ = s.settings.local_resources.add_reference_dedup(
                                Some(cand_clone.name.clone()),
                                cand_clone.kind,
                                cand_clone.origin,
                                &cand_clone.path,
                                Some(cand_clone.compatibility_note.clone()),
                                true,
                            );
                            s.settings.scanned_candidates.retain(|c| {
                                !s.settings
                                    .local_resources
                                    .contains_equivalent(c.kind, &c.path)
                            });
                            s.push_toast("已添加本地资源引用", false);
                        }
                    },
                )),
        )
        .child(path_line_with_actions(
            t,
            &format!("cand-{dom_id}"),
            &cand.path,
            false,
        ))
}

/// Compact integrated section showing:
/// 1. Referenced entries for `kinds`
/// 2. Missing executable `PATH` hint ONLY when an executable kind has neither reference nor candidate
/// 3. Filtered auto-detected candidates for `kinds`
/// 4. Inline manual path picker (`选文件` / `选目录` + `引用`)
#[allow(clippy::too_many_arguments)]
pub fn scoped_resource_section(
    s: &AppState,
    t: Tokens,
    section_key: &str,
    title: &str,
    subtitle: &str,
    kinds: &'static [ResourceKind],
    selected_kind: ResourceKind,
    manual_edit: &TextEdit,
    on_select_kind: impl Fn(&mut AppState, ResourceKind) + 'static + Clone,
    on_edit_manual: impl Fn(&mut AppState) -> &mut TextEdit + 'static,
) -> El {
    let entries: Vec<&LocalResourceEntry> = s
        .settings
        .local_resources
        .resources
        .iter()
        .filter(|r| kinds.contains(&r.kind))
        .collect();

    // Always double-filter against current referenced entries so nothing referenced ever appears.
    let candidates: Vec<&DiscoveredResourceCandidate> = s
        .settings
        .scanned_candidates
        .iter()
        .filter(|c| kinds.contains(&c.kind))
        .filter(|c| !s.settings.local_resources.contains_equivalent(c.kind, &c.path))
        .collect();

    let missing_execs: Vec<ResourceKind> = kinds
        .iter()
        .copied()
        .filter(|k| k.is_executable_in_path())
        .filter(|k| {
            !entries.iter().any(|e| e.kind == *k && e.status.is_usable_candidate())
                && !candidates.iter().any(|c| c.kind == *k)
        })
        .collect();

    let scanning = s.settings.scanning_resources;
    let mut card = theme::card(t)
        .key(section_key)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(180.0)
                        .gap(2.0)
                        .child(text(title).font(t.section_title()).color(t.text).wrap())
                        .child(text(subtitle).font(t.caption()).color(t.text_muted).wrap()),
                )
                .child(theme::action_btn(
                    t,
                    &format!("{section_key}-scan"),
                    if scanning { "检测中…" } else { "重新检测" },
                    false,
                    scanning,
                    |s: &mut AppState, _| {
                        if s.settings.scanning_resources {
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            s.settings.scanning_resources = true;
                            let extra = s
                                .settings
                                .resource_scan_dir_input
                                .text
                                .trim()
                                .to_string();
                            let dirs = if extra.is_empty() {
                                vec![]
                            } else {
                                vec![PathBuf::from(extra)]
                            };
                            d.scan_local_resources(dirs);
                        } else {
                            s.push_toast("演示模式下跳过系统检测", false);
                        }
                    },
                )),
        );

    for entry in &entries {
        card = card.child(resource_entry_row(s, t, entry));
    }

    // Show concise PATH hint ONLY for missing executables (never for model files/dirs).
    for mk in missing_execs {
        let on_pick_kind = on_select_kind.clone();
        card = card.child(
            row()
                .key(format!("{section_key}-missing-{mk:?}"))
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(t.warn_soft)
                .border(t.hair, t.warn.alpha(0.32))
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(brand_icons::engine_badge(t, mk.icon_key(), 22.0, 13.0))
                .child(
                    text(format!(
                        "未检测到 {}，可将其所在目录加入 PATH，或手动选择文件",
                        mk.label_zh()
                    ))
                    .font(t.caption())
                    .color(t.warn)
                    .grow(1.0)
                    .min_w(180.0)
                    .wrap(),
                )
                .child(theme::action_btn(
                    t,
                    &format!("{section_key}-pick-missing-{mk:?}"),
                    "选择文件",
                    false,
                    false,
                    move |s: &mut AppState, tx: &mut rune::Tx| {
                        on_pick_kind(s, mk);
                        let opts = FileDialogOptions {
                            title: format!("选择 {}", mk.label_zh()),
                            ..Default::default()
                        };
                        tx.open_file(opts, move |st: &mut AppState, res, _| {
                            if let Ok(Some(p)) = res {
                                let p_str = p.to_string_lossy().into_owned();
                                if let Some(d) = st.dispatcher() {
                                    d.add_local_resource(
                                        None,
                                        mk,
                                        ResourceOrigin::ExternalEngine,
                                        p_str,
                                        None,
                                        true,
                                        None,
                                    );
                                }
                            }
                        });
                    },
                )),
        );
    }

    if !candidates.is_empty() {
        let mut cbox = col().w_full().gap(5.0).child(
            text(format!("已检测到 {} 项未引用资源（仅元数据检查，不自动修改原文件）", candidates.len())).wrap()
                .font(t.caption())
                .color(t.text_secondary),
        );
        for cand in candidates {
            cbox = cbox.child(candidate_row(s, t, cand));
        }
        card = card.child(cbox);
    }

    // Compact manual add bar: kind selector chips + path input + browse + add button
    let mut kind_bar = row().w_full().gap(5.0).flex_wrap().items_center();
    for k in kinds {
        let kk = *k;
        let active = selected_kind == kk;
        let cb = on_select_kind.clone();
        kind_bar = kind_bar.child(
            row()
                .key(format!("{section_key}-kind-{kk:?}"))
                .role("button")
                .label(kk.label_zh())
                .px(8.0)
                .h(26.0).focusable(true).a11y_selected(active)
                .radius(t.r_sm())
                .items_center()
                .fill(if active { t.accent_soft } else { t.bg_elevated })
                .border(t.hair, if active { t.accent } else { t.border_subtle })
                .hover_fill(if active { t.accent_soft } else { t.bg_hover })
                .control_feedback(t)
                .on_press(move |s: &mut AppState| cb(s, kk))
                .child(
                    text(kk.label_zh())
                        .font(t.caption())
                        .color(if active { t.accent_text } else { t.text_secondary }),
                ),
        );
    }

    let pick_dir = selected_kind == ResourceKind::FasterWhisperModel
        || selected_kind == ResourceKind::CudaRuntime;
    let origin = if selected_kind.is_executable_in_path() || selected_kind == ResourceKind::CudaRuntime {
        ResourceOrigin::ExternalEngine
    } else {
        ResourceOrigin::ExternalFile
    };
    let manual_text_snapshot = manual_edit.text.clone();
    let placeholder = match selected_kind {
        ResourceKind::FasterWhisperModel => "选择包含 model.bin 与 config.json 的 CTranslate2 目录…",
        ResourceKind::CudaRuntime => "选择 CUDA 库目录（如 /usr/local/cuda 或 bin）…",
        ResourceKind::WhisperCppModel => "选择已有 .bin / .gguf 模型文件…",
        ResourceKind::OpenAiWhisperModel => "选择已有 .pt 模型文件…",
        ResourceKind::SenseVoiceModel => "选择已有 .onnx 模型文件…",
        ResourceKind::SenseVoiceTokens => "选择已有 tokens.txt 词表文件…",
        _ => "选择本地可执行文件或输入绝对路径…",
    };

    let section_key_owned = section_key.to_string();
    let add_bar = col()
        .w_full()
        .gap(6.0)
        .pt(4.0)
        .border_sides([t.hair, 0.0, 0.0, 0.0], t.border_subtle)
        .child(kind_bar)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(manual_edit)
                            .width(None)
                            .placeholder(placeholder)
                            .on_edit(on_edit_manual)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    &format!("{section_key}-browse"),
                    if pick_dir { "选目录" } else { "选文件" },
                    false,
                    false,
                    move |_: &mut AppState, tx: &mut rune::Tx| {
                        let opts = FileDialogOptions {
                            title: format!("选择 {}", selected_kind.label_zh()),
                            ..Default::default()
                        };
                        let sk = section_key_owned.clone();
                        if pick_dir {
                            tx.open_folder(opts, move |st: &mut AppState, res, _| {
                                if let Ok(Some(p)) = res {
                                    let ps = p.to_string_lossy().into_owned();
                                    assign_manual_input(st, &sk, &ps);
                                }
                            });
                        } else {
                            tx.open_file(opts, move |st: &mut AppState, res, _| {
                                if let Ok(Some(p)) = res {
                                    let ps = p.to_string_lossy().into_owned();
                                    assign_manual_input(st, &sk, &ps);
                                }
                            });
                        }
                    },
                ))
                .child(theme::action_btn(
                    t,
                    &format!("{section_key}-add"),
                    "引用",
                    true,
                    false,
                    move |s: &mut AppState, _| {
                        let p = manual_text_snapshot.trim().to_string();
                        if p.is_empty() {
                            s.push_toast("请先选择或填写本地路径", true);
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            d.add_local_resource(
                                None,
                                selected_kind,
                                origin,
                                p,
                                None,
                                true,
                                None,
                            );
                        } else {
                            match s.settings.local_resources.add_reference_dedup(
                                None,
                                selected_kind,
                                origin,
                                &p,
                                None,
                                true,
                            ) {
                                Ok((_, changed)) => {
                                    if changed {
                                        s.settings.scanned_candidates.retain(|c| {
                                            !s.settings
                                                .local_resources
                                                .contains_equivalent(c.kind, &c.path)
                                        });
                                        s.push_toast("已添加本地资源引用", false);
                                    }
                                }
                                Err(e) => s.push_toast(e.message, true),
                            }
                        }
                    },
                )),
        );

    card.child(add_bar)
}

fn assign_manual_input(s: &mut AppState, section_key: &str, value: &str) {
    match section_key {
        "cpu-resources" => s.settings.cpu_manual_path_input.replace_text(value),
        "gpu-resources" => s.settings.gpu_manual_path_input.replace_text(value),
        "media-tools" => s.settings.media_manual_path_input.replace_text(value),
        _ => {}
    }
}

/// Compact test-transcribe result banner scoped to `engines` so results don't bleed across tabs.
pub fn inline_test_transcribe_banner(
    s: &AppState,
    t: Tokens,
    engines: &[TranscriptionEngineKind],
) -> Option<El> {
    if s.settings.tt_running {
        return Some(
            row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(t.r_sm())
                .fill(t.info_soft)
                .border(t.hair, t.info.alpha(0.35))
                .gap(8.0)
                .items_center()
                .child(theme::status_dot(t.info, 6.0))
                .child(text("正在执行测试转写（调用真实引擎处理短音频）…").font(t.caption()).color(t.info).grow(1.0).min_w(0.0).wrap()),
        );
    }
    let res = s
        .settings
        .tt_result
        .as_ref()
        .filter(|r| engines.contains(&r.engine))?;
    let msg = if res.ok {
        format!(
            "测试转写成功（{} · {} · {} ms）：{}",
            res.engine.label_zh(),
            res.device.label_zh(),
            res.elapsed_ms,
            res.output_preview
        )
    } else {
        format!(
            "测试转写失败（{} · {} ms）：{}",
            res.engine.label_zh(),
            res.elapsed_ms,
            res.error.as_deref().unwrap_or("未知错误")
        )
    };
    Some(
        row()
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(t.r_sm())
            .fill(if res.ok { t.ok_soft } else { t.err_soft })
            .border(
                t.hair,
                if res.ok { t.ok.alpha(0.35) } else { t.err.alpha(0.4) },
            )
            .gap(8.0)
            .items_center()
            .child(theme::status_dot(if res.ok { t.ok } else { t.err }, 6.0))
            .child(
                text(msg)
                    .font(t.caption())
                    .color(if res.ok { t.ok } else { t.err })
                    .grow(1.0).min_w(0.0).wrap_anywhere(),
            ),
    )
}
