//! Multi-protocol live model discovery (OpenAI Compatible, OpenAI Responses,
//! Anthropic Messages, Google Gemini) with pagination, timeout, cancellation,
//! response size bounds, and capability classification.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;
use url::Url;

use crate::model_services::{classify_model, DiscoveredModel, ModelSource};
use crate::provider_catalog::SummaryProtocolKind;
use crate::providers::endpoint::{self, EndpointKind};
use crate::providers::error::{self, ProviderError, ProviderErrorKind};

const MAX_DISCOVERY_PAGES: usize = 10;
const MAX_DISCOVERY_BODY_BYTES: usize = 4 * 1024 * 1024;
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Result of querying a provider's live model listing API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveDiscoveryOutcome {
    Success(Vec<DiscoveredModel>),
    Unsupported,
}

fn discovery_client() -> Result<&'static reqwest::Client, ProviderError> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    let built = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(error::err_network)?;
    Ok(CLIENT.get_or_init(|| built))
}

fn ensure_not_cancelled(cancel: &AtomicBool) -> Result<(), ProviderError> {
    if cancel.load(Ordering::SeqCst) {
        Err(error::err_cancelled())
    } else {
        Ok(())
    }
}

fn resolve_google_models_url(base_url: &str, page_token: Option<&str>) -> Result<Url, ProviderError> {
    let mut url = Url::parse(base_url.trim()).map_err(|_| {
        ProviderError::new(
            ProviderErrorKind::ProviderError,
            "API 基础地址无效。",
            "请输入以 http:// 或 https:// 开头的有效地址。",
        )
    })?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(ProviderError::new(
            ProviderErrorKind::ProviderError,
            "API 基础地址无效。",
            "请输入以 http:// 或 https:// 开头的有效地址。",
        ));
    }
    let path = url.path().trim_end_matches('/');
    let api_root = if path.ends_with("/v1beta") {
        path.to_string()
    } else if path.is_empty() {
        "/v1beta".to_string()
    } else {
        format!("{path}/v1beta")
    };
    url.set_path(&format!("{api_root}/models"));
    url.set_fragment(None);
    url.set_query(None);
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("pageSize", "100");
        if let Some(tok) = page_token {
            qp.append_pair("pageToken", tok);
        }
    }
    Ok(url)
}

async fn send_request(req: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
    #[cfg(test)]
    if let Ok(pipe) = tests::MOCK_PIPE.try_with(Clone::clone) {
        return tests::send_over_pipe(req, pipe).await;
    }
    req.send().await
}

async fn read_bounded_json(
    mut response: reqwest::Response,
    cancel: &AtomicBool,
) -> Result<Value, ProviderError> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(ProviderError::new(
            ProviderErrorKind::AuthenticationFailed,
            format!("模型列表请求认证失败（HTTP {}）。", status.as_u16()),
            "请检查 API Key 是否正确或是否具有模型读取权限。",
        )
        .with_http_status(status.as_u16()));
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(ProviderError::new(
            ProviderErrorKind::RateLimited,
            "请求频率受限（HTTP 429）。",
            "请稍后点击刷新重试。",
        )
        .with_http_status(status.as_u16()));
    }
    if !status.is_success() {
        return Err(ProviderError::new(
            ProviderErrorKind::ProviderError,
            format!("模型列表接口返回错误（HTTP {}）。", status.as_u16()),
            "请检查 Base URL、协议类型及网络状态。",
        )
        .with_http_status(status.as_u16()));
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(error::err_network)? {
        ensure_not_cancelled(cancel)?;
        if bytes.len().saturating_add(chunk.len()) > MAX_DISCOVERY_BODY_BYTES {
            return Err(error::err_invalid_response("模型列表响应超过安全大小限制。"));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice::<Value>(&bytes).map_err(|_| {
        ProviderError::new(
            ProviderErrorKind::InvalidResponse,
            "服务商返回的模型列表不是有效的 JSON。",
            "请确认协议与端点地址是否正确，或手动添加模型 ID。",
        )
    })
}

/// Fetch models directly from a provider using its protocol, base URL, and optional API key.
/// Never logs or persists `api_key`.
pub async fn fetch_provider_models(
    protocol: SummaryProtocolKind,
    base_url: &str,
    api_key: &str,
    cancel: &AtomicBool,
) -> Result<LiveDiscoveryOutcome, ProviderError> {
    ensure_not_cancelled(cancel)?;
    let client = discovery_client()?;
    let trimmed_key = api_key.trim();

    let mut collected = Vec::new();
    let mut seen = HashSet::new();

    match protocol {
        SummaryProtocolKind::Google => {
            let mut page_token: Option<String> = None;
            for _ in 0..MAX_DISCOVERY_PAGES {
                ensure_not_cancelled(cancel)?;
                let url = resolve_google_models_url(base_url, page_token.as_deref())?;
                let mut req = client.get(url);
                if !trimmed_key.is_empty() {
                    req = req.header("x-goog-api-key", trimmed_key);
                }
                let resp = send_request(req).await.map_err(error::err_network)?;
                if matches!(resp.status(), StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED) {
                    return Ok(LiveDiscoveryOutcome::Unsupported);
                }
                let json = read_bounded_json(resp, cancel).await?;
                let Some(arr) = json.get("models").and_then(Value::as_array) else {
                    return Err(error::err_invalid_response(
                        "Gemini 模型列表响应缺少 models 字段。",
                    ));
                };
                for item in arr {
                    let Some(raw_name) = item.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    let id = raw_name.strip_prefix("models/").unwrap_or(raw_name).trim();
                    if id.is_empty() || !seen.insert(id.to_string()) {
                        continue;
                    }
                    let display_name = item
                        .get("displayName")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let context_length = item.get("inputTokenLimit").and_then(Value::as_u64);
                    collected.push(DiscoveredModel {
                        id: id.to_string(),
                        display_name,
                        capability: classify_model(id, Some(item)),
                        capability_override: None,
                        source: ModelSource::Remote,
                        context_length,
                    });
                }
                page_token = json
                    .get("nextPageToken")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                if page_token.is_none() {
                    break;
                }
            }
        }
        SummaryProtocolKind::Anthropic => {
            let mut after_id: Option<String> = None;
            for _ in 0..MAX_DISCOVERY_PAGES {
                ensure_not_cancelled(cancel)?;
                let mut url = endpoint::resolve_endpoint(base_url, EndpointKind::Models)?;
                {
                    let mut qp = url.query_pairs_mut();
                    qp.append_pair("limit", "100");
                    if let Some(after) = after_id.as_deref() {
                        qp.append_pair("after_id", after);
                    }
                }
                let mut req = client
                    .get(url)
                    .header("anthropic-version", ANTHROPIC_VERSION);
                if !trimmed_key.is_empty() {
                    req = req.header("x-api-key", trimmed_key);
                }
                let resp = send_request(req).await.map_err(error::err_network)?;
                if matches!(resp.status(), StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED) {
                    return Ok(LiveDiscoveryOutcome::Unsupported);
                }
                let json = read_bounded_json(resp, cancel).await?;
                let Some(arr) = json.get("data").and_then(Value::as_array) else {
                    return Err(error::err_invalid_response(
                        "Anthropic 模型列表响应缺少 data 字段。",
                    ));
                };
                for item in arr {
                    let Some(id) = item.get("id").and_then(Value::as_str).map(str::trim) else {
                        continue;
                    };
                    if id.is_empty() || !seen.insert(id.to_string()) {
                        continue;
                    }
                    let display_name = item
                        .get("display_name")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    collected.push(DiscoveredModel {
                        id: id.to_string(),
                        display_name,
                        capability: classify_model(id, Some(item)),
                        capability_override: None,
                        source: ModelSource::Remote,
                        context_length: None,
                    });
                }
                let has_more = json.get("has_more").and_then(Value::as_bool).unwrap_or(false);
                after_id = if has_more {
                    json.get("last_id")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                } else {
                    None
                };
                if after_id.is_none() {
                    break;
                }
            }
        }
        SummaryProtocolKind::OpenAiCompatible | SummaryProtocolKind::OpenAiResponses => {
            let mut cursor: Option<String> = None;
            for _ in 0..MAX_DISCOVERY_PAGES {
                ensure_not_cancelled(cancel)?;
                let mut url = endpoint::resolve_endpoint(base_url, EndpointKind::Models)?;
                if let Some(after) = cursor.as_deref() {
                    url.query_pairs_mut().append_pair("after", after);
                }
                let mut req = client.get(url);
                if !trimmed_key.is_empty() {
                    req = req.header("Authorization", format!("Bearer {trimmed_key}"));
                }
                let resp = send_request(req).await.map_err(error::err_network)?;
                if matches!(resp.status(), StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED) {
                    return Ok(LiveDiscoveryOutcome::Unsupported);
                }
                let json = read_bounded_json(resp, cancel).await?;
                let arr = json
                    .get("data")
                    .and_then(Value::as_array)
                    .or_else(|| json.as_array())
                    .ok_or_else(|| {
                        error::err_invalid_response("模型列表响应缺少 data 字段。")
                    })?;
                let mut last_seen_id: Option<String> = None;
                let mut added_any = false;
                for item in arr {
                    let Some(id) = item.get("id").and_then(Value::as_str).map(str::trim) else {
                        continue;
                    };
                    if id.is_empty() || !seen.insert(id.to_string()) {
                        continue;
                    }
                    added_any = true;
                    last_seen_id = Some(id.to_string());
                    let display_name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|n| !n.trim().is_empty() && *n != id)
                        .map(str::to_string);
                    let context_length = item
                        .get("context_length")
                        .or_else(|| item.get("context_window"))
                        .and_then(Value::as_u64);
                    collected.push(DiscoveredModel {
                        id: id.to_string(),
                        display_name,
                        capability: classify_model(id, Some(item)),
                        capability_override: None,
                        source: ModelSource::Remote,
                        context_length,
                    });
                }
                let has_more = json.get("has_more").and_then(Value::as_bool).unwrap_or(false);
                if has_more && added_any {
                    cursor = json
                        .get("last_id")
                        .or_else(|| json.get("next_page"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or(last_seen_id);
                } else {
                    break;
                }
            }
        }
    }

    collected.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(LiveDiscoveryOutcome::Success(collected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    // Use the same HTTP/1 response bytes and request builder on hosts that
    // forbid listeners. The pipe is scoped to a single mock request sequence.
    type Pipe = tokio::sync::mpsc::Sender<tokio::io::DuplexStream>;
    tokio::task_local! { pub(super) static MOCK_PIPE: Pipe; }

    pub(super) async fn send_over_pipe(
        req: reqwest::RequestBuilder,
        pipe: Pipe,
    ) -> reqwest::Result<reqwest::Response> {
        let mut request: hyper::Request<reqwest::Body> = req.build()?.try_into()?;
        let host = request.uri().authority().unwrap().to_string();
        request.headers_mut().insert("host", host.parse().unwrap());
        *request.uri_mut() = request.uri().path_and_query().unwrap().as_str().parse().unwrap();
        let (client, server) = tokio::io::duplex(8192);
        pipe.send(server).await.unwrap();
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(client))
                .await.unwrap();
        tokio::spawn(connection);
        Ok(sender.send_request(request).await.unwrap().map(reqwest::Body::wrap).into())
    }

    enum Mock {
        Tcp(String),
        Memory(Pipe),
    }

    impl Mock {
        async fn fetch(self, protocol: SummaryProtocolKind, key: &str, cancel: &AtomicBool)
            -> Result<LiveDiscoveryOutcome, ProviderError>
        {
            match self {
                Self::Tcp(url) => fetch_provider_models(protocol, &url, key, cancel).await,
                Self::Memory(pipe) => MOCK_PIPE.scope(pipe,
                    fetch_provider_models(protocol, "http://localhost", key, cancel)).await,
            }
        }
    }

    async fn reply(mut sock: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
                   status: u16, body: String) {
        let mut buf = [0u8; 4096];
        let n = sock.read(&mut buf).await.unwrap();
        assert!(buf[..n].starts_with(b"GET "));
        let resp = format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        sock.write_all(resp.as_bytes()).await.unwrap();
    }

    async fn spawn_mock_server(responses: Vec<(u16, String)>) -> (Mock, tokio::task::JoinHandle<()>) {
        match TcpListener::bind("127.0.0.1:0").await {
            Ok(listener) => {
                let addr = listener.local_addr().unwrap();
                (Mock::Tcp(format!("http://{addr}")), tokio::spawn(async move {
                    for (status, body) in responses {
                        reply(listener.accept().await.unwrap().0, status, body).await;
                    }
                }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                eprintln!("TCP listener denied, exercising HTTP/1 over tokio::io::duplex");
                let (tx, mut rx) = tokio::sync::mpsc::channel(1);
                (Mock::Memory(tx), tokio::spawn(async move {
                    for (status, body) in responses {
                        reply(rx.recv().await.unwrap(), status, body).await;
                    }
                }))
            }
            Err(e) => panic!("mock listener: {e}"),
        }
    }

    #[tokio::test]
    async fn openai_discovery_paginates_and_classifies_mimo_tts() {
        let page1 = r#"{"data":[{"id":"mimo-v2-tts"},{"id":"mimo-v2.5-flash"}],"has_more":true,"last_id":"mimo-v2.5-flash"}"#.to_string();
        let page2 = r#"{"data":[{"id":"text-embedding-3-small"}],"has_more":false}"#.to_string();
        let (base, h) = spawn_mock_server(vec![(200, page1), (200, page2)]).await;
        let cancel = AtomicBool::new(false);
        let out = base.fetch(SummaryProtocolKind::OpenAiCompatible, "k", &cancel)
            .await
            .unwrap();
        h.await.unwrap();
        let LiveDiscoveryOutcome::Success(models) = out else {
            panic!("expected success");
        };
        assert_eq!(models.len(), 3);
        let tts = models.iter().find(|m| m.id == "mimo-v2-tts").unwrap();
        assert!(!tts.is_summary_compatible());
        let chat = models.iter().find(|m| m.id == "mimo-v2.5-flash").unwrap();
        assert!(chat.is_summary_compatible());
    }

    #[tokio::test]
    async fn google_discovery_strips_prefix_and_reads_methods() {
        let body = r#"{"models":[{"name":"models/gemini-2.5-pro","displayName":"Gemini 2.5 Pro","supportedGenerationMethods":["generateContent"]},{"name":"models/text-embedding-004","supportedGenerationMethods":["embedContent"]}]}"#.to_string();
        let (base, h) = spawn_mock_server(vec![(200, body)]).await;
        let cancel = AtomicBool::new(false);
        let out = base.fetch(SummaryProtocolKind::Google, "k", &cancel)
            .await
            .unwrap();
        h.await.unwrap();
        let LiveDiscoveryOutcome::Success(models) = out else {
            panic!("expected success");
        };
        assert_eq!(models.len(), 2);
        assert!(models.iter().any(|m| m.id == "gemini-2.5-pro" && m.is_summary_compatible()));
        assert!(models.iter().any(|m| m.id == "text-embedding-004" && !m.is_summary_compatible()));
    }

    #[tokio::test]
    async fn discovery_handles_401_404_500_and_malformed_json() {
        let cancel = AtomicBool::new(false);

        let (base, h) = spawn_mock_server(vec![(401, "{}".into())]).await;
        let err = base.fetch(SummaryProtocolKind::OpenAiCompatible, "bad", &cancel)
            .await
            .unwrap_err();
        h.await.unwrap();
        assert_eq!(err.kind, ProviderErrorKind::AuthenticationFailed);

        let (base, h) = spawn_mock_server(vec![(404, "{}".into())]).await;
        let res = base.fetch(SummaryProtocolKind::Anthropic, "k", &cancel)
            .await
            .unwrap();
        h.await.unwrap();
        assert_eq!(res, LiveDiscoveryOutcome::Unsupported);

        let (base, h) = spawn_mock_server(vec![(500, "boom".into())]).await;
        let err = base.fetch(SummaryProtocolKind::OpenAiCompatible, "k", &cancel)
            .await
            .unwrap_err();
        h.await.unwrap();
        assert_eq!(err.kind, ProviderErrorKind::ProviderError);

        let (base, h) = spawn_mock_server(vec![(200, "not-json".into())]).await;
        let err = base.fetch(SummaryProtocolKind::OpenAiCompatible, "k", &cancel)
            .await
            .unwrap_err();
        h.await.unwrap();
        assert_eq!(err.kind, ProviderErrorKind::InvalidResponse);
    }
}
