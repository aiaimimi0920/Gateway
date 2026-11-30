use super::*;
use crate::protocol::responses::normalize_responses;
use serde_json::json;

const UA: &str = "opencode/latest/2.4.2/cli";
const PROJECT_ID: &str = "0123456789abcdef0123456789abcdef01234567";
const B3_VALUE: &str = "0123456789abcdef0123456789abcdef-0123456789abcdef-1-fedcba9876543210";
const TP_VALUE: &str = "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01";

fn run(body: serde_json::Value, pairs: &[(&str, &str)]) -> PipelineContext {
    let mut ctx = PipelineContext::new(normalize_responses(body).unwrap(), None);
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        headers.append(
            axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            value.parse().unwrap(),
        );
    }
    super::super::session_hints::capture(&mut ctx, &headers);
    capture(&mut ctx, &headers);
    ctx
}

#[test]
fn opencode_cli_entrance_identity_is_kept_verbatim() {
    let ctx = run(
        json!({"input": "hi", "prompt_cache_key": "ses_root_cli_1"}),
        &[
            ("user-agent", UA),
            ("x-opencode-client", "cli"),
            ("x-opencode-project", PROJECT_ID),
            ("x-opencode-session", "ses_root_cli_1"),
            ("x-opencode-session-id", "ses_child_cli_2"),
            ("x-opencode-parent-session-id", "ses_root_cli_1"),
            ("x-session-affinity", "ses_root_cli_1"),
            ("b3", B3_VALUE),
            ("traceparent", TP_VALUE),
        ],
    );
    let h = &ctx.request_headers;
    assert_eq!(h[CONTEXT], "ses_root_cli_1");
    assert_eq!(h[SESSION_ID], "ses_child_cli_2");
    assert_eq!(h[PARENT], "ses_root_cli_1");
    assert_eq!(h[USER_AGENT], UA);
    assert_eq!(h[CLIENT], "cli");
    assert_eq!(h[PROJECT], PROJECT_ID);
    assert_eq!(
        (h[B3].as_str(), h[TRACEPARENT].as_str()),
        (B3_VALUE, TP_VALUE)
    );
    assert!(h
        .keys()
        .all(|k| k.starts_with(PREFIX) || k == "traceparent"));
}

#[test]
fn opencode_cli_identity_requires_a_consistent_cli_user_agent() {
    for (ua, client) in [
        ("opencode/latest/2.4.2/desktop", "cli"),
        ("codex_cli_rs/0.200.0", "cli"),
        ("opencode/latest/2.4.2/cli\u{1}", "cli"),
    ] {
        let Ok(ua_value) = axum::http::HeaderValue::from_str(ua) else {
            continue;
        };
        let mut ctx =
            PipelineContext::new(normalize_responses(json!({"input":"hi"})).unwrap(), None);
        let mut headers = HeaderMap::new();
        headers.insert("user-agent", ua_value);
        headers.insert("x-opencode-client", client.parse().unwrap());
        headers.insert("b3", B3_VALUE.parse().unwrap());
        capture(&mut ctx, &headers);
        assert!(!ctx.request_headers.contains_key(USER_AGENT), "{ua}");
        assert!(!ctx.request_headers.contains_key(B3), "{ua}");
    }
}

#[test]
fn codex_entrance_gets_a_stable_hashed_cli_affinity() {
    let by_header = run(
        json!({"input": "hi"}),
        &[("session_id", "019a-codex-thread")],
    );
    let by_cache_key = run(
        json!({"input": "hi", "prompt_cache_key": "019a-codex-thread"}),
        &[("user-agent", "codex_cli_rs/0.200.0")],
    );
    let expected = affinity_for("019a-codex-thread");
    assert_eq!(by_header.request_headers[CONTEXT], expected);
    assert_eq!(by_cache_key.request_headers[CONTEXT], expected);
    assert!(!expected.contains("codex"));
    assert_eq!(expected.len(), 4 + 64);
    assert!(!by_cache_key.request_headers.contains_key(USER_AGENT));
    assert!(run(json!({"input": "hi"}), &[])
        .request_headers
        .get(CONTEXT)
        .is_none());
}

#[test]
fn fresh_session_ids_follow_the_cli_descending_identifier_shape() {
    let a = fresh_session_id();
    let b = fresh_session_id();
    for id in [&a, &b] {
        let body = id.strip_prefix("ses_").unwrap();
        assert_eq!(body.len(), 26);
        assert!(hex(&body[..12], 12));
        assert!(body[12..].bytes().all(|c| c.is_ascii_alphanumeric()));
    }
    assert_ne!(a, b);
    // Descending: later identifiers sort before earlier ones.
    assert!(b[4..16] < a[4..16]);
}
