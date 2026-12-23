//! Live 4-stage distillation progress view with telemetry, fallback notice, and real cancel.

use rune::{El, ScrollSpec, col, row, text};
use vedionotes_core::domain::TaskStage;

use crate::state::{AppState, Route};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let pct = s.task.progress.as_ref().map(|p| p.percent).unwrap_or(0);
    let stage = s
        .task
        .progress
        .as_ref()
        .map(|p| p.stage)
        .unwrap_or(TaskStage::Downloading);
    let msg = s
        .task
        .progress
        .as_ref()
        .map(|p| p.message.as_str())
        .unwrap_or("正在初始化流水线…");

    let stage_index = match stage {
        TaskStage::Downloading | TaskStage::SubtitleFetching => 0,
        TaskStage::PreparingAudio => 1,
        TaskStage::Transcribing => 2,
        TaskStage::Distilling | TaskStage::CapturingScreenshots | TaskStage::Saving => 3,
        TaskStage::Complete => 4,
    };

    let elapsed = format!(
        "{:02}:{:02}",
        (s.task.elapsed_secs as u64) / 60,
        (s.task.elapsed_secs as u64) % 60
    );

    let stages = [
        ("01", "获取来源", "字幕优先 / 音频抓取"),
        ("02", "音频规范", "16 kHz 单声道提取"),
        ("03", "语音转写", "本地或在线 ASR 推理"),
        ("04", "核心提炼", "AI 总结与落盘保存"),
    ];

    let mut stepper = row().w_full().gap(t.s3());
    for (i, (num, title, hint)) in stages.iter().enumerate() {
        let done = i < stage_index || pct == 100;
        let current = i == stage_index && pct < 100;
        let border_c = if done {
            t.ok
        } else if current {
            t.accent
        } else {
            t.border_subtle
        };
        let fill_c = if done {
            t.ok_soft
        } else if current {
            t.accent_soft
        } else {
            t.bg_elevated
        };
        stepper = stepper.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .padding(t.s3())
                .radius(t.r_md())
                .fill(fill_c)
                .border(t.hair, border_c)
                .gap(4.0)
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(text(*num).font(t.mono()).color(if done {
                            t.ok
                        } else if current {
                            t.accent
                        } else {
                            t.text_muted
                        }))
                        .child(text(*title).font(t.body_medium()).color(t.text)),
                )
                .child(text(*hint).font(t.caption()).color(t.text_muted).truncate()),
        );
    }

    let progress_bar = rune_kit::Progress::new(Some(pct as f32 / 100.0))
        .label("提炼进度")
        .value_text(format!("{pct}%"))
        .show_value()
        .height(8.0)
        .build(t.kit);

    let mut main_card = theme::card(t)
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(text(msg).font(t.section_title()).color(t.text).grow(1.0))
                .child(theme::pill(
                    t,
                    &format!("已用 {elapsed}"),
                    t.info,
                    t.info_soft,
                ))
                .child(theme::pill(
                    t,
                    &format!("{pct}%"),
                    t.accent,
                    t.accent_soft,
                )),
        )
        .child(progress_bar)
        .child(stepper)
        .child(theme::divider(t))
        .child(theme::kv_row(t, "输入来源", &s.task.active_source_label, true))
        .child(theme::kv_row(t, "转写服务", &s.task.active_transcription_label, false))
        .child(theme::kv_row(t, "总结服务", &s.task.active_summary_label, false));

    if let Some(dl) = s.task.progress.as_ref().and_then(|p| p.download.as_ref()) {
        let mb = dl.downloaded_bytes as f64 / 1024.0 / 1024.0;
        let spd = dl
            .speed_bytes_per_second
            .map(|v| format!("{:.2} MB/s", v as f64 / 1024.0 / 1024.0))
            .unwrap_or_else(|| "计算中".into());
        let eta = dl
            .eta_seconds
            .map(|sec| format!("{sec}s"))
            .unwrap_or_else(|| "-".into());
        let phase_label = match dl.phase.as_str() {
            "completed" | "complete" | "done" => "已完成",
            "downloading" => "下载中",
            "preparing" | "queued" | "pending" => "准备中",
            "failed" | "error" => "失败",
            other => other,
        };
        main_card = main_card.child(theme::kv_row(
            t,
            "下载遥测",
            &format!("{phase_label} · {mb:.2} MB · 速率 {spd} · ETA {eta}"),
            true,
        ));
    }

    if let Some(fb) = &s.task.fallback_notice {
        let reason_label = match fb.reason.as_str() {
            "quota_exhausted" => "配额已用尽",
            "rate_limited" => "触发限流",
            "auth_failed" | "unauthorized" => "鉴权失败",
            "timeout" => "请求超时",
            "network_error" => "网络异常",
            other => other,
        };
        main_card = main_card.child(
            row()
                .w_full()
                .padding(10.0)
                .radius(t.r_md())
                .fill(t.warn_soft)
                .border(t.hair, t.warn.alpha(0.45))
                .gap(8.0)
                .child(theme::status_dot(t.warn, 7.0))
                .child(
                    text(format!(
                        "已自动回退：{} → {}（{}）",
                        fb.from_profile_name, fb.to_profile_name, reason_label
                    ))
                    .font(t.caption())
                    .color(t.warn)
                    .wrap(),
                ),
        );
    }

    col()
        .key("view-progress")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(t.s6())
        .gap(t.s4())
        .child(theme::page_header(
            t,
            "正在提炼笔记",
            "切换至笔记库或设置不会中断后台任务",
            Some(
                row()
                    .gap(8.0)
                    .child(theme::action_btn(
                        t,
                        "progress-bg-btn",
                        "后台继续",
                        false,
                        false,
                        |s: &mut AppState, _| s.nav.route = Route::Library,
                    ))
                    .child(theme::danger_btn(t, "progress-cancel-btn", "取消任务", |s: &mut AppState, _| {
                        if let (Some(tid), Some(d)) = (s.task.active_task_id.clone(), s.dispatcher()) {
                            d.cancel_distillation(tid);
                        }
                        s.task.running = false;
                        s.nav.route = Route::Create;
                        s.push_toast("已发送取消请求", false);
                    })),
            ),
        ))
        .child(main_card)
}
