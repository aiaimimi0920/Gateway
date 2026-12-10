//! Exercise the real dispatcher without network access: an empty token must hit Dots' own boundary.
use super::{canonical::EndpointKind, dots, openai, responses};
use crate::{
    error::{FallbackHint, GatewayError},
    routing::candidate::ProviderAccountPayload,
    upstream::client::UpstreamClient,
};
use serde_json::json;

fn payload() -> ProviderAccountPayload {
    serde_json::from_value(json!({
        "adapter":dots::ADAPTER,"base_url":dots::BASE_URL,
        "auth_mode":dots::AUTH_MODE,"api_key":""
    }))
    .unwrap()
}

fn requests() -> [super::canonical::CanonicalRelayRequest; 2] {
    [
        openai::normalize_chat_completions(
            json!({"model":"fixture","messages":[{"role":"user","content":"hi"}]}),
        )
        .unwrap(),
        responses::normalize_responses(json!({"model":"fixture","input":"hi"})).unwrap(),
    ]
}

fn assert_abort(error: &GatewayError) {
    assert!(!error.retryable);
    assert!(matches!(error.fallback_hint, FallbackHint::Abort { .. }));
}

#[test]
fn dots_profile_and_call_flow_select_only_the_product_executor() {
    assert_eq!(
        super::registry::default_protocol_profile_for_adapter(dots::ADAPTER),
        "dots"
    );
    let material = payload();
    let flow = super::call_flow::prepare(&material).unwrap();
    assert_eq!(flow.executor, dots::ADAPTER);
    assert_eq!(flow.call_adapter, dots::ADAPTER);
    for request in requests() {
        for stream in [false, true] {
            let error = UpstreamClient::build_request_plan(&material, &request, "fixture", stream)
                .err()
                .expect("ASB must never produce a generic HTTP request plan");
            assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
            assert_abort(&error);
        }
    }
}

#[tokio::test]
async fn dots_chat_responses_and_stream_dispatch_reach_fixed_token_boundary() {
    let client = UpstreamClient::new(1);
    let material = payload();
    for mut request in requests() {
        let error = client
            .execute_with_provider_account_id(
                "fixture-account",
                &material,
                &request,
                "fixture",
                None,
            )
            .await
            .unwrap_err();
        assert!(error.message.contains("Dots 缺少 Access Token"));
        assert_abort(&error);
        request.stream = true;
        let error = client
            .execute_stream_with_provider_account_id(
                "fixture-account",
                &material,
                &request,
                "fixture",
                None,
            )
            .await
            .err()
            .expect("empty Dots token cannot start a generic stream");
        assert!(error.message.contains("Dots 缺少 Access Token"));
        assert_abort(&error);
    }
}

#[tokio::test]
async fn dots_unsupported_ingress_and_controls_abort_before_credentials_or_network() {
    let client = UpstreamClient::new(1);
    let material = payload();
    let mut invalid_endpoint = requests()[0].clone();
    invalid_endpoint.endpoint_kind = EndpointKind::Messages;
    let invalid_parameters = openai::normalize_chat_completions(json!({
        "model":"fixture","messages":[{"role":"user","content":"hi"}],"instructions":"must not disappear"
    })).unwrap();
    for request in [invalid_endpoint, invalid_parameters] {
        let error = client
            .execute_with_provider_account_id(
                "fixture-account",
                &material,
                &request,
                "fixture",
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
        assert_abort(&error);
    }
}

#[tokio::test]
async fn dots_streaming_responses_validation_identifies_fields_without_echoing_request_data() {
    use axum::response::IntoResponse;

    let client = UpstreamClient::new(1);
    let material = payload();
    for (fields, detail) in [
        (json!({"include":["file_search_call.results"]}), "`include`"),
        (json!({"include":null}), "`include`"),
        (
            json!({"prompt_cache_key":{"private-field":"private-value"}}),
            "`prompt_cache_key`",
        ),
        (
            json!({"client_metadata":{"private-field":["private-value"]}}),
            "`client_metadata`",
        ),
        (
            json!({"private-field":"private-value"}),
            "unsupported top-level field",
        ),
        (
            json!({"text":{"verbosity":"private-value"}}),
            "`text.verbosity`",
        ),
        (
            json!({"input":[
                {"type":"reasoning","encrypted_content":"private-value"},
                {"type":"message","role":"user","content":"hi"}
            ]}),
            "cannot replay reasoning entries",
        ),
        (
            json!({"tools":[{"type":"namespace","name":"private-value","tools":[]}]}),
            "namespace tool definition",
        ),
        (
            json!({"tools":[{"type":"function","name":"private-value","parameters":{},"strict":true}]}),
            "`tools[].strict`",
        ),
    ] {
        let mut body = json!({"model":"gpt-6.2-sol","stream":true,"input":"hi"});
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        let request = responses::normalize_responses(body).unwrap();
        let error = client
            .execute_stream_with_provider_account_id(
                "fixture-account",
                &material,
                &request,
                "gpt-6.2-sol",
                None,
            )
            .await
            .err()
            .expect("reject before constructing an upstream stream");
        assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
        assert!(error.message.contains(detail), "{}", error.message);
        assert!(!error.message.contains("private-field"));
        assert!(!error.message.contains("private-value"));
        assert_abort(&error);
        assert_eq!(
            error.into_response().status(),
            axum::http::StatusCode::BAD_REQUEST
        );
    }
}

#[tokio::test]
async fn dots_native_json_and_image_dispatch_do_not_escape_to_generic_plans() {
    let client = UpstreamClient::new(1);
    let material = payload();
    let mut list = requests().to_vec();
    list.push(
        super::gemini_business::normalize_image_generations(json!({
            "model":"fixture","prompt":"paint"
        }))
        .unwrap(),
    );
    for request in list {
        let error = client
            .execute_json_passthrough(
                "fixture-account",
                crate::routing::candidate::ProviderExecutionMode::DirectHttp,
                &material,
                &request,
                "fixture",
                None,
            )
            .await
            .unwrap_err();
        assert!(
            error.message.contains("Dots 缺少 Access Token"),
            "{}",
            error.message
        );
        assert_abort(&error);
    }
}

#[tokio::test]
async fn dots_malformed_previous_response_id_never_reaches_token_or_network_boundary() {
    let client = UpstreamClient::new(1);
    for previous in [json!({}), json!([]), json!(42), json!(null)] {
        let request = responses::normalize_responses(json!({
            "model":"fixture","input":"hi","previous_response_id":previous
        }))
        .unwrap();
        let error = client
            .execute_json_passthrough(
                "fixture-account",
                crate::routing::candidate::ProviderExecutionMode::DirectHttp,
                &payload(),
                &request,
                "fixture",
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_unsupported_request"));
        assert_abort(&error);
    }
}
