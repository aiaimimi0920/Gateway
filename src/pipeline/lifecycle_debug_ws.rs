use super::*;
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};

pub(super) async fn upstream(ws: axum::extract::ws::WebSocketUpgrade) -> axum::response::Response {
    use axum::extract::ws::Message;
    ws.on_upgrade(|mut socket| async move {
        while let Some(Ok(Message::Text(request))) = socket.recv().await {
            let body: Value = serde_json::from_str(&request).unwrap();
            let input = body["input"].as_str().unwrap();
            for event in [
                json!({"type":"response.output_text.delta","delta":input}),
                json!({"type":"response.completed","response":{"id":format!("resp_{input}"),
                    "object":"response","status":"completed","output":[],"usage":{
                    "input_tokens":10,"input_tokens_details":{"cached_tokens":0},"output_tokens":1,"total_tokens":11}}}),
            ] {
                if socket.send(Message::Text(event.to_string())).await.is_err() { return; }
            }
        }
    })
}

#[test]
fn debug_audit_real_socket() {
    run(round_trips);
}

async fn round_trips() {
    let lab = Lab::new().await;
    lab.enabled(true).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v1/responses", listener.local_addr().unwrap());
    let router = lab.router.clone();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut request = url.as_str().into_client_request().unwrap();
    request.headers_mut().insert(
        "authorization",
        "Bearer public-api-contract-secret".parse().unwrap(),
    );
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    for input in ["first", "second"] {
        let text =
            json!({"type":"response.create","input":input,"model":"gpt-fixture"}).to_string();
        socket.send(Message::Text(text.clone())).await.unwrap();
        let mut frames = vec![];
        for expected in ["response.output_text.delta", "response.completed"] {
            let msg = socket.next().await.unwrap().unwrap().into_text().unwrap();
            let event: Value = serde_json::from_str(&msg).unwrap();
            assert_eq!(event["type"], expected, "{event}");
            frames.push(msg);
        }
        let status = lab.drain().await;
        let mut matched = false;
        for row in lab
            .fixture
            .local
            .list_audits(&Default::default())
            .await
            .unwrap()
        {
            let detail = lab.hub.detail(row.id, None, true).await.unwrap();
            if detail["attachments"][0]["text"] != text {
                continue;
            }
            assert_eq!(detail["state"], "retained", "{}", detail["issues"]);
            assert_eq!(detail["attempts"], 1);
            assert_eq!(detail["observedSends"], 1);
            let wire = detail["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|event| event["stage"] == "wire")
                .unwrap();
            assert_eq!(wire["meta"]["reused"], input == "second");
            assert_eq!(detail["comparison"]["finalUpstreamRead"], "zero");
            assert!(!detail.to_string().contains("synthetic-provider-secret"));
            for stage in ["client", "upstream"] {
                let observed: Vec<_> = detail["attachments"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|a| a["stage"] == stage)
                    .map(|a| a["text"].as_str().unwrap())
                    .collect();
                assert_eq!(observed, frames);
            }
            matched = true;
        }
        assert!(matched, "{status}");
    }
    drop(socket);
    server.abort();
    lab.finish().await;
}
