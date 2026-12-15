use super::*;
use serde_json::Value;

#[path = "gemini_system_browser_receipt_tests.rs"]
mod receipts;

fn cookie(name: &str, domain: &str) -> CdpCookie {
    CdpCookie {
        name: name.into(),
        value: "synthetic-cookie".into(),
        domain: domain.into(),
        path: "/".into(),
        expires: -1.0,
        secure: true,
        http_only: true,
        same_site: Some("Lax".into()),
        partitioned: false,
    }
}

#[test]
fn gemini_capture_preserves_scope_and_filters_foreign_expired_and_partitioned_cookies() {
    for (family, name) in [
        (GeminiAuthFamily::GeminiWeb, "__Secure-1PSID"),
        (GeminiAuthFamily::GeminiCanvas, "SAPISID"),
    ] {
        let valid = cookie(name, ".google.com");
        let host = cookie("OSID", "gemini.google.com");
        let mut expired = cookie("EXPIRED", ".google.com");
        expired.expires = 1.0;
        let mut partitioned = cookie("PARTITIONED", ".google.com");
        partitioned.partitioned = true;
        let mut g_state = cookie("g_state", ".google.com");
        g_state.value = "{\"i_l\":0,\"i_p\":1}".into();
        let cookies = [
            valid,
            host,
            expired,
            partitioned,
            g_state,
            cookie("FOREIGN", "accounts.google.com"),
            cookie("NOT_SUBDOMAIN", "google.com"),
            cookie("BAD_SUFFIX", ".evilgoogle.com"),
        ];
        let source = bundle_from_cookies(&cookies, family).unwrap();
        let value: Value = serde_json::from_str(&source).unwrap();
        assert_eq!(value["authUser"], "0");
        assert_eq!(value["cookies"].as_array().unwrap().len(), 2);
        assert_eq!(value["cookies"][0]["domain"], ".google.com");
        assert_eq!(value["cookies"][1]["domain"], "gemini.google.com");
        assert!(value["cookies"][1]["httpOnly"].as_bool().unwrap());
        assert!(value.get("origins").is_none());
    }
}

#[test]
fn gemini_capture_rejects_missing_primary_or_signer_and_does_not_expand_scope() {
    assert!(bundle_from_cookies(&[], GeminiAuthFamily::GeminiWeb).is_err());
    assert!(bundle_from_cookies(
        &[cookie("SAPISID", ".google.com")],
        GeminiAuthFamily::GeminiWeb
    )
    .is_err());
    assert!(bundle_from_cookies(
        &[cookie("__Secure-1PSID", ".google.com")],
        GeminiAuthFamily::GeminiCanvas
    )
    .is_err());
    let mut invalid = cookie("__Secure-1PSID", ".google.com");
    invalid.secure = false;
    assert!(bundle_from_cookies(&[invalid], GeminiAuthFamily::GeminiWeb).is_err());
    let mut scoped = cookie("__Secure-1PSID", ".google.com");
    scoped.path = "/accounts".into();
    assert!(bundle_from_cookies(&[scoped], GeminiAuthFamily::GeminiWeb).is_err());
    assert!(bundle_from_cookies(
        &[
            cookie("__Secure-1PSID", ".google.com"),
            cookie("__Secure-1PSID", "gemini.google.com")
        ],
        GeminiAuthFamily::GeminiWeb
    )
    .is_err());
}

fn waiting_session() -> GeminiAuthSessionView {
    let now = now_rfc3339();
    GeminiAuthSessionView {
        id: "capture".into(),
        target_family: GeminiAuthFamily::GeminiWeb,
        provider_id: "selected-pool".into(),
        status: GeminiAuthSessionStatus::WaitingUser,
        message: WAIT_MESSAGE.into(),
        created_at: now.clone(),
        updated_at: now,
        generated_drafts: vec![],
        browser_mode: Some(GeminiAuthBrowserMode::System),
    }
}

#[tokio::test]
async fn invalid_material_or_sign_in_never_starts_an_object_write() {
    for rejection in [
        ImportRejection::SignInRequired,
        ImportRejection::InvalidMaterial,
    ] {
        let result = prepare_account(Err(rejection), async {
            panic!("must not start the private object write");
        })
        .await;
        let message = result.unwrap_err();
        assert!(message.contains("未保存账号"));
        assert_eq!(
            message.contains("重新登录"),
            rejection == ImportRejection::SignInRequired
        );
    }
    let failed = prepare_account(Ok(ImportCheck::NetworkFailed), async {
        Err(crate::error::GatewayError::service_unavailable(
            "storage unavailable",
        ))
    })
    .await;
    assert_eq!(failed.unwrap_err(), "storage unavailable");
}

#[tokio::test]
async fn system_browser_session_separates_login_from_connectivity_and_has_no_completion_signal() {
    let manager = GeminiAuthSessionManager::default();
    let session = waiting_session();
    manager.sessions.insert(session.id.clone(), session.clone());
    assert!(manager
        .request_manual_completion(&session.id)
        .unwrap_err()
        .contains("自动检测并导入"));
    manager.finish_system_browser_session(&session.id, Err("verification failed".into()));
    assert!(manager
        .get_session(&session.id)
        .unwrap()
        .generated_drafts
        .is_empty());
    assert_eq!(
        manager.get_session(&session.id).unwrap().status,
        GeminiAuthSessionStatus::Failed
    );

    manager.sessions.insert(session.id.clone(), session.clone());
    let mut draft = session.clone();
    draft.generated_drafts.push(super::super::GeminiGeneratedCredentialDraft {
        provider_id: "selected-pool".into(),
        credential: json!({"id":"selected-account","runtime_state_object_key":"credential-runtime/gemini-web/capture/http-cookies.json"}),
        secret_edits: vec![],
    });
    for (check, expected) in [
        (ImportCheck::Verified, "网页连接正常"),
        (
            ImportCheck::NetworkFailed,
            "gemini_import_http_network_failed",
        ),
        (ImportCheck::Timeout, "gemini_import_http_timeout"),
        (
            ImportCheck::Challenge,
            "gemini_web_browser_challenge_required",
        ),
        (
            ImportCheck::Incomplete,
            "gemini_import_bootstrap_incomplete",
        ),
        (
            ImportCheck::UnexpectedRedirect,
            "gemini_web_unexpected_redirect",
        ),
        (
            ImportCheck::ClientUnavailable,
            "gemini_import_http_client_unavailable",
        ),
        (ImportCheck::HttpStatus(429), "HTTP 429"),
    ] {
        for family in [GeminiAuthFamily::GeminiWeb, GeminiAuthFamily::GeminiCanvas] {
            let mut pending = session.clone();
            pending.target_family = family;
            manager.sessions.insert(session.id.clone(), pending);
            draft.target_family = family;
            let result = prepare_account(Ok(check), async { Ok(draft.clone()) }).await;
            manager.finish_system_browser_session(&session.id, result);
            let done = manager.get_session(&session.id).unwrap();
            assert_eq!(done.status, GeminiAuthSessionStatus::Succeeded);
            assert_eq!(done.provider_id, "selected-pool");
            assert_eq!(done.target_family, family);
            assert_eq!(done.generated_drafts.len(), 1);
            assert!(done.message.contains("浏览器已确认登录"));
            assert!(done.message.contains(expected));
            assert!(!done.message.contains("已保存"));
            assert_eq!(
                done.message.contains("网页连接正常"),
                check == ImportCheck::Verified
            );
        }
    }
    assert!(manager.controls.is_empty());
}
