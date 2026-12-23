//! Data management settings: export directory & prefs (with restore defaults),
//! platform cookies (presence-only + confirm delete), per-category cache cleanup,
//! sanitized JSONL log viewer (sizes/timestamps + refresh + confirm clear),
//! and portable storage layout & migration (category picker, legacy plan, progress, cancel).

use rune::{El, FileDialogOptions, col, row, text};
use vedionotes_core::data_management::{CacheCategory, ExportFormat, LogLevel};
use vedionotes_core::storage_migration::StorageCategory;

use crate::state::{current_export_prefs, AppState, ConfirmAction};
use crate::theme::{self, Tokens};

fn save_export_prefs(s: &AppState) {
    if let Some(d) = s.dispatcher() {
        d.save_export_preferences(current_export_prefs(s));
    }
}

pub fn view(s: &AppState, t: Tokens) -> El {
    let format_labels = ["Markdown", "HTML", "纯文本"];
    let format_idx = match s.settings.export_format {
        ExportFormat::Markdown => 0,
        ExportFormat::Html => 1,
        ExportFormat::Text => 2,
    };
    let format_picker = theme::segmented_tabs(
        t,
        "data-export-format",
        &format_labels,
        format_idx,
        |s: &mut AppState, idx, _| {
            s.settings.export_format = match idx {
                1 => ExportFormat::Html,
                2 => ExportFormat::Text,
                _ => ExportFormat::Markdown,
            };
            save_export_prefs(s);
        },
    );

    let export_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("导出设置").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::action_btn(
                    t,
                    "data-restore-export-prefs",
                    "恢复导出默认",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.restore_export_preferences();
                        } else {
                            s.settings.export_format = ExportFormat::Markdown;
                            s.settings.export_include_screenshots = true;
                            s.settings.export_include_subtitles = true;
                            s.settings.export_include_metadata = true;
                            s.push_toast("导出偏好已恢复默认", false);
                        }
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.export_dir_input)
                            .width(None)
                            .placeholder("默认保存目录（留空使用系统视频目录下 video-distiller）")
                            .on_edit(|s: &mut AppState| &mut s.settings.export_dir_input)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    "data-pick-export-dir",
                    "浏览",
                    false,
                    false,
                    |_: &mut AppState, tx: &mut rune::Tx| {
                        let opts = FileDialogOptions {
                            title: "选择 Markdown 默认导出目录".into(),
                            ..Default::default()
                        };
                        tx.open_folder(opts, |s: &mut AppState, res, _| {
                            if let Ok(Some(path)) = res {
                                let p = path.to_string_lossy().into_owned();
                                s.settings.export_dir_input.replace_text(&p);
                                if let Some(d) = s.dispatcher() {
                                    d.set_export_dir(Some(p));
                                }
                            }
                        });
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "data-save-export-dir",
                    "应用",
                    true,
                    false,
                    |s: &mut AppState, _| {
                        let dir = s.settings.export_dir_input.text.trim().to_string();
                        if let Some(d) = s.dispatcher() {
                            d.set_export_dir((!dir.is_empty()).then_some(dir));
                        }
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("默认导出格式").font(t.body_medium()).color(t.text).grow(1.0))
                .child(format_picker),
        )
        .child(theme::toggle_row(
            t,
            "exp-screenshots",
            "包含关键截图",
            "导出 Markdown / HTML 时附带已截取的关键帧引用",
            s.settings.export_include_screenshots,
            |s: &mut AppState, _| {
                s.settings.export_include_screenshots = !s.settings.export_include_screenshots;
                save_export_prefs(s);
            },
        ))
        .child(theme::toggle_row(
            t,
            "exp-subtitles",
            "包含转写/字幕原文",
            "附带完整时间戳转写文本",
            s.settings.export_include_subtitles,
            |s: &mut AppState, _| {
                s.settings.export_include_subtitles = !s.settings.export_include_subtitles;
                save_export_prefs(s);
            },
        ))
        .child(theme::toggle_row(
            t,
            "exp-metadata",
            "包含来源元数据",
            "写入标题、平台链接、模板及风格快照",
            s.settings.export_include_metadata,
            |s: &mut AppState, _| {
                s.settings.export_include_metadata = !s.settings.export_include_metadata;
                save_export_prefs(s);
            },
        ))
        .child(theme::toggle_row(
            t,
            "exp-logs",
            "附带脱敏诊断日志",
            "导出排障包时附带脱敏后的 JSONL 诊断日志",
            s.settings.export_include_logs,
            |s: &mut AppState, _| {
                s.settings.export_include_logs = !s.settings.export_include_logs;
                save_export_prefs(s);
            },
        ));

    let cookie_st = s.settings.cookie_status.as_ref();
    let bili_ok = cookie_st.map(|c| c.bilibili).unwrap_or(false);
    let douyin_ok = cookie_st.map(|c| c.douyin).unwrap_or(false);
    let yt_ok = cookie_st.map(|c| c.youtube).unwrap_or(false);
    let plat_labels = ["Bilibili", "抖音", "YouTube"];
    let plat_ids = ["bilibili", "douyin", "youtube"];
    let plat_idx = s.settings.cookie_platform_idx.min(2);
    let selected_plat = plat_ids[plat_idx];
    let selected_plat_label = plat_labels[plat_idx];
    let plat_picker = theme::segmented_tabs(
        t,
        "cookie-platform-picker",
        &plat_labels,
        plat_idx,
        |s: &mut AppState, idx, _| s.settings.cookie_platform_idx = idx,
    );

    let cookie_card = theme::card(t)
        .w_full()
        .child(text("平台连接（手动 Cookie，仅显示存在状态）").font(t.section_title()).color(t.text))
        .child(
            text("仅在匿名抓取失败时才使用手动保存的 Cookie 重试；永不回显原始内容，不读取浏览器会话。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(theme::pill(
                    t,
                    if bili_ok { "Bilibili：已保存" } else { "Bilibili：未配置" },
                    if bili_ok { t.ok } else { t.text_muted },
                    if bili_ok { t.ok_soft } else { t.bg_elevated },
                ))
                .child(theme::pill(
                    t,
                    if douyin_ok { "抖音：已保存" } else { "抖音：未配置" },
                    if douyin_ok { t.ok } else { t.text_muted },
                    if douyin_ok { t.ok_soft } else { t.bg_elevated },
                ))
                .child(theme::pill(
                    t,
                    if yt_ok { "YouTube：已保存" } else { "YouTube：未配置" },
                    if yt_ok { t.ok } else { t.text_muted },
                    if yt_ok { t.ok_soft } else { t.bg_elevated },
                )),
        )
        .child(row().w_full().items_center().gap(8.0).child(plat_picker))
        .child(
            rune_kit::TextInput::new(&s.settings.cookie_input)
                .width(None)
                .secure()
                .placeholder("粘贴 Netscape Cookie 文本（保存后立即清空输入框）")
                .on_edit(|s: &mut AppState| &mut s.settings.cookie_input)
                .build(t.kit),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(theme::danger_btn(
                    t,
                    "cookie-del-btn",
                    "删除所选平台",
                    move |s: &mut AppState, _| {
                        s.request_confirm(ConfirmAction::DeleteCookie {
                            platform: selected_plat.to_string(),
                            label: selected_plat_label.to_string(),
                        });
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "cookie-save-btn",
                    "保存 Cookie",
                    true,
                    false,
                    move |s: &mut AppState, _| {
                        let val = s.settings.cookie_input.text.trim().to_string();
                        if val.is_empty() {
                            s.push_toast("请先粘贴 Cookie 内容", true);
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            d.save_cookie(selected_plat.to_string(), val);
                        }
                        s.settings.cookie_input.clear();
                    },
                )),
        );

    let total_cache_mb = s
        .settings
        .cache_usage
        .as_ref()
        .map(|c| c.total_bytes as f64 / 1024.0 / 1024.0)
        .unwrap_or(0.0);

    let mut cache_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text("受控缓存清理").font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::pill(
                    t,
                    &format!("当前 {total_cache_mb:.2} MB"),
                    t.info,
                    t.info_soft,
                ))
                .child(theme::action_btn(
                    t,
                    "cache-refresh-btn",
                    "刷新",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.refresh_cache_and_logs();
                        }
                    },
                )),
        )
        .child(
            text("仅清理固定枚举类别（临时媒体、截图、转写中间文件、AI 索引），绝不影响历史数据库、模型或运行时。")
                .font(t.caption())
                .color(t.text_muted)
                .wrap(),
        );

    if let Some(usage) = &s.settings.cache_usage {
        let mut breakdown = row().w_full().gap(6.0).flex_wrap();
        for item in &usage.categories {
            let label = match item.category {
                CacheCategory::TemporaryMedia => "临时媒体",
                CacheCategory::Screenshots => "截图缓存",
                CacheCategory::TranscriptionIntermediates => "转写中间",
                CacheCategory::AiIndex => "AI 索引",
                CacheCategory::All => "全部",
            };
            breakdown = breakdown.child(theme::pill(
                t,
                &format!(
                    "{label}：{} 文件 ({:.2} MB)",
                    item.file_count,
                    item.bytes as f64 / 1024.0 / 1024.0
                ),
                t.text_secondary,
                t.bg_elevated,
            ));
        }
        cache_card = cache_card.child(breakdown);
    }

    let mut cache_btns = row().w_full().gap(6.0).flex_wrap();
    for (cat, label) in [
        (CacheCategory::TemporaryMedia, "清理临时媒体"),
        (CacheCategory::Screenshots, "清理截图缓存"),
        (CacheCategory::TranscriptionIntermediates, "清理转写中间文件"),
        (CacheCategory::AiIndex, "清理 AI 索引"),
    ] {
        cache_btns = cache_btns.child(theme::action_btn(
            t,
            &format!("cache-clear-{cat:?}"),
            label,
            false,
            false,
            move |s: &mut AppState, _| {
                if let Some(d) = s.dispatcher() {
                    d.clear_cache(cat);
                } else {
                    s.push_toast(format!("演示模式下跳过{label}"), false);
                }
            },
        ));
    }
    cache_btns = cache_btns.child(theme::danger_btn(
        t,
        "cache-clear-All",
        "全部清理",
        |s: &mut AppState, _| {
            s.request_confirm(ConfirmAction::ClearAllCache);
        },
    ));
    cache_card = cache_card.child(cache_btns);

    let log_text = s
        .settings
        .log_tail
        .as_ref()
        .map(|tail| tail.content.as_str())
        .unwrap_or("选择日志文件以查看最多 64 KiB 的脱敏 JSONL 诊断尾部。");

    let mut log_list = row().w_full().gap(6.0).flex_wrap();
    for lg in &s.settings.logs {
        let lid = lg.id.clone();
        let active = s.settings.selected_log_id.as_deref() == Some(&lg.id);
        let kb = lg.bytes as f64 / 1024.0;
        let label = match &lg.modified_at {
            Some(ts) => format!("{} ({kb:.1} KB · {ts})", lg.name),
            None => format!("{} ({kb:.1} KB)", lg.name),
        };
        log_list = log_list.child(theme::action_btn(
            t,
            &format!("log-file-{}", lg.id),
            &label,
            active,
            false,
            move |s: &mut AppState, _| {
                s.settings.selected_log_id = Some(lid.clone());
                if let Some(d) = s.dispatcher() {
                    d.load_log_tail(lid.clone());
                }
            },
        ));
    }

    let level_labels = ["Debug", "Info", "Warn", "Error"];
    let cur_level = s
        .settings
        .preferences
        .as_ref()
        .map(|p| match p.log_level {
            LogLevel::Debug => 0,
            LogLevel::Info => 1,
            LogLevel::Warning => 2,
            LogLevel::Error => 3,
        })
        .unwrap_or(1);
    let level_picker = theme::segmented_tabs(
        t,
        "log-level-picker",
        &level_labels,
        cur_level,
        |s: &mut AppState, idx, _| {
            let level = match idx {
                0 => LogLevel::Debug,
                2 => LogLevel::Warning,
                3 => LogLevel::Error,
                _ => LogLevel::Info,
            };
            if let Some(d) = s.dispatcher() {
                d.set_log_level(level);
            }
        },
    );

    let log_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("脱敏诊断日志").font(t.section_title()).color(t.text).grow(1.0))
                .child(level_picker)
                .child(theme::action_btn(
                    t,
                    "logs-refresh-btn",
                    "刷新",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.refresh_cache_and_logs();
                        }
                    },
                ))
                .child(theme::danger_btn(
                    t,
                    "logs-clear-btn",
                    "清空日志",
                    |s: &mut AppState, _| {
                        s.request_confirm(ConfirmAction::ClearLogs);
                    },
                )),
        )
        .child(log_list)
        .child(
            col()
                .w_full()
                .padding(10.0)
                .radius(t.r_md())
                .fill(t.bg_input)
                .border(t.hair, t.border_subtle)
                .child(
                    text(log_text)
                        .font(t.mono())
                        .color(t.text_secondary)
                        .wrap()
                        .selectable(true),
                ),
        );

    let cat_labels = ["全部旧数据", "应用数据", "Markdown", "日志"];
    let cat_idx = match s.settings.migration_category {
        StorageCategory::AllLegacy => 0,
        StorageCategory::AppData => 1,
        StorageCategory::Markdown => 2,
        StorageCategory::Logs => 3,
    };
    let cat_picker = theme::segmented_tabs(
        t,
        "storage-category-picker",
        &cat_labels,
        cat_idx,
        |s: &mut AppState, idx, _| {
            s.settings.migration_category = match idx {
                1 => StorageCategory::AppData,
                2 => StorageCategory::Markdown,
                3 => StorageCategory::Logs,
                _ => StorageCategory::AllLegacy,
            };
        },
    );

    let mut storage_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(text("便携存储目录与迁移").font(t.section_title()).color(t.text).grow(1.0))
                .child(cat_picker),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col().grow(1.0).min_w(0.0).child(
                        rune_kit::TextInput::new(&s.settings.storage_root_input)
                            .width(None)
                            .placeholder("输入或选择新的数据根目录以生成迁移计划…")
                            .on_edit(|s: &mut AppState| &mut s.settings.storage_root_input)
                            .build(t.kit),
                    ),
                )
                .child(theme::action_btn(
                    t,
                    "storage-detect-legacy",
                    "检测旧数据",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.load_legacy_storage_migration();
                        }
                    },
                ))
                .child(theme::action_btn(
                    t,
                    "storage-plan-btn",
                    "规划迁移",
                    false,
                    false,
                    |s: &mut AppState, _| {
                        let target = s.settings.storage_root_input.text.trim().to_string();
                        if target.is_empty() {
                            s.push_toast("请填写目标存储目录路径", true);
                            return;
                        }
                        if let Some(d) = s.dispatcher() {
                            d.plan_storage_migration(s.settings.migration_category, target);
                        }
                    },
                )),
        );

    if let Some(legacy) = &s.settings.legacy_migration_plan {
        let mid = legacy.migration_id.clone();
        storage_card = storage_card.child(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .radius(t.r_sm())
                .fill(t.warn_soft)
                .border(t.hair, t.warn.alpha(0.35))
                .items_center()
                .gap(8.0)
                .child(
                    text(format!(
                        "发现旧版数据：{} 个文件（{:.2} MB） -> {}",
                        legacy.file_count,
                        legacy.total_bytes as f64 / 1024.0 / 1024.0,
                        legacy.target_display
                    ))
                    .font(t.caption())
                    .color(t.warn)
                    .grow(1.0)
                    .wrap(),
                )
                .child(theme::action_btn(
                    t,
                    "storage-exec-legacy",
                    "迁移旧数据",
                    true,
                    false,
                    move |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.execute_storage_migration(mid.clone());
                        }
                    },
                )),
        );
    }

    if let Some(plan) = &s.settings.migration_plan {
        let mid = plan.migration_id.clone();
        storage_card = storage_card.child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text(format!(
                        "已规划迁移 {} 个文件（{} 字节，目标：{}）",
                        plan.file_count, plan.total_bytes, plan.target_display
                    ))
                    .font(t.caption())
                    .color(t.info)
                    .grow(1.0)
                    .wrap(),
                )
                .child(theme::action_btn(
                    t,
                    "storage-exec-btn",
                    "执行迁移",
                    true,
                    false,
                    move |s: &mut AppState, _| {
                        if let Some(d) = s.dispatcher() {
                            d.execute_storage_migration(mid.clone());
                        }
                    },
                )),
        );
    }

    if let Some(prog) = &s.settings.migration_progress {
        let pct = if prog.total_bytes > 0 {
            Some((prog.processed_bytes as f32 / prog.total_bytes as f32).clamp(0.0, 1.0))
        } else {
            None
        };
        let mut prog_row = col().w_full().gap(6.0).child(
            rune_kit::Progress::new(pct)
                .label(&format!(
                    "迁移阶段：{:?} ({}/{} 文件)",
                    prog.stage, prog.processed_files, prog.total_files
                ))
                .show_value()
                .build(t.kit),
        );
        if prog.cancellable {
            prog_row = prog_row.child(row().w_full().justify_end().child(theme::danger_btn(
                t,
                "storage-cancel-btn",
                "取消迁移",
                |s: &mut AppState, _| {
                    if let Some(d) = s.dispatcher() {
                        d.cancel_storage_migration();
                    }
                },
            )));
        }
        storage_card = storage_card.child(prog_row);
    }

    const MEDIA_KINDS: &[vedionotes_core::local_resources::ResourceKind] = &[
        vedionotes_core::local_resources::ResourceKind::Ffmpeg,
        vedionotes_core::local_resources::ResourceKind::YtDlp,
    ];
    let media_tools_card = super::resource_widgets::scoped_resource_section(
        s,
        t,
        "media-tools",
        "媒体处理工具（FFmpeg / yt-dlp）",
        "优先使用下方已保存的引用路径，其次自动回退到系统 PATH；小型 yt-dlp 启动器需通过「测试可用性」确认可运行。",
        MEDIA_KINDS,
        s.settings.media_manual_kind,
        &s.settings.media_manual_path_input,
        |st, k| st.settings.media_manual_kind = k,
        |st| &mut st.settings.media_manual_path_input,
    );

    col()
        .w_full()
        .gap(t.s4())
        .child(media_tools_card)
        .child(export_card)
        .child(cookie_card)
        .child(cache_card)
        .child(log_card)
        .child(storage_card)
}
