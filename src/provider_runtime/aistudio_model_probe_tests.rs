//! No network: the selected account has no saved session, and fixtures must be rejected.
use super::*;
use axum::http::{Method, StatusCode};

#[path = "../../tests/console_contract_support/mod.rs"]
mod support;

#[test]
fn aistudio_probe_distinguishes_deployment_from_login_without_exposing_worker_details() {
    let project = |code: &str| {
        let error = GatewayError::service_unavailable("private-worker-body").with_code(code);
        let (result, neutral) = studio_error(error);
        let message = result.reply.unwrap_err();
        assert!(!message.contains("private-worker-body"));
        assert!(result.usage.is_null());
        (message, neutral, result.status)
    };
    let (message, neutral, status) = project("aistudio_http_waa_helper_missing");
    assert!(neutral && status.is_none());
    assert!(message.contains("No request reached Google"));
    assert!(message.ends_with("(aistudio_http_waa_helper_missing)"));
    for code in [
        "aistudio_http_worker_failed",
        "aistudio_http_worker_output_invalid",
    ] {
        let (message, neutral, status) = project(code);
        assert!(neutral && status.is_none());
        assert!(message.ends_with(&format!("({code})")));
        assert!(message.contains("native Gateway runtime"));
        assert!(!message.contains("Node.js"));
        assert!(!message.contains("Sign in again"));
        assert!(!message.contains("No request reached Google"));
    }
    let (message, _, _) = project("aistudio_http_deadline_exceeded");
    assert!(message.ends_with("(aistudio_http_deadline_exceeded)"));
    let (message, neutral, _) = project("aistudio_http_login_required");
    assert!(!neutral);
    assert!(message.contains("Sign in again"));
    assert!(!project("aistudio_http_private_marker")
        .0
        .contains("private_marker"));
}

#[test]
fn aistudio_probe_only_dispatches_explicit_text_to_the_selected_account() {
    // Same debug-only stack budget as the other full management router tests.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    tokio::time::timeout(Duration::from_secs(15), check_router())
                        .await
                        .unwrap();
                });
        })
        .unwrap()
        .join()
        .unwrap();
}

async fn check_router() {
    let text = aistudio_web::AISTUDIO_TEXT_MODEL;
    let image = "gemini-3.1-flash-lite-image";
    let doc = json!({"providers":[{
        "id":"studio-pool","preset":"aistudio-web-reverse","base_url":"https://aistudio.google.com",
        "explicit_credentials_only":true,
        "model_map":{"chat-alias":text,"media-alias":image},
        "credentials":[
            {"id":"fake","supported_models":[text],"extra_body":{"fixtureTransport":"direct_http"}},
            {"id":"selected","supported_models":[text,image,"gemini-3.5-transcribe","gemini-3.8-flash-lite-tts"]}
        ]
    }]});
    let fixture = support::ConsoleStateFixture::new(serde_json::from_value(doc).unwrap(), false);
    let grant = support::grant_console_secret_access(&fixture.state).await;
    let no_prompt = support::probe_credential(&fixture.state, &grant, "selected").await;
    assert_eq!(
        support::parse_json(no_prompt).await["result"]["status"],
        "unsupported"
    );
    for (account, model, expected) in [
        ("selected", "chat-alias", "failed"),
        ("fake", text, "unsupported"),
        ("selected", "media-alias", "unsupported"),
        ("selected", "gemini-3.5-transcribe", "unsupported"),
        ("selected", "gemini-3.8-flash-lite-tts", "unsupported"),
    ] {
        let response = support::send_console_json(
            &fixture.state,
            Method::POST,
            "/v1/internal/gateway/console/providers/studio-pool/probe",
            json!({"prompt":"one","model":model,"credentialIds":[account]}),
            Some(&grant),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = support::parse_json(response).await;
        let results = body["result"]["results"].as_array().unwrap();
        assert_eq!(results.len(), 1);
        let result = &results[0];
        assert_eq!(result["credentialId"], account);
        assert_eq!(result["status"], expected, "{result}");
        if expected == "failed" {
            assert!(result["probePoint"].as_str().unwrap().contains(text));
            assert!(
                result["message"]
                    .as_str()
                    .unwrap()
                    .contains("aistudio_http_cookie_import_required"),
                "{result}"
            );
        } else {
            assert!(result["healthRecovery"].is_null());
        }
    }
}
