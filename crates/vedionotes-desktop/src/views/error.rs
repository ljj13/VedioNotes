//! Sanitized error recovery view with Retry, Back, and Open Logs actions.

use rune::{El, col, row, text};

use crate::state::{AppState, Route, SettingsTab};
use crate::theme::{self, Tokens};

pub fn view(s: &AppState, t: Tokens) -> El {
    let (code, msg, recovery) = match &s.task.last_error {
        Some(e) => (e.code.as_str(), e.message.as_str(), e.recovery.as_str()),
        None => ("unknown_error", "任务执行失败。", "请返回新建页重试或查看诊断日志。"),
    };

    let code_label = match code {
        "download_rate_limited" => "下载受限",
        "download_failed" => "下载失败",
        "transcription_failed" => "转写失败",
        "auth_failed" | "unauthorized" => "鉴权失败",
        "network_error" => "网络异常",
        "timeout" => "请求超时",
        "missing_ffmpeg" => "缺少 FFmpeg",
        "cancelled" => "已取消",
        _ => "任务异常",
    };

    col()
        .key("view-error")
        .w_full()
        .h_full()
        .items_center().min_h(0.0).scroll(rune::ScrollSpec::default())
        .padding(t.s6()).pt(t.s6() + crate::glass::top_inset(t))
        .child(
            theme::card(t)
                .w_full().max_w(520.0)
                .border(t.hair, t.err.alpha(0.45))
                .child(text(code_label).font(t.page_title()).color(t.err))
                .child(text(msg).font(t.body()).color(t.text).wrap().selectable(true))
                .child(text(format!("建议：{recovery}")).font(t.body()).color(t.text_secondary).wrap())
                .child(text("可在「数据与存储」页查看诊断日志。").font(t.caption()).color(t.text_muted).wrap())
                .child(
                    row()
                        .w_full()
                        .justify_end().flex_wrap()
                        .gap(8.0)
                        .child(theme::action_btn(
                            t,
                            "err-open-logs",
                            "打开数据与存储",
                            false,
                            false,
                            |s: &mut AppState, _| {
                                s.nav.settings_tab = SettingsTab::Data;
                                s.nav.route = Route::Settings;
                            },
                        ))
                        .child(theme::action_btn(
                            t,
                            "err-back-create",
                            "返回新建",
                            true,
                            false,
                            |s: &mut AppState, _| s.nav.route = Route::Create,
                        )),
                ),
        )
}
