//! Three-entrance parity: OpenCode CLI direct, OpenCode CLI via Gateway, and Codex via Gateway
//! must reach OpenCode with the same CLI header envelope; the CLI entrance is byte-for-byte the
//! direct request (identity and body), and Codex differs only in its own conversation identifiers.
use super::*;

const UA: &str = "opencode/latest/2.4.2/cli";
const PROJECT: &str = "0123456789abcdef0123456789abcdef01234567";
const SES: &str = "ses_1f0f3c2a9e7dAbCdEfGh012345";
const B3: &str = "0123456789abcdef0123456789abcdef-0123456789abcdef-1-fedcba9876543210";
const TP: &str = "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01";

/// Headers the OpenCode CLI sends straight to `opencode.ai` for a Responses call (reference
/// `packages/core/src/session/model-request.ts` plus Bun's fixed tail). Host/Content-Length are
/// transport framing and excluded from comparison.
fn direct_cli_headers(key: &str) -> Vec<(&'static str, String)> {
    vec![
        ("authorization", format!("Bearer {key}")),
        ("content-type", "application/json".into()),
        ("user-agent", UA.into()),
        ("b3", B3.into()),
        ("traceparent", TP.into()),
        ("x-opencode-client", "cli".into()),
        ("x-opencode-project", PROJECT.into()),
        ("x-opencode-session", SES.into()),
        ("x-opencode-session-id", SES.into()),
        ("x-session-affinity", SES.into()),
        ("x-session-id", SES.into()),
        ("connection", "keep-alive".into()),
        ("accept", "*/*".into()),
        ("accept-encoding", "gzip, deflate, br, zstd".into()),
    ]
}

fn cli_body() -> Value {
    json!({
        "model": PUBLIC_CHAT_MODEL,
        "input": [{"role": "user", "content": [{"type": "input_text", "text": "hi"}]}],
        "tools": [],
        "stream": true,
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "prompt_cache_key": SES,
        "max_output_tokens": 32000
    })
}

fn sse() -> Vec<u8> {
    let created = json!({"type": "response.created", "sequence_number": 0, "response": {
        "id": "resp_p", "object": "response", "status": "in_progress", "model": PUBLIC_CHAT_MODEL, "output": []}});
    let done = json!({"type": "response.completed", "sequence_number": 1, "response": {
        "id": "resp_p", "object": "response", "status": "completed", "model": PUBLIC_CHAT_MODEL,
        "output": [{"type": "message", "id": "msg_p", "status": "completed", "role": "assistant",
            "content": [{"type": "output_text", "text": "parity", "annotations": []}]}],
        "usage": {"input_tokens": 3, "output_tokens": 1, "total_tokens": 4}}});
    format!(
        "event: response.created\ndata: {created}\n\nevent: response.completed\ndata: {done}\n\n"
    )
    .into_bytes()
}

fn wire(hdrs: &HeaderMap) -> Vec<(String, String)> {
    let mut out: Vec<_> = hdrs
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "host" | "content-length"))
        .map(|(n, v)| (n.as_str().to_owned(), v.to_str().unwrap().to_owned()))
        .collect();
    out.sort();
    out
}

#[tokio::test]
async fn opencode_cli_and_codex_entrances_reach_opencode_with_the_cli_envelope() {
    let peer = MockPeer::start(|_, _, _| (200, "text/event-stream", sse())).await;
    let origin = peer.origin.clone();
    test_support::origin(origin, async {
        let fx = Fixture::new(&peer, false).await;
        // OpenCode CLI configured with Gateway as its base URL: same headers, Gateway token.
        let cli: Vec<_> = direct_cli_headers("unused")
            .into_iter()
            .filter(|(name, _)| !matches!(*name, "authorization" | "content-type"))
            .collect();
        let cli_pairs: Vec<(&str, &str)> = cli.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let (st, text) = fx.call_with_headers("responses", &cli_pairs, cli_body()).await;
        assert_eq!(st, StatusCode::OK, "{text}");

        let codex_body = json!({
            "model": PUBLIC_CHAT_MODEL, "instructions": "You are Codex.",
            "input": [{"type": "message", "role": "user", "content": [{"type": "input_text", "text": "hi"}]}],
            "tools": [], "tool_choice": "auto", "parallel_tool_calls": false,
            "store": false, "stream": true,
            "include": ["reasoning.encrypted_content"], "prompt_cache_key": "019a-codex-thread"
        });
        let codex = [
            ("user-agent", "codex_cli_rs/0.200.0 (Windows 10.0.26100; x86_64) WindowsTerminal"),
            ("originator", "codex_cli_rs"),
            ("session_id", "019a-codex-thread"),
            ("version", "0.200.0"),
            ("openai-beta", "responses=experimental"),
        ];
        let (st, text) = fx.call_with_headers("responses", &codex, codex_body).await;
        assert_eq!(st, StatusCode::OK, "{text}");

        let calls = peer.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|c| c.1 == "/inference/openai/v1/responses"));
        // Entrance 1 == direct CLI: identical identity headers and an unchanged body.
        let direct: Vec<_> = direct_cli_headers(METERED_KEY)
            .into_iter()
            .map(|(n, v)| (n.to_owned(), v))
            .collect();
        let mut direct = direct;
        direct.sort();
        assert_eq!(wire(&calls[0].2), direct);
        assert_eq!(calls[0].3, cli_body());

        // Entrance 2 (Codex) carries the same envelope; only conversation ids are its own.
        let codex_wire = wire(&calls[1].2);
        let names = |w: &[(String, String)]| w.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&codex_wire), names(&direct));
        let affinity = crate::http::request_headers::opencode_session::affinity_for("019a-codex-thread");
        for (name, value) in &codex_wire {
            match name.as_str() {
                "x-opencode-session" | "x-opencode-session-id" | "x-session-affinity"
                | "x-session-id" => assert_eq!(value, &affinity),
                "x-opencode-project" => assert_eq!(value, cli_identity::DEFAULT_PROJECT),
                "b3" | "traceparent" => assert!(!value.is_empty()),
                other => assert_eq!(
                    Some(value),
                    direct.iter().find(|(n, _)| n == other).map(|(_, v)| v),
                    "{other}"
                ),
            }
        }
        assert!(!calls[1].2.contains_key("originator") && !calls[1].2.contains_key("openai-beta"));
        assert_eq!(calls[1].3["prompt_cache_key"], affinity.trim_start_matches("ses_"));
        assert_eq!(calls[1].3["store"], false);
        fx.finish().await;
    })
    .await;
    peer.stop().await;
}
