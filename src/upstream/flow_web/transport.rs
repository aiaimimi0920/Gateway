//! Bounded same-origin HTTP. Production exposes only the closed read operations.
use super::{failure, session::FlowCookies, snapshot, wire, FlowRead};
use crate::error::GatewayError;
use crate::upstream::gemini::web_reverse::redirect::{classify, Redirect};
use futures::StreamExt;
use rquest::header::{HeaderMap, HeaderValue};

const ORIGIN: &str = "https://flow.google.com";
const PAGE: &str = "https://flow.google.com/projects";
pub(super) const RPC: &str = "https://flow.google.com/_/AiSandboxAngularFrontend/data/batchexecute";

#[cfg(test)]
mod image_probe;

fn headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        "user-agent",
        HeaderValue::from_static(crate::protocol::gemini_web::GEMINI_WEB_DEFAULT_USER_AGENT),
    );
    headers.insert("accept", HeaderValue::from_static("*/*"));
    headers.insert(
        "accept-language",
        HeaderValue::from_static("en-US,en;q=0.9"),
    );
    headers
}

fn http_error(response: &rquest::Response) -> GatewayError {
    let status = response.status().as_u16();
    let (code, detail) = match (status, classify(response)) {
        (401, _) | (_, Some(Redirect::SignIn)) => {
            ("flow_web_login_required", "会话未通过认证，请重新登录。")
        }
        (_, Some(Redirect::Challenge)) => (
            "flow_web_unusual_activity",
            "Google 要求额外验证，未跟随跳转。",
        ),
        (_, Some(Redirect::Unexpected)) => {
            ("flow_web_unexpected_redirect", "遇到未知跳转，未跟随。")
        }
        (403, _) => ("flow_web_access_denied", "访问被拒绝，未认定为登录失效。"),
        (429, _) => ("flow_web_rate_limited", "请求受到限流，请稍后再试。"),
        (500..=599, _) => ("flow_web_upstream_unavailable", "上游服务暂不可用。"),
        _ => ("flow_web_http_failed", "请求失败，未自动重试。"),
    };
    let mut error = failure(code, &format!("Google Flow HTTP {status}：{detail}"));
    error.http_status = Some(status);
    error
}

pub(super) async fn body(
    response: rquest::Response,
    max: usize,
) -> Result<(String, HeaderMap), GatewayError> {
    if response.status().as_u16() != 200 {
        return Err(http_error(&response));
    }
    if response
        .content_length()
        .is_some_and(|size| size > max as u64)
    {
        return Err(failure(
            "flow_web_response_limit",
            "Flow HTTP 响应超过大小限制。",
        ));
    }
    let headers = response.headers().clone();
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| {
            failure(
                "flow_web_network_failed",
                "Flow HTTP 读取失败；私人详情已省略。",
            )
        })?;
        if bytes.len().saturating_add(chunk.len()) > max {
            return Err(failure(
                "flow_web_response_limit",
                "Flow HTTP 响应超过大小限制。",
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok((
        String::from_utf8(bytes)
            .map_err(|_| failure("flow_web_response_invalid", "Flow HTTP 响应编码无效。"))?,
        headers,
    ))
}

pub(super) async fn open(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
) -> Result<wire::Bootstrap, GatewayError> {
    let mut request_headers = headers();
    cookies.apply(PAGE, &mut request_headers)?;
    let response = client
        .get(PAGE)
        .headers(request_headers)
        .redirect(rquest::redirect::Policy::none())
        .send()
        .await
        .map_err(|_| {
            failure(
                "flow_web_network_failed",
                "Flow HTTP 连接失败；私人详情已省略。",
            )
        })?;
    let (html, response_headers) = body(response, 8 * 1024 * 1024).await?;
    let boot = wire::bootstrap(&html)?;
    cookies.receive(PAGE, &response_headers)?;
    Ok(boot)
}

pub(super) fn rpc_request(
    client: &rquest::Client,
    cookies: &FlowCookies,
    boot: &wire::Bootstrap,
    rpc_ids: &str,
    source: &str,
) -> Result<rquest::RequestBuilder, GatewayError> {
    let mut request_headers = headers();
    cookies.apply(RPC, &mut request_headers)?;
    for (key, value) in [
        ("origin", ORIGIN),
        ("referer", PAGE),
        ("x-same-domain", "1"),
        (
            "content-type",
            "application/x-www-form-urlencoded;charset=UTF-8",
        ),
    ] {
        request_headers.insert(
            rquest::header::HeaderName::from_bytes(key.as_bytes()).unwrap(),
            HeaderValue::from_static(value),
        );
    }
    Ok(client
        .post(RPC)
        .headers(request_headers)
        .redirect(rquest::redirect::Policy::none())
        .query(&[
            ("rpcids", rpc_ids),
            ("source-path", source),
            ("bl", &boot.build),
            ("f.sid", &boot.sid),
            ("hl", "en"),
            ("_reqid", "100001"),
            ("rt", "c"),
        ]))
}

pub(super) async fn read(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
    operation: FlowRead,
) -> Result<String, GatewayError> {
    let boot = open(client, cookies).await?;
    // Check membership in this very session, not a prior console result or a client claim.
    let source = if let FlowRead::Videos(id) = operation {
        let listing = fetch(client, cookies, &boot, FlowRead::Projects, "/projects").await?;
        snapshot::require_project(&listing, id)?;
        format!("/project/{id}")
    } else {
        "/projects".to_owned()
    };
    fetch(client, cookies, &boot, operation, &source).await
}

async fn fetch(
    client: &rquest::Client,
    cookies: &mut FlowCookies,
    boot: &wire::Bootstrap,
    operation: FlowRead,
    source: &str,
) -> Result<String, GatewayError> {
    let response = rpc_request(client, cookies, boot, operation.rpc_ids(), source)?
        .body(wire::form(operation, boot.at.as_deref()))
        .send()
        .await
        .map_err(|_| {
            failure(
                "flow_web_network_failed",
                "Flow HTTP 只读 RPC 连接失败；私人详情已省略。",
            )
        })?;
    let (text, response_headers) = body(response, wire::byte_limit(operation.rpc())).await?;
    cookies.receive(RPC, &response_headers)?;
    Ok(text)
}

#[cfg(test)]
#[tokio::test]
async fn flow_web_http_denial_does_not_imply_login_or_expose_redirect_data() {
    for (status, location, expected) in [
        (
            302,
            "https://accounts.google.com/ServiceLogin",
            "flow_web_login_required",
        ),
        (
            303,
            "https://www.google.com/sorry/index",
            "flow_web_unusual_activity",
        ),
        (
            307,
            "https://accounts.google.com.invalid/signin",
            "flow_web_unexpected_redirect",
        ),
        (304, "", "flow_web_http_failed"),
        (401, "", "flow_web_login_required"),
        (403, "", "flow_web_access_denied"),
        (429, "", "flow_web_rate_limited"),
        (503, "", "flow_web_upstream_unavailable"),
    ] {
        let response = axum::http::Response::builder()
            .status(status)
            .header("location", format!("{location}?private=1"))
            .body("private body")
            .unwrap();
        let error = body(response.into(), 1024).await.unwrap_err();
        assert_eq!(error.code.as_deref(), Some(expected));
        assert_eq!(error.http_status, Some(status));
        assert!(!error.message.contains("private"));
        assert!(!error.retryable);
    }
}
