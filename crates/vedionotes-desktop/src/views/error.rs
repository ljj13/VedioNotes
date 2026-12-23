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
        "download_rate_limited" => "请求限流",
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
        .center()
        .padding(t.s6())
        .child(
            theme::card(t)
                .w(520.0)
                .border(t.hair, t.err.alpha(0.45))
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(theme::status_dot(t.err, 8.0))
                        .child(text("提炼任务未能完成").font(t.page_title()).color(t.text))
                        .child(rune::el().grow(1.0))
                        .child(theme::pill(t, code_label, t.err, t.err_soft)),
                )
                .child(text(msg).font(t.body()).color(t.text).wrap().selectable(true))
                .child(text(format!("建议：{recovery}")).font(t.caption()).color(t.text_secondary).wrap())
                .child(theme::divider(t))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(theme::action_btn(
                            t,
                            "err-open-logs",
                            "查看诊断日志",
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
