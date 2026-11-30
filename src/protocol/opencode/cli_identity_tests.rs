use super::*;
use crate::http::request_headers::opencode_session::affinity_for;
use serde_json::json;

fn plan(kind: EndpointKind, body: Value) -> RequestPlan {
    RequestPlan {
        method: rquest::Method::POST,
        url: "https://opencode.ai/inference/openai/v1/responses".into(),
        query: vec![],
        body: Some(body),
        response_kind: kind,
    }
}

fn names(headers: &HeaderMap) -> Vec<String> {
    wire_names(headers)
}

#[test]
fn opencode_cli_envelope_uses_bun_byte_order_and_fixed_tail() {
    let ctx: HashMap<String, String> =
        [(ctx_keys::CONTEXT.to_owned(), affinity_for("thread-a"))].into();
    let p = plan(EndpointKind::Responses, json!({"model": "gpt-5.5"}));
    let identity = Identity::resolve(&p, Some(&ctx));
    let mut headers = HeaderMap::new();
    headers.insert("cookie", HeaderValue::from_static("foreign=1"));
    apply(
        &mut headers,
        &identity,
        EndpointKind::Responses,
        "oc_sk_fixture_key",
    )
    .unwrap();
    assert!(headers["authorization"].is_sensitive());
    assert!(!headers.contains_key("cookie"));
    assert_eq!(
        names(&headers),
        [
            "Authorization",
            "Content-Type",
            "User-Agent",
            "b3",
            "traceparent",
            "x-opencode-client",
            "x-opencode-project",
            "x-opencode-session",
            "x-opencode-session-id",
            "x-session-affinity",
            "x-session-id",
            "Connection",
            "Accept",
            "Host",
            "Accept-Encoding",
            "Content-Length",
        ]
    );
    let (ordered, _) = order(headers.clone());
    let keys: Vec<_> = ordered.keys().map(|k| k.as_str().to_owned()).collect();
    assert_eq!(keys[0], "authorization");
    assert_eq!(keys.last().unwrap(), "accept-encoding");
    assert_eq!(ordered.len(), headers.len());
    // Trace pair matches the CLI tracer widths.
    let b3: Vec<_> = identity.b3.split('-').map(str::len).collect();
    assert_eq!(b3, [32, 16, 1, 16]);
    assert!(identity.traceparent.starts_with("00-") && identity.traceparent.len() == 55);
}

#[test]
fn opencode_cli_messages_envelope_authenticates_with_x_api_key_only() {
    let p = plan(EndpointKind::Messages, json!({"model": "claude-opus-5-5"}));
    let mut ctx = HashMap::new();
    ctx.insert(
        ctx_keys::ANTHROPIC_BETA.to_owned(),
        "fine-grained-tool-streaming-2025-05-14".to_owned(),
    );
    let identity = Identity::resolve(&p, Some(&ctx));
    let mut headers = HeaderMap::new();
    apply(
        &mut headers,
        &identity,
        EndpointKind::Messages,
        "oc_sk_fixture_key",
    )
    .unwrap();
    assert!(!headers.contains_key("authorization"));
    assert_eq!(headers["x-api-key"], "oc_sk_fixture_key");
    assert_eq!(headers["anthropic-version"], ANTHROPIC_VERSION);
    assert_eq!(
        headers["anthropic-beta"],
        "fine-grained-tool-streaming-2025-05-14"
    );
    assert!(identity.affinity.starts_with("ses_"));
    assert_eq!(headers["x-opencode-session"], identity.affinity.as_str());
    let mut emb = HeaderMap::new();
    apply(
        &mut emb,
        &identity,
        EndpointKind::Embeddings,
        "oc_sk_fixture_key",
    )
    .unwrap();
    assert!(!emb.contains_key("x-opencode-session") && emb.contains_key("x-opencode-client"));
}

#[test]
fn opencode_cli_prompt_cache_key_follows_the_affinity_rule() {
    let hashed = affinity_for("thread-b");
    let ctx: HashMap<String, String> = [(ctx_keys::CONTEXT.to_owned(), hashed.clone())].into();
    let p = plan(
        EndpointKind::Responses,
        json!({"model": "gpt-5.5", "prompt_cache_key": "x"}),
    );
    let identity = Identity::resolve(&p, Some(&ctx));
    assert_eq!(identity.prompt_cache_key(), &hashed[4..]);
    let aligned = align_body(EndpointKind::Responses, &identity, p.body.as_ref().unwrap()).unwrap();
    assert_eq!(aligned["prompt_cache_key"], &hashed[4..]);
    assert_eq!(aligned["store"], false);
    assert!(align_body(EndpointKind::Responses, &identity, &aligned).is_none());
    assert!(align_body(EndpointKind::ChatCompletions, &identity, &aligned).is_none());

    let short: HashMap<String, String> = [(
        ctx_keys::CONTEXT.to_owned(),
        "ses_1f0f3c2a9e7dAbCdEfGh012345".to_owned(),
    )]
    .into();
    let identity = Identity::resolve(&p, Some(&short));
    assert_eq!(
        identity.prompt_cache_key(),
        "ses_1f0f3c2a9e7dAbCdEfGh012345"
    );
}
