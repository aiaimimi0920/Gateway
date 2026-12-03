//! Synthetic RSA-2048 OIDC fixture verifying NAccount 3.5.1+ discovery, RS256 ID-token
//! verification, userinfo `sub` binding, non-rotating refresh, and Basic revocation.
use super::*;
use axum::{
    extract::Form,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use base64::engine::general_purpose::STANDARD;
use ring::signature::{RsaEncoding, RsaKeyPair, RSA_PKCS1_SHA256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::net::TcpListener;
#[path = "../../tests/console_contract_support/mod.rs"]
mod support;

#[tokio::test]
async fn fallback_listener_stops_while_session_lock_is_busy() {
    let fixture = support::ConsoleStateFixture::new(
        serde_json::from_value(json!({"providers": []})).unwrap(),
        false,
    );
    let runtime = &fixture.state.lifecycle.naccount;
    let _locked = runtime.inner.lock().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let task = tokio::spawn(serve_fallback_callback(
        listener,
        runtime.clone(),
        fixture.state.clone(),
    ));
    runtime.close();
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn local_session_save_reports_writer_contention_and_can_clear_durably() {
    use crate::console::RouteConfigPersistence;

    let temp = support::TestDirectory::new("naccount-session");
    let fixture = support::ConsoleStateFixture::new(
        serde_json::from_value(json!({"providers": []})).unwrap(),
        false,
    );
    let mut config = fixture.state.config.console.clone();
    config.routes_file = temp.path().join("routes.yaml");
    config.state_dir = temp.path().join("console");
    std::fs::write(&config.routes_file, "providers: []\n").unwrap();
    let local = LocalRuntime::open(temp.path()).await.unwrap();
    let record = NAccountRecord {
        issuer: ISSUER.to_owned(),
        access_token: "local-test-token".to_owned(),
        avatar_url: format!("data:image/png;base64,{}", "A".repeat(40_000)),
        ..Default::default()
    };
    save_sealed_disk(&config, Some(&local), Some(&record)).unwrap();
    let restored = load_sealed_disk(ISSUER, &config, Some(&local)).unwrap();
    assert_eq!(restored.access_token, record.access_token);
    assert!(restored.avatar_url.is_empty());

    let persistence = RouteConfigPersistence::new(&config.state_dir, &config.routes_file).unwrap();
    let guard = persistence.try_writer_lock().unwrap();
    let error = save_sealed_disk(&config, Some(&local), None).unwrap_err();
    assert_eq!(
        error.code.as_deref(),
        Some("naccount_session_storage_unavailable")
    );
    drop(guard);
    save_sealed_disk(&config, Some(&local), None).unwrap();
    assert!(load_sealed_disk(ISSUER, &config, Some(&local)).is_none());
    local.close().await;
}

const TEST_RSA_PKCS8_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQCujEBspJYkaota5ybnTfOcmb7ApUpxZph7OVVPw9RDkBzqBsQXC14w50V/FKPkQEsJyeYO1Ucsq6nFTWJ6lsqHVJsAwsq8W+7EdmlFIub/om+3lmrD9S8QEnZX6r569yR0FhAcmfU1aw9X3t24zGQKGQPpuVqhYrgR42h/mFcCrQl6ZgTwp1YbDRZtGvZ1/2I2G2TWWLmsj1T41X95Lda88iH/72QXAy03YURqFAVb3tzKj6Gb/IhV+6sN9SE6lhh+AKvc82XV1ozta0U8lYzbBO+GcjifrV4xgoj5y2NjcPsXeilbyF5pEGDqqU++RsDe4toNiTwyQqUaMbN5BtS/AgMBAAECggEAAVEomUlCosK1C3oMBpnFeUyFrnFw1ts10lQz6xaortvTBAcKCrx4uPi9wwA2Xl4H0uqVlE4Sq+kdrlHvqMojfBLs2nwdyH8PFadpEu74/DvPCP0XECR09vOUtgQc7NOZkFCsTXLx8TW+F2UkmiTcqmDW8TgHUYlrpyLmonPVUD1XzbFwM4RCFL3s84aWyO9f3kO+/OvpqPutdUKjs8PvUhzb2eeWLtn5NtDxoqwz0Qh5YmadsTl1abvyoZr2+NA9iwt0HnwE8Xd2otKDwAD7fJopjWtDdwsz8E3VoyecQtQkzTWizz0siKWGdAgojcU1AM7SvCHLnpTTsOvjlN62dQKBgQDmthrMYx6LUUPrmw+2SF07epYm0iv+4fJ4BfpgNea7jw6dk7jdlJtO5jfvJJPPkxvNDyic9oYpH9ByQmf9jI5atRohjHPH2O78SZN7T9XKErfa1WyaD/+PcbQp5C983T2jjnK/rkfm1MB6FuBgwllV8hAqTtw5Rkk+03ODRR19UwKBgQDBriqpLL8ZelD2TLd7cRwrlB3U1mj/suIBenEDnYtls+Dyjid3hz4o+VSV7EhN/nOjVvgu68ptFuuddZB24ndg+EVz06mWfRURqCpS2HBMtEruFMYAw57NtdQYrvoqHWqq9cbzML73ivaMM4AnMNsoIn6J+e+p8S3N8g7ydoqxZQKBgQDXZd/BQS1sPxQdrWjO8+LvvDThy8m9rzBUtKgdGVXxeM/ZeOjZH3yc/j3srQa/fwYuvl9ZpKR/Uq+nba5vP8JMl9bsyZfzVutRalQihdgBUNaMnkRF1nfwceUWU2+usVRyFnW11j5VGf8WPbOBQxJrNpO3HGdppeCOopavUWEF9wKBgBiOMWBziOL9DAi+H0EqTQ0FYWbbrEJG9rqDQJLZxZOmY6288ioIXowpWF0NsPkaeqTJ4Ptp76c3EbZL8n3wJnyH3Z5axpSK1UIA1STdxhcjgKCAx73PD3I7TGG4xYTTZ/O253trwbp2xt1tpiDR4+dJwEtUAdvE9S64Msbw2pK1AoGAHXLmmxT00MXWMKUKQFVQY+IOiJmJQOzRIMazq+9SoBGQbnC4k7xWmeMGh27cSPdECi/XsD7agllg3oLhazhN4Cr3np+NufCnq/ZauLfPhrhnapumdeVCBJ1eN5fyBbYvUG+A+9Yy583ot297sJNlLC6a6DSJnBFLGfyZI/iMbSs=";
const TEST_RSA_N: &str = "roxAbKSWJGqLWucm503znJm-wKVKcWaYezlVT8PUQ5Ac6gbEFwteMOdFfxSj5EBLCcnmDtVHLKupxU1iepbKh1SbAMLKvFvuxHZpRSLm_6Jvt5Zqw_UvEBJ2V-q-evckdBYQHJn1NWsPV97duMxkChkD6blaoWK4EeNof5hXAq0JemYE8KdWGw0WbRr2df9iNhtk1li5rI9U-NV_eS3WvPIh_-9kFwMtN2FEahQFW97cyo-hm_yIVfurDfUhOpYYfgCr3PNl1daM7WtFPJWM2wTvhnI4n61eMYKI-ctjY3D7F3opW8heaRBg6qlPvkbA3uLaDYk8MkKlGjGzeQbUvw";
const TEST_RSA_E: &str = "AQAB";
const TEST_KID: &str = "naccount-test-kid-1";

fn sign_rs256_id_token(claims: &Value) -> String {
    let pkcs8 = STANDARD.decode(TEST_RSA_PKCS8_B64).unwrap();
    let keypair = RsaKeyPair::from_pkcs8(&pkcs8).unwrap();
    let header = json!({"alg": "RS256", "kid": TEST_KID, "typ": "JWT"});
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let mut sig = vec![0u8; keypair.public().modulus_len()];
    keypair
        .sign(
            &RSA_PKCS1_SHA256 as &'static dyn RsaEncoding,
            &SystemRandom::new(),
            input.as_bytes(),
            &mut sig,
        )
        .unwrap();
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig))
}

fn discovery_doc(origin: &str) -> Value {
    json!({
        "issuer": origin,
        "authorization_endpoint": format!("{origin}/oauth2/v1/authorize"),
        "token_endpoint": format!("{origin}/oauth2/v1/token"),
        "userinfo_endpoint": format!("{origin}/oauth2/v1/userinfo"),
        "revocation_endpoint": format!("{origin}/oauth2/v1/revoke"),
        "end_session_endpoint": format!("{origin}/oauth2/v1/logout"),
        "jwks_uri": format!("{origin}/.well-known/jwks.json"),
        "response_types_supported": ["code"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "none"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"]
    })
}

fn jwks_doc() -> Value {
    json!({
        "keys": [{
            "kty": "RSA",
            "n": TEST_RSA_N,
            "e": TEST_RSA_E,
            "alg": "RS256",
            "use": "sig",
            "kid": TEST_KID
        }]
    })
}

#[tokio::test]
async fn full_oidc_discovery_rs256_verification_refresh_and_basic_revocation_flow() {
    let fixture = support::ConsoleStateFixture::new(
        serde_json::from_value(json!({"providers": []})).unwrap(),
        false,
    );
    let runtime = Arc::new(NAccountRuntime::default());
    let issuer_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", issuer_listener.local_addr().unwrap());
    runtime.set_test_issuer(origin.clone());

    let revocations = Arc::new(AtomicUsize::new(0));
    let revocations_route = Arc::clone(&revocations);
    let origin_for_routes = origin.clone();
    let server = tokio::spawn(async move {
        let disc_origin = origin_for_routes.clone();
        let token_origin = origin_for_routes.clone();
        let routes = Router::new()
            .route(
                "/.well-known/openid-configuration",
                get(move || {
                    let doc = discovery_doc(&disc_origin);
                    async move { Json(doc) }
                }),
            )
            .route("/.well-known/jwks.json", get(|| async { Json(jwks_doc()) }))
            .route(
                "/oauth2/v1/token",
                post(
                    move |headers: HeaderMap, Form(form): Form<HashMap<String, String>>| {
                        let iss = token_origin.clone();
                        async move {
                            // Public SPA token exchange must use auth_method=none (no Basic header).
                            assert!(headers.get("authorization").is_none());
                            let now = now_secs();
                            match form.get("grant_type").map(String::as_str) {
                                Some("authorization_code") => {
                                    assert_eq!(
                                        form.get("client_id").map(String::as_str),
                                        Some(DEFAULT_CLIENT_ID)
                                    );
                                    let id_token = sign_rs256_id_token(&json!({
                                        "iss": iss,
                                        "sub": "fixture-user-sub",
                                        "aud": DEFAULT_CLIENT_ID,
                                        "iat": now.saturating_sub(5),
                                        "exp": now + 600,
                                        "nickname": "MiMi"
                                    }));
                                    Json(json!({
                                        "access_token": "access-1",
                                        "refresh_token": "refresh-keep-1",
                                        "id_token": id_token
                                    }))
                                }
                                Some("refresh_token") => {
                                    assert_eq!(
                                        form.get("refresh_token").map(String::as_str),
                                        Some("refresh-keep-1")
                                    );
                                    // Non-rotating refresh omits `refresh_token`.
                                    Json(json!({ "access_token": "access-2" }))
                                }
                                other => panic!("unexpected grant_type: {other:?}"),
                            }
                        }
                    },
                ),
            )
            .route(
                "/oauth2/v1/userinfo",
                get(|| async {
                    Json(json!({
                        "sub": "fixture-user-sub",
                        "nickname": "MiMi",
                        "email": "mimi@example.com"
                    }))
                }),
            )
            .route(
                "/oauth2/v1/revoke",
                post(
                    move |headers: HeaderMap, Form(form): Form<HashMap<String, String>>| {
                        let counter = Arc::clone(&revocations_route);
                        async move {
                            let expected_basic = format!(
                                "Basic {}",
                                STANDARD.encode(format!("{DEFAULT_CLIENT_ID}:"))
                            );
                            assert_eq!(
                                headers.get("authorization").and_then(|v| v.to_str().ok()),
                                Some(expected_basic.as_str())
                            );
                            assert_eq!(
                                form.get("token").map(String::as_str),
                                Some("refresh-keep-1")
                            );
                            assert_eq!(
                                form.get("token_type_hint").map(String::as_str),
                                Some("refresh_token")
                            );
                            counter.fetch_add(1, Ordering::SeqCst);
                            StatusCode::OK
                        }
                    },
                ),
            );
        axum::serve(issuer_listener, routes).await.unwrap();
    });

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let callback_base = format!(
        "http://{}/v1/naccount/callback?code=fixture&state=",
        listener.local_addr().unwrap()
    );
    {
        let mut inner = runtime.inner.lock().await;
        inner.hydrated_issuer = Some(origin.clone());
        inner.current = Some(NAccountRecord {
            issuer: origin.clone(),
            client_id: DEFAULT_CLIENT_ID.into(),
            redirect_uri: "http://127.0.0.1:4200/v1/naccount/callback".into(),
            state: "right".into(),
            verifier: "verifier-secret-123".into(),
            started_at: now_secs(),
            ..Default::default()
        });
        inner.fallback_listener = Some(tokio::spawn(serve_fallback_callback(
            listener,
            runtime.clone(),
            fixture.state.clone(),
        )));
    }

    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    for (state, expected) in [("wrong", 400), ("right", 200)] {
        assert_eq!(
            client
                .get(format!("{callback_base}{state}"))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16(),
            expected
        );
    }

    let status_view = runtime
        .handle_action(&fixture.state, "status")
        .await
        .unwrap();
    assert_eq!(status_view["status"], "signed_in");
    assert_eq!(status_view["principal"], "fixture-user-sub");
    assert_eq!(status_view["name"], "MiMi");
    assert_eq!(status_view["accountCenterUrl"], ACCOUNT_CENTER_URL);

    // Refresh updates access_token while preserving the non-rotated refresh_token.
    let refreshed = runtime
        .handle_action(&fixture.state, "refresh")
        .await
        .unwrap();
    assert_eq!(refreshed["status"], "signed_in");
    assert_eq!(
        runtime
            .inner
            .lock()
            .await
            .current
            .as_ref()
            .unwrap()
            .refresh_token,
        "refresh-keep-1"
    );

    // Logout revokes the preserved refresh_token using Basic(client_id + ":").
    let signed_out = runtime
        .handle_action(&fixture.state, "logout")
        .await
        .unwrap();
    assert_eq!(signed_out["status"], "signed_out");
    assert_eq!(signed_out["remoteRevoked"], true);
    assert_eq!(revocations.load(Ordering::SeqCst), 1);

    server.abort();
}

#[tokio::test]
async fn rejects_mismatched_userinfo_subject_and_consumes_error_callback_once() {
    let fixture = support::ConsoleStateFixture::new(
        serde_json::from_value(json!({"providers": []})).unwrap(),
        false,
    );
    let runtime = Arc::new(NAccountRuntime::default());
    let issuer_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", issuer_listener.local_addr().unwrap());
    runtime.set_test_issuer(origin.clone());

    let origin_for_routes = origin.clone();
    let server = tokio::spawn(async move {
        let disc_origin = origin_for_routes.clone();
        let token_origin = origin_for_routes.clone();
        let routes = Router::new()
            .route(
                "/.well-known/openid-configuration",
                get(move || {
                    let doc = discovery_doc(&disc_origin);
                    async move { Json(doc) }
                }),
            )
            .route("/.well-known/jwks.json", get(|| async { Json(jwks_doc()) }))
            .route(
                "/oauth2/v1/token",
                post(move || {
                    let iss = token_origin.clone();
                    async move {
                        let now = now_secs();
                        let id_token = sign_rs256_id_token(&json!({
                            "iss": iss,
                            "sub": "id-token-sub",
                            "aud": DEFAULT_CLIENT_ID,
                            "iat": now.saturating_sub(5),
                            "exp": now + 600
                        }));
                        Json(json!({
                            "access_token": "access-mismatch",
                            "id_token": id_token
                        }))
                    }
                }),
            )
            .route(
                "/oauth2/v1/userinfo",
                get(|| async { Json(json!({ "sub": "different-userinfo-sub" })) }),
            );
        axum::serve(issuer_listener, routes).await.unwrap();
    });

    // 1. Error callback with matching `state` consumes the pending transaction once.
    {
        let mut inner = runtime.inner.lock().await;
        inner.hydrated_issuer = Some(origin.clone());
        inner.current = Some(NAccountRecord {
            issuer: origin.clone(),
            client_id: DEFAULT_CLIENT_ID.into(),
            redirect_uri: "http://127.0.0.1:4200/v1/naccount/callback".into(),
            state: "cancel-state".into(),
            verifier: "v1".into(),
            started_at: now_secs(),
            ..Default::default()
        });
    }
    let denied = runtime
        .complete_callback(&fixture.state, "error=access_denied&state=cancel-state")
        .await
        .unwrap_err();
    assert_eq!(
        denied.code.as_deref(),
        Some("naccount_authorization_denied")
    );
    assert!(runtime.inner.lock().await.current.is_none());

    // 2. Mismatched `userinfo.sub != id_token.sub` fails closed without establishing a session.
    {
        let mut inner = runtime.inner.lock().await;
        inner.hydrated_issuer = Some(origin.clone());
        inner.current = Some(NAccountRecord {
            issuer: origin.clone(),
            client_id: DEFAULT_CLIENT_ID.into(),
            redirect_uri: "http://127.0.0.1:4200/v1/naccount/callback".into(),
            state: "sub-mismatch".into(),
            verifier: "v2".into(),
            started_at: now_secs(),
            ..Default::default()
        });
    }
    let mismatch = runtime
        .complete_callback(&fixture.state, "code=code1&state=sub-mismatch")
        .await
        .unwrap_err();
    assert_eq!(mismatch.code.as_deref(), Some("naccount_identity_changed"));
    assert!(runtime.inner.lock().await.current.is_none());

    server.abort();
}
