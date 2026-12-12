//! A plain custom tool is just as loss-sensitive as a namespace envelope.
use super::*;
use serde_json::json;

#[tokio::test]
async fn dots_custom_only_request_excludes_translated_routes_before_send() {
    let routes = RouteConfigStore::from_document(
        serde_json::from_value(json!({"providers":[
            {"id":"chat-only","adapter":"openai_compatible","base_url":"https://loopback.invalid",
             "chat_completions_path":"/v1/chat/completions",
             "supported_models":["fixture-model"],"api_key":"fixture"},
            {"id":"dots","preset":"dots","base_url":crate::protocol::dots::BASE_URL,
             "explicit_credentials_only":true,"supported_models":["fixture-model"],
             "credentials":[{"id":"dots-fixture","api_key":"fixture"}]}
        ]}))
        .unwrap(),
    )
    .unwrap();
    let state = make_state_with_route_store(routes);
    state.redis_pool.close();
    let mut ctx = PipelineContext::new(
        crate::protocol::responses::normalize_responses(json!({
            "model":"fixture-model","input":"Use the tool",
            "tools":[{"type":"custom","name":"patch","format":{"type":"text"}}]
        }))
        .unwrap(),
        Some("fixture-caller".into()),
    );
    Box::pin(run(&mut ctx, &state)).await.unwrap();
    assert_eq!(ctx.candidates.len(), 1);
    assert_eq!(ctx.candidates[0].provider_account_id, "dots");
    assert!(ctx.rejected_candidates.iter().any(|rejected| {
        rejected.provider_account_id == "chat-only"
            && rejected.reason == "responses_native_tools_required"
    }));
    assert_eq!(ctx.route_attempt_count(), 0);
}
