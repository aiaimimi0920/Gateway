//! Loopback-only CDP fixtures; never open a browser or inspect a real login.
use super::*;
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

#[test]
fn gemini_target_filter_excludes_wrong_pages_accounts_and_origins() {
    for url in [
        "https://gemini.google.com/app",
        "https://gemini.google.com/u/0/app/chat?authuser=0",
    ] {
        assert_eq!(check_target(url), Ok(()));
    }
    for url in [
        "https://gemini.google.com/about",
        "https://gemini.google.com/u/1/app",
        "https://gemini.google.com/application",
        "https://gemini.google.com/app?authuser=1",
        "https://gemini.google.com/app?authuser=0&authuser=0",
        "https://gemini.google.com.evil.invalid/app",
        "http://gemini.google.com/app",
        "https://accounts.google.com/ServiceLogin",
    ] {
        assert!(check_target(url).is_err(), "{url}");
    }
    assert_eq!(
        check_target("https://gemini.google.com/u/2/app"),
        Err("gemini_non_default_account")
    );
    assert_eq!(
        check_target("https://accounts.google.com/ServiceLogin"),
        Err("gemini_sign_in_visible")
    );
    assert_eq!(
        check_target("https://gemini.google.com/about"),
        Err("gemini_app_page_missing")
    );
}

#[test]
fn gemini_probe_allows_only_a_known_positive_result_and_never_echoes_page_data() {
    let result = |value| json!({"result":{"type":"string","value":value}});
    assert_eq!(page_check(&result("ready")), PageCheck::Ready);
    for (tag, reason) in [
        ("account_missing", "gemini_account_control_missing"),
        ("composer_missing", "gemini_composer_missing"),
        ("sign_in", "gemini_sign_in_visible"),
        ("challenge", "gemini_verification_visible"),
        ("wrong_account", "gemini_non_default_account"),
        ("loading", "gemini_app_not_ready"),
        ("outside_app", "gemini_app_page_missing"),
        ("private-page-text", "gemini_login_check_failed"),
    ] {
        assert_eq!(page_check(&result(tag)), PageCheck::Pending(reason));
    }
    let mut exception = result("ready");
    exception["exceptionDetails"] = json!({"text":"private-page-text"});
    for value in [
        exception,
        Value::Null,
        json!({"result":{"type":"boolean","value":true}}),
    ] {
        assert_eq!(
            page_check(&value),
            PageCheck::Pending("gemini_login_check_failed")
        );
    }
}

async fn mock_login(fatal: bool) -> Result<(), &'static str> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("ws://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        let mut rounds = 0;
        let mut attached = Vec::new();
        while let Some(Ok(Message::Text(text))) = ws.next().await {
            let request: Value = serde_json::from_str(&text).unwrap();
            let id = request["id"].clone();
            let result = match request["method"].as_str().unwrap() {
                "Target.getTargets" => {
                    rounds += 1;
                    json!({"targetInfos":[
                        {"type":"page","targetId":"about","url":"https://gemini.google.com/about"},
                        {"type":"page","targetId":"other-account","url":"https://gemini.google.com/u/1/app"},
                        {"type":"page","targetId":format!("app-{rounds}"),"url":"https://gemini.google.com/app"}
                    ]})
                }
                "Target.attachToTarget" => {
                    let target = request["params"]["targetId"].as_str().unwrap();
                    assert!(target.starts_with("app-"));
                    attached.push(target.to_string());
                    json!({"sessionId":target})
                }
                "Runtime.evaluate" if rounds == 1 => {
                    if fatal {
                        ws.send(Message::Close(None)).await.unwrap();
                        return attached;
                    }
                    ws.send(Message::Text(
                        json!({"id":id,"error":{"code":-32000,
                        "message":"Execution context was destroyed."}})
                        .to_string(),
                    ))
                    .await
                    .unwrap();
                    continue;
                }
                "Runtime.evaluate" if rounds == 2 => {
                    json!({"result":{"type":"string","value":"account_missing"}})
                }
                "Runtime.evaluate" => json!({"result":{"type":"string","value":"ready"}}),
                "Target.detachFromTarget" => json!({}),
                method => panic!("unexpected command {method}"),
            };
            ws.send(Message::Text(json!({"id":id,"result":result}).to_string()))
                .await
                .unwrap();
        }
        attached
    });
    let (mut ws, _) = tokio_tungstenite::connect_async(endpoint).await.unwrap();
    let result = verify(&mut ws, &mut 1).await;
    let _ = ws.close(None).await;
    let targets = server.await.unwrap();
    assert_eq!(
        targets,
        if fatal {
            vec!["app-1"]
        } else {
            vec!["app-1", "app-2", "app-3"]
        }
    );
    result
}

#[tokio::test]
async fn gemini_login_reselects_after_navigation_without_attaching_other_accounts() {
    assert!(mock_login(false).await.is_ok());
}

#[tokio::test]
async fn gemini_login_does_not_retry_a_closed_cdp_connection() {
    assert_eq!(mock_login(true).await.unwrap_err(), "cdp_closed");
}
