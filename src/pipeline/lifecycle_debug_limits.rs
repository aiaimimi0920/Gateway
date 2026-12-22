//! Administrative boundary, live stream cancellation and resource isolation.
use super::*;

#[test]
fn debug_audit_limits_and_disconnect() {
    run(isolation);
}

async fn isolation() {
    let lab = Lab::new().await;
    let grant = console::grant_console_secret_access(&lab.fixture.console.state).await;
    for (peer, proxy) in [("192.0.2.1:2345", false), ("127.0.0.1:3456", true)] {
        let mut req = Request::post("/v1/internal/gateway/console/debug-audit")
            .extension(ConnectInfo(peer.parse::<SocketAddr>().unwrap()))
            .header("content-type", "application/json")
            .header("x-management-token", console::MANAGEMENT_TOKEN)
            .header("x-secret-grant", &grant);
        if proxy {
            req = req.header("x-forwarded-for", "127.0.0.1");
        }
        let reply = lab
            .router
            .clone()
            .oneshot(req.body(Body::from(r#"{"action":"status"}"#)).unwrap())
            .await
            .unwrap();
        assert!(reply.status().is_client_error());
    }

    let mut config = lab.hub.status().await.unwrap()["settings"].clone();
    config["enabled"] = json!(true);
    config["maxMib"] = json!(1);
    let authorized = lab
        .admin(
            json!({"action":"configure","settings":config}),
            console::MANAGEMENT_TOKEN,
            &grant,
        )
        .await;
    assert_eq!(authorized.status(), 200);
    let body = json!({"model":"synthetic-model","input":"A".repeat(400_000)}).to_string();
    let (_, first) = lab.request(&body).await;
    let status = lab.drain().await;
    assert_eq!(status["warning"], "capacity_reached", "{status}");
    assert_eq!(status["count"], 0);
    let (_, second) = lab.request(&body).await;
    assert_eq!(first, second);
    assert_eq!(lab.sent.lock().unwrap().len(), 2);
    assert_eq!(lab.drain().await["count"], 0);

    lab.enabled(true).await;
    let stream = json!({"model":"synthetic-model","input":"dropped","stream":true}).to_string();
    let response = lab
        .router
        .clone()
        .oneshot(
            Request::post("/v1/responses")
                .header("authorization", "Bearer public-api-contract-secret")
                .header("content-type", "application/json")
                .body(Body::from(stream.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(response.status().is_success());
    // Simulate a client leaving after the headers, without draining or replaying the body.
    drop(response);
    let a = r#"{"model":"synthetic-model","input":"hit"}"#;
    let b = r#"{"model":"synthetic-model","input":"zero"}"#;
    tokio::join!(lab.request(a), lab.request(b));
    assert_eq!(lab.drain().await["count"], 3);
    assert_eq!(lab.sent.lock().unwrap().len(), 5);
    let mut observed = Vec::new();
    for row in lab
        .fixture
        .local
        .list_audits(&Default::default())
        .await
        .unwrap()
    {
        let info = lab.hub.detail(row.id, None, true).await.unwrap();
        if info["state"] == "not_retained" {
            continue;
        }
        let entry = info["attachments"][0]["text"].as_str().unwrap();
        if entry == stream {
            assert_eq!(info["state"], "partial");
            assert!(info["issues"].to_string().contains("dropped_before_eof"));
        } else {
            assert_eq!(info["state"], "retained", "{}", info["issues"]);
            assert_eq!(
                info["comparison"]["finalUpstreamRead"],
                if entry == a { "positive" } else { "zero" }
            );
        }
        observed.push(entry.to_owned());
    }
    for entry in [a, b, &stream] {
        assert!(observed.iter().any(|e| e == entry));
    }
    lab.finish().await;
}
