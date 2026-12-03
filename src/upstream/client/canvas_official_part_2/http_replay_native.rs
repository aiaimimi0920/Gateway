//! In-process Rust implementation of Gemini Canvas HTTP StreamGenerate replay.
//!
//! Replaces per-request `node scripts/gemini-canvas-http-replay-worker.mjs` subprocess
//! cold starts while preserving its URL query replacement, Cookie header override,
//! streaming idle budgets, early-stop markers, and error contract.

use super::*;
use crate::upstream::client::canvas_browser_part_1::append_utf8;
use reqwest::header::{
    HeaderMap as ReqwestHeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, COOKIE,
};

const MAX_REPLAY_BODY_BYTES: usize = 2_000_000;

fn replay_failed_error(provider: &str, message: impl Into<String>) -> GatewayError {
    let message = message.into();
    let mut err = classify_upstream_error(500, "", Some(provider));
    err.code = Some("gemini_canvas_http_replay_worker_failed".to_string());
    err.message = message;
    if err.http_status.is_none() {
        err.http_status = Some(500);
    }
    err
}

fn contains_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    let n = needle_lower.as_bytes();
    if n.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(n.len())
        .any(|window| window.eq_ignore_ascii_case(n))
}

fn body_indicates_browser_challenge(text: &str) -> bool {
    contains_ascii_case_insensitive(text, "google.com/sorry")
        || contains_ascii_case_insensitive(text, "systems have detected unusual traffic")
}

fn body_indicates_create_blocked(text: &str) -> bool {
    contains_ascii_case_insensitive(text, "can't create it right now")
        || contains_ascii_case_insensitive(text, "can't seem to create any")
        || contains_ascii_case_insensitive(text, "are you signed in")
        || text.contains("您登录了吗")
        || text.contains("似乎无法为您创建任何图片")
        || text.contains("所在的地区尚未开通图片创建功能")
}

fn body_includes_image_artifact(text: &str) -> bool {
    text.contains("image_generation_content")
        && (contains_ascii_case_insensitive(text, "googleusercontent")
            || contains_ascii_case_insensitive(text, "gstatic")
            || contains_ascii_case_insensitive(text, "blob:")
            || contains_ascii_case_insensitive(text, "data:image/"))
}

fn body_looks_like_image_short_ack(text: &str) -> bool {
    text.contains(r#"["wrb.fr",null,null,null,null,[13]]"#) && text.contains(r#""af.httprm""#)
}

fn body_contains_video_busy_message(text: &str) -> bool {
    text.contains(
        "I couldn't do that because I'm getting a lot of requests right now. Please try again later.",
    )
}

async fn collect_replay_response_body(
    response: &mut reqwest::Response,
    provider: &str,
    timeout_budget: Duration,
    operation: Option<&str>,
) -> Result<String, GatewayError> {
    let mut idle_budget = timeout_budget.min(Duration::from_secs(60));
    let mut pending_utf8 = Vec::new();
    let mut body_text = String::new();

    loop {
        let next_chunk = tokio::time::timeout(idle_budget, response.chunk()).await;
        let chunk = match next_chunk {
            Err(_) => {
                if body_text.trim().is_empty() {
                    return Err(replay_failed_error(provider, "stream-read-idle-timeout"));
                }
                break;
            }
            Ok(Err(error)) => {
                if !body_text.trim().is_empty() {
                    break;
                }
                return Err(replay_failed_error(provider, error.to_string()));
            }
            Ok(Ok(None)) => break,
            Ok(Ok(Some(bytes))) => bytes,
        };

        append_utf8(&mut body_text, &mut pending_utf8, &chunk);

        if operation == Some("video") {
            if body_contains_video_busy_message(&body_text) {
                break;
            }
            if body_text.contains("video_placeholder") {
                idle_budget = timeout_budget.min(Duration::from_secs(20));
            }
        }
        if body_indicates_browser_challenge(&body_text) || body_indicates_create_blocked(&body_text)
        {
            break;
        }
        if body_looks_like_image_short_ack(&body_text) {
            idle_budget = timeout_budget.min(Duration::from_secs(30));
        }
        if gemini_canvas::stream_generate_indicates_image_edit_async_followup_ready(&body_text) {
            idle_budget = timeout_budget.min(Duration::from_secs(45));
        }
        if body_text.contains("image_generation_content") {
            idle_budget = timeout_budget.min(Duration::from_secs(15));
        }
        if body_includes_image_artifact(&body_text) {
            // Drain any immediately trailing frame bytes without waiting out a full 2s sleep on EOF.
            let settle_deadline = Instant::now() + timeout_budget.min(Duration::from_secs(2));
            while body_text.len() < MAX_REPLAY_BODY_BYTES && Instant::now() < settle_deadline {
                let step = settle_deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(150));
                match tokio::time::timeout(step, response.chunk()).await {
                    Ok(Ok(Some(more))) => append_utf8(&mut body_text, &mut pending_utf8, &more),
                    _ => break,
                }
            }
            break;
        }
        if body_text.len() >= MAX_REPLAY_BODY_BYTES {
            break;
        }
    }

    if !pending_utf8.is_empty() {
        body_text.push(char::REPLACEMENT_CHARACTER);
    }
    Ok(body_text)
}

pub(super) async fn execute_reqwest_http_replay(
    client: &reqwest::Client,
    provider: &str,
    template: &gemini_canvas::GeminiCanvasTextStreamGenerateTemplate,
    session: &gemini_canvas::GeminiCanvasPureHttpSession,
    operation: Option<&str>,
    timeout_budget: Duration,
) -> Result<GeminiCanvasHttpReplayWorkerSuccess, GatewayError> {
    let url_raw = template.url.trim();
    if url_raw.is_empty() {
        return Err(replay_failed_error(provider, "missing url"));
    }
    let raw_post_data = template.raw_post_data.trim();
    if raw_post_data.is_empty() {
        return Err(replay_failed_error(provider, "missing rawPostData"));
    }
    let cookie_header = session.cookie_header.trim();
    if cookie_header.is_empty() {
        return Err(replay_failed_error(provider, "missing cookieHeader"));
    }

    let op_normalized = operation
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);
    let debug_enabled = std::env::var_os("GEMINI_CANVAS_HTTP_REPLAY_WORKER_DEBUG_DIR").is_some();
    if debug_enabled {
        let input = gemini_canvas_web_reverse_modular::build_http_replay_worker_input(
            url_raw,
            &template.query,
            &template.headers,
            raw_post_data,
            cookie_header,
            operation,
            timeout_budget,
        );
        if let Ok(encoded) = serde_json::to_vec(&input) {
            maybe_dump_gemini_canvas_http_replay_worker_debug(
                "input",
                operation.unwrap_or("unknown"),
                &encoded,
            );
        }
    }

    let mut request_url = reqwest::Url::parse(url_raw)
        .map_err(|err| replay_failed_error(provider, err.to_string()))?;
    if !template.query.is_empty() {
        request_url.set_query(None);
        {
            let mut pairs = request_url.query_pairs_mut();
            for (key, value) in &template.query {
                pairs.append_pair(key, value);
            }
        }
    }

    let mut headers = ReqwestHeaderMap::new();
    for (key, value) in &template.headers {
        if key.eq_ignore_ascii_case("cookie") {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(key.as_bytes()),
            HeaderValue::from_str(value),
        ) {
            headers.insert(name, val);
        }
    }
    let cookie_val = HeaderValue::from_str(cookie_header)
        .map_err(|err| replay_failed_error(provider, err.to_string()))?;
    headers.insert(COOKIE, cookie_val);

    let effective_timeout = timeout_budget.max(Duration::from_millis(1));
    let outcome = tokio::time::timeout(effective_timeout, async {
        let mut response = client
            .post(request_url)
            .headers(headers)
            .body(raw_post_data.to_string())
            .send()
            .await
            .map_err(|err| replay_failed_error(provider, err.to_string()))?;
        let status = response.status().as_u16();
        let final_url = response.url().to_string();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|val| val.to_str().ok())
            .map(str::to_string);
        let body_text = collect_replay_response_body(
            &mut response,
            provider,
            effective_timeout,
            op_normalized.as_deref(),
        )
        .await?;
        Ok::<_, GatewayError>((status, final_url, content_type, body_text))
    })
    .await
    .map_err(|_| replay_failed_error(provider, "gemini_canvas_http_replay_worker_timeout"))??;

    let (status, final_url, content_type, body_text) = outcome;
    if debug_enabled {
        let dump = serde_json::json!({
            "ok": true,
            "status": status,
            "finalUrl": final_url,
            "contentType": content_type,
            "bodyText": body_text,
        });
        if let Ok(encoded) = serde_json::to_vec(&dump) {
            maybe_dump_gemini_canvas_http_replay_worker_debug(
                "stdout",
                operation.unwrap_or("unknown"),
                &encoded,
            );
        }
    }

    Ok(GeminiCanvasHttpReplayWorkerSuccess {
        status,
        content_type,
        body_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn native_http_replay_replaces_query_overrides_cookie_and_stops_on_image_artifact() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let payload = r#")]}'\n[["wrb.fr","image_generation_content","https://lh3.googleusercontent.com/pic"]]"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                payload.len(),
                payload
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            req
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let template = gemini_canvas::GeminiCanvasTextStreamGenerateTemplate {
            url: format!("http://{addr}/_/BardChatUi/data/StreamGenerate?stale=1"),
            query: vec![("bl".into(), "boq_test".into()), ("rt".into(), "c".into())],
            form: Vec::new(),
            headers: std::collections::HashMap::from([
                ("Cookie".into(), "SID=stale".into()),
                ("X-Same-Domain".into(), "1".into()),
            ]),
            raw_post_data: "f.req=%5B%5D&at=xsrf123".into(),
        };
        let session = gemini_canvas::GeminiCanvasPureHttpSession {
            cookie_header: "SID=fresh; SAPISID=fresh_sap".into(),
            sapisid: "fresh_sap".into(),
            auth_user: "0".into(),
        };

        let out = execute_reqwest_http_replay(
            &client,
            "gemini_canvas_compatible",
            &template,
            &session,
            Some("image"),
            Duration::from_secs(5),
        )
        .await
        .unwrap();

        assert_eq!(out.status, 200);
        assert!(out.body_text.contains("image_generation_content"));
        let captured = server.await.unwrap();
        assert!(captured.starts_with("POST /_/BardChatUi/data/StreamGenerate?bl=boq_test&rt=c "));
        assert!(captured
            .to_ascii_lowercase()
            .contains("cookie: sid=fresh; sapisid=fresh_sap\r\n"));
        assert!(!captured.contains("SID=stale"));
    }

    #[tokio::test]
    async fn native_http_replay_rejects_empty_required_inputs() {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let template = gemini_canvas::GeminiCanvasTextStreamGenerateTemplate {
            url: String::new(),
            query: Vec::new(),
            form: Vec::new(),
            headers: Default::default(),
            raw_post_data: "f.req=1".into(),
        };
        let session = gemini_canvas::GeminiCanvasPureHttpSession {
            cookie_header: "SID=1".into(),
            sapisid: "1".into(),
            auth_user: "0".into(),
        };
        let err = execute_reqwest_http_replay(
            &client,
            "gemini_canvas_compatible",
            &template,
            &session,
            None,
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert_eq!(
            err.code.as_deref(),
            Some("gemini_canvas_http_replay_worker_failed")
        );
        assert_eq!(err.message, "missing url");
    }
}
