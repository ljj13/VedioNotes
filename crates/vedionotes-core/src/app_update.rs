//! Manual GitHub release lookup used by the About page.

use crate::domain::AppError;
use serde::Serialize;
use serde_json::Value;
use url::Url;

const RELEASE_LATEST_URL: &str = "https://github.com/ljj13/VedioNotes/releases/latest";
const RELEASE_API_URL: &str = "https://api.github.com/repos/ljj13/VedioNotes/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
/// Result of a manual update lookup.
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
}

/// Check the latest public GitHub release without downloading anything.
pub async fn check_for_update() -> Result<AppUpdateInfo, AppError> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    tokio::task::spawn_blocking(move || lookup_latest_release(&current_version))
        .await
        .map_err(|_| update_transport_error())?
}

fn update_http_client() -> Result<&'static reqwest::blocking::Client, AppError> {
    static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    let built = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(concat!("VedioNotes/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| update_transport_error())?;
    Ok(CLIENT.get_or_init(|| built))
}

fn lookup_latest_release(current_version: &str) -> Result<AppUpdateInfo, AppError> {
    lookup_latest_release_page(current_version)
        .or_else(|_| lookup_latest_release_api(current_version))
}

fn lookup_latest_release_page(current_version: &str) -> Result<AppUpdateInfo, AppError> {
    let response = update_http_client()?
        .get(RELEASE_LATEST_URL)
        .send()
        .map_err(|_| update_transport_error())?;

    let status = response.status();
    if !status.is_success() {
        return Err(update_status_error(status.as_u16()));
    }

    let release_url = response.url().to_string();
    let latest_version =
        release_version_from_url(&release_url).ok_or_else(update_response_error)?;
    let has_update = is_newer_version(current_version, &latest_version);

    Ok(AppUpdateInfo {
        current_version: current_version.to_string(),
        latest_version: has_update.then_some(latest_version),
        has_update,
        release_name: None,
        release_notes: None,
        release_url: is_official_release_url(&release_url).then_some(release_url),
    })
}

fn lookup_latest_release_api(current_version: &str) -> Result<AppUpdateInfo, AppError> {
    let response = update_http_client()?
        .get(RELEASE_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| update_transport_error())?;

    let status = response.status();
    if !status.is_success() {
        return Err(update_status_error(status.as_u16()));
    }

    let release: Value = response.json().map_err(|_| update_response_error())?;
    let latest_tag = string_field(&release, "tag_name").ok_or_else(update_response_error)?;
    let latest_version = normalize_version(&latest_tag);
    if latest_version.is_empty() {
        return Err(update_response_error());
    }

    let has_update = is_newer_version(current_version, &latest_version);
    let release_url = string_field(&release, "html_url").filter(|url| is_official_release_url(url));

    Ok(AppUpdateInfo {
        current_version: current_version.to_string(),
        latest_version: has_update.then_some(latest_version),
        has_update,
        release_name: string_field(&release, "name"),
        release_notes: string_field(&release, "body"),
        release_url,
    })
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn normalize_version(value: &str) -> String {
    value.trim().trim_start_matches(['v', 'V']).to_string()
}

fn is_newer_version(current_version: &str, latest_version: &str) -> bool {
    let current = version_numbers(current_version);
    let latest = version_numbers(latest_version);
    let length = current.len().max(latest.len());

    for index in 0..length {
        let left = current.get(index).copied().unwrap_or(0);
        let right = latest.get(index).copied().unwrap_or(0);
        if right > left {
            return true;
        }
        if right < left {
            return false;
        }
    }
    false
}

fn version_numbers(value: &str) -> Vec<u64> {
    value
        .split(['.', '-', '+', ' '])
        .map_while(|part| part.parse::<u64>().ok())
        .collect()
}

fn is_official_release_url(value: &str) -> bool {
    Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.host_str() == Some("github.com")
            && url.path().starts_with("/ljj13/VedioNotes/releases")
    })
}

fn release_version_from_url(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || !url.path().starts_with("/ljj13/VedioNotes/releases/tag/")
    {
        return None;
    }

    url.path_segments()?
        .last()
        .map(normalize_version)
        .filter(|version| !version.is_empty())
}

fn update_transport_error() -> AppError {
    AppError::new(
        "UPDATE_CHECK_NETWORK_FAILED",
        "无法连接 GitHub 更新服务。",
        "请检查网络连接后重新点击「检查更新」。",
    )
    .retryable(true)
}

fn update_status_error(status: u16) -> AppError {
    if status == 403 || status == 429 {
        AppError::new(
            "UPDATE_CHECK_RATE_LIMITED",
            "GitHub 更新接口暂时限制了请求。",
            "请稍后重新检查更新。",
        )
        .retryable(true)
    } else {
        AppError::new(
            "UPDATE_CHECK_HTTP_FAILED",
            format!("检查更新失败（HTTP {status}）。"),
            "请稍后重新检查更新。",
        )
        .retryable(true)
    }
}

fn update_response_error() -> AppError {
    AppError::new(
        "UPDATE_CHECK_RESPONSE_INVALID",
        "GitHub 返回了无法识别的更新信息。",
        "请稍后重新检查更新，或直接打开发布页查看。",
    )
    .retryable(true)
}
