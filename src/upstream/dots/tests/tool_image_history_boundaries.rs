//! Fingerprint alignment, authenticated ownership and cache limits guard historical media.
use super::{
    fixture::Server,
    namespace_bridge::{body, call_at},
    reasoning_replay::{append, reply, summary},
    tool_image_bridge::{picture, result, runtime},
    tool_media::image,
    *,
};
use crate::protocol::responses::normalize_responses;

#[tokio::test]
async fn dots_tool_image_cold_history_rejects_role_promotion_before_any_rpc() {
    for enabled in [false, true] {
        for success in [false, true] {
            let server = Server::start(vec![], false).await;
            let runtime = runtime(enabled);
            let mut body = body();
            body["input"].as_array_mut().unwrap().extend([
                json!({"type":"function_call","call_id":"foreign","namespace":"alpha","name":"lookup","arguments":"{}"}),
                result(&json!({"call_id":"foreign"}), vec![picture()], success),
                json!({"role":"user","content":"cold review"}),
            ]);
            let error = run_json(&runtime, &server, &normalize_responses(body).unwrap())
                .await
                .unwrap_err();
            assert_eq!(
                error.code.as_deref(),
                Some("dots_tool_image_history_unbound")
            );
            assert_eq!(error.http_status, Some(400));
            assert!(!error.retryable);
            assert!(server.methods().is_empty());
            assert_eq!(
                runtime.slots.available_permits(),
                super::super::state::CAPACITY
            );
        }
    }
}

#[tokio::test]
async fn dots_tool_image_unbound_history_miss_does_not_consume_valid_head() {
    let server = Server::start(
        vec![vec![call_at(0, "a")], vec![done()], vec![done()]],
        false,
    )
    .await;
    let runtime = runtime(true);
    let mut body = body();
    let first = reply(&runtime, &server, body.clone(), false).await;
    append(
        &mut body,
        &first,
        result(&first["output"][0], vec![picture()], true),
    );
    let ack = reply(&runtime, &server, body.clone(), false).await;
    append(&mut body, &ack, json!({"role":"user","content":"review"}));
    let mut tampered = body.clone();
    tampered["input"][1]["content"] = json!("changed original prompt");
    let before = server.methods();
    let error = run_json(&runtime, &server, &normalize_responses(tampered).unwrap())
        .await
        .unwrap_err();
    assert_eq!(
        error.code.as_deref(),
        Some("dots_tool_image_history_unbound")
    );
    assert_eq!(server.methods(), before);
    assert!(runtime
        .pending
        .lock()
        .unwrap()
        .contains_key(ack["id"].as_str().unwrap()));
    reply(&runtime, &server, body, true).await;
    assert_eq!(
        server.methods().iter().filter(|m| *m == "Prewarm").count(),
        1
    );
}

#[tokio::test]
async fn dots_tool_image_history_sources_align_with_summaries_and_multiple_reversed_batches() {
    let mut second_summary = summary("second summary");
    second_summary["result"]["notification"]["itemReasoningSummaryTextDelta"]["params"]["itemId"] =
        json!("summary-second");
    let server = Server::start(
        vec![
            vec![summary("first summary"), call_at(0, "a"), call_at(1, "b")],
            vec![],
            vec![second_summary, call_at(0, "c")],
            vec![delta("ACK"), done()],
            vec![delta("review"), done()],
        ],
        false,
    )
    .await;
    let runtime = runtime(true);
    let mut body = body();
    body["parallel_tool_calls"] = json!(true);
    body["reasoning"] = json!({"summary":"auto"});
    let first = reply(&runtime, &server, body.clone(), true).await;
    assert_eq!(first["output"][0]["type"], "reasoning");
    let a = picture();
    let b = json!({"type":"input_image","image_url":image(image::ImageFormat::Jpeg)});
    append(
        &mut body,
        &first,
        result(&first["output"][2], vec![b.clone()], true),
    );
    body["input"]
        .as_array_mut()
        .unwrap()
        .push(result(&first["output"][1], vec![a.clone()], true));
    body["previous_response_id"] = first["id"].clone();
    let second = reply(&runtime, &server, body.clone(), false).await;
    assert_eq!(second["output"][0]["type"], "reasoning");
    append(
        &mut body,
        &second,
        result(&second["output"][1], vec![a.clone()], true),
    );
    body["previous_response_id"] = second["id"].clone();
    let ack = reply(&runtime, &server, body.clone(), true).await;
    append(
        &mut body,
        &ack,
        json!({"role":"user","content":"review all"}),
    );
    body["previous_response_id"] = ack["id"].clone();

    // Both caller and account must match before Attach or any image can be sent.
    let request = normalize_responses(body.clone()).unwrap();
    let count = server.seen().len();
    for other_caller in [false, true] {
        let context = crate::upstream::request_identity_context::Context {
            caller_scope: if other_caller {
                "another-caller"
            } else {
                CALLER
            }
            .into(),
            ..Default::default()
        };
        let error = crate::upstream::request_identity_context::within(
            context,
            runtime.execute_json_at(
                &rquest::Client::builder().no_proxy().build().unwrap(),
                Duration::from_secs(3),
                if other_caller {
                    "account-a"
                } else {
                    "another-account"
                },
                &payload(),
                &request,
                "fixture-model",
                &server.url,
            ),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code.as_deref(), Some("dots_continuation_missing"));
        assert_eq!(server.seen().len(), count);
    }
    reply(&runtime, &server, body, false).await;
    let seen = server.seen();
    let input = seen.last().unwrap().1["request"]["input"]["values"]
        .as_array()
        .unwrap();
    assert_eq!(input.len(), 7);
    for (pair, call, picture) in [
        (&input[0..2], &first["output"][2], &b),
        (&input[2..4], &first["output"][1], &a),
        (&input[4..6], &second["output"][1], &a),
    ] {
        let label = pair[0]["text"]["text"].as_str().unwrap();
        assert!(label.contains(call["call_id"].as_str().unwrap()));
        assert!(label.contains(&format!("\"namespace\":{}", call["namespace"])));
        assert_eq!(pair[1]["image"]["image"]["url"], picture["image_url"]);
    }
    assert_eq!(input[6], json!({"text":{"text":"review all"}}));
    assert!(!serde_json::to_string(input).unwrap().contains("summary"));
}

#[tokio::test]
async fn dots_tool_image_history_cache_limit_keeps_delta_without_media() {
    let server = Server::start(
        vec![
            vec![call_at(0, "a")],
            vec![done()],
            vec![delta("next"), done()],
            vec![done()],
        ],
        false,
    )
    .await;
    let runtime = runtime(true);
    let mut body = body();
    let first = reply(&runtime, &server, body.clone(), false).await;
    append(
        &mut body,
        &first,
        result(&first["output"][0], vec![picture()], true),
    );
    body["previous_response_id"] = first["id"].clone();
    let ack = reply(&runtime, &server, body.clone(), false).await;
    {
        let mut entries = runtime.pending.lock().unwrap();
        let session = &mut entries
            .get_mut(ack["id"].as_str().unwrap())
            .unwrap()
            .session;
        assert!(!session.image_replay.is_empty());
        session
            .history
            .resize(super::super::history::MAX_MESSAGES, [0; 32]);
    }
    body["previous_response_id"] = ack["id"].clone();
    body["input"] = json!([body["input"][0].clone(), {"role":"user","content":"next"}]);
    let next = reply(&runtime, &server, body.clone(), true).await;
    {
        let entries = runtime.pending.lock().unwrap();
        let session = &entries.get(next["id"].as_str().unwrap()).unwrap().session;
        assert!(!session.full_history);
        assert!(session.history.is_empty() && session.image_replay.is_empty());
    }
    body["previous_response_id"] = next["id"].clone();
    reply(&runtime, &server, body, false).await;
    assert_eq!(
        server.seen().last().unwrap().1["request"]["input"],
        json!({"values":[{"text":{"text":"next"}}]})
    );
}
