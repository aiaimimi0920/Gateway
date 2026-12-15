use super::*;

#[tokio::test]
async fn model_pool_provider_priority_survives_advisory_sort_but_not_blocking() {
    let store = RouteConfigStore::from_document(serde_json::from_value(serde_json::json!({
        "providers":[
            {"id":"api","preset":"openai","base_url":"https://api.invalid","api_key":"fixture","supported_models":["gpt-4o"]},
            {"id":"relay","preset":"openai","base_url":"https://relay.invalid","api_key":"fixture","supported_models":["openai/gpt-4o"]}
        ],
        "model_routes":[{"pattern":"gpt-4o","provider_ids":["relay","api"],"pool":{}}]
    })).unwrap()).unwrap();
    let state = make_state_with_route_store(store);
    let mut ctx = PipelineContext::new(make_request(), None);
    ctx.candidates = state.route_config.resolve_candidates(Some("gpt-4o"));
    ctx.candidates.reverse();
    smart::apply(&mut ctx, &state).await.unwrap();
    assert_eq!(ctx.candidates[0].provider_account_id, "relay");
    assert_eq!(
        ctx.candidates[0].upstream_model.as_deref(),
        Some("openai/gpt-4o")
    );
    ctx.candidates[0].routing_score = Some(0.0);
    smart::apply(&mut ctx, &state).await.unwrap();
    assert_eq!(ctx.candidates[0].provider_account_id, "api");
}
