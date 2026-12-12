use super::{fixture::Server, *};
use crate::{
    protocol::{dots::web_search, responses::normalize_responses},
    upstream::dots::search::{Executor, EXECUTOR},
};
use futures::StreamExt;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

const SOURCE: &str = "https://example.org/evidence";
const ANSWER: &str =
    "中文😀 [证据](https://example.org/evidence) [不引用](https://example.org/other)";

fn hosted(id: &str) -> Value {
    let mut event = tool(id);
    let params = event
        .pointer_mut("/result/serverRequest/itemToolCall/params")
        .unwrap();
    params["tool"] = json!(web_search::ALIAS);
    params["arguments"] = json!({"query":"fixture evidence"});
    event
}

fn executor(succeed: bool) -> (Executor, Arc<AtomicUsize>) {
    let attempts = Arc::new(AtomicUsize::new(0));
    let counter = attempts.clone();
    (
        Arc::new(move |query| {
            assert_eq!(query, "fixture evidence");
            counter.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                succeed.then(|| {
                    json!({"results":[
                        {"url":SOURCE,"title":"Evidence","content":"fixture"},
                        {"url":"http://127.0.0.1/private","title":"Not a public source"},
                        {"url":SOURCE,"title":"Duplicate"}
                    ]})
                })
            })
        }),
        attempts,
    )
}

fn body(stream: bool, include: bool) -> Value {
    json!({"model":"fixture-model","input":"hello","stream":stream,
        "tools":[{"type":"web_search"}],
        "include":if include {vec![web_search::INCLUDE,"reasoning.encrypted_content"]} else {vec![]},
    })
}

#[tokio::test]
async fn dots_hosted_search_mixed_with_client_tools_only_exposes_client_pending_call() {
    let server = Server::start(
        vec![
            vec![tool("client"), hosted("search")],
            vec![],
            vec![delta("combined answer"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let (executor, attempts) = executor(true);
    let mut body = body(false, true);
    body["tools"]
        .as_array_mut()
        .unwrap()
        .insert(0, request(true).raw_body["tools"][0].clone());
    body["parallel_tool_calls"] = json!(false);
    let req = normalize_responses(body.clone()).unwrap();
    let paused = EXECUTOR
        .scope(executor.clone(), run_json(&runtime, &server, &req))
        .await
        .unwrap();
    assert_eq!(paused["output"][0]["type"], "web_search_call");
    assert_eq!(paused["output"][1]["type"], "function_call");
    assert_eq!(paused["output"].as_array().unwrap().len(), 2);
    assert_eq!(
        server
            .methods()
            .iter()
            .filter(|m| *m == "RespondServerRequest")
            .count(),
        1
    );
    body["previous_response_id"] = paused["id"].clone();
    body["input"] = json!([{"type":"function_call_output","call_id":paused["output"][1]["call_id"],"output":"ok"}]);
    let req = normalize_responses(body).unwrap();
    let done = EXECUTOR
        .scope(executor, run_json(&runtime, &server, &req))
        .await
        .unwrap();
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    assert_eq!(done["output"][0]["content"][0]["text"], "combined answer");
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "RespondServerRequest",
            "Attach",
            "RespondServerRequest"
        ]
    );
}

fn check_sources(answer: &Value, include: bool) {
    assert_eq!(answer["status"], "completed");
    let result = &answer["output"][0];
    assert_eq!(result["type"], "web_search_call");
    assert_eq!(result["status"], "completed");
    assert_eq!(result["action"]["query"], "fixture evidence");
    if include {
        assert_eq!(
            result["action"]["sources"],
            json!([{"type":"url","url":SOURCE}])
        );
    } else {
        assert!(result["action"].get("sources").is_none());
    }
    let annotations = &answer["output"][1]["content"][0]["annotations"];
    assert_eq!(annotations.as_array().unwrap().len(), 1);
    let annotation = &annotations[0];
    assert_eq!(annotation["url"], SOURCE);
    assert_eq!(annotation["title"], "Evidence");
    let end = annotation["end_index"].as_u64().unwrap() as usize;
    assert_eq!(annotation["start_index"], 4);
    assert_eq!(
        ANSWER.chars().skip(4).take(end - 4).collect::<String>(),
        format!("[证据]({SOURCE})")
    );
}

#[tokio::test]
async fn dots_hosted_search_json_executes_once_replays_as_display_metadata() {
    let server = Server::start(
        vec![
            vec![hosted("search")],
            vec![hosted("search"), delta(ANSWER), done()],
            vec![delta("second turn"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let (executor, attempts) = executor(true);
    let mut body = body(false, true);
    let req = normalize_responses(body.clone()).unwrap();
    let answer = EXECUTOR
        .scope(executor.clone(), run_json(&runtime, &server, &req))
        .await
        .unwrap();
    check_sources(&answer, true);
    let mut replay = vec![json!({"role":"user","content":"hello"})];
    replay.extend(answer["output"].as_array().unwrap().iter().cloned());
    replay.push(json!({"role":"user","content":"continue"}));
    body["input"] = json!(replay);
    let continued = EXECUTOR
        .scope(
            executor,
            run_json(&runtime, &server, &normalize_responses(body).unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(continued["output"][0]["content"][0]["text"], "second turn");
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    assert_eq!(
        server.methods(),
        [
            "Prewarm",
            "Attach",
            "AddUserMessage",
            "RespondServerRequest",
            "Attach",
            "AddUserMessage"
        ]
    );
}

#[tokio::test]
async fn dots_hosted_search_sse_keeps_executor_after_scope_and_cites_only_real_results() {
    let server = Server::start(
        vec![vec![hosted("search")], vec![delta(ANSWER), done()]],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let mut body = body(true, false);
    body["tools"][0]["type"] = json!("web_search_preview");
    let req = normalize_responses(body).unwrap();
    assert!(web_search::wants_live(&req));
    let (executor, attempts) = executor(true);
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    let account = payload();
    let response = EXECUTOR
        .scope(
            executor,
            with_caller(runtime.execute_stream_at(
                &client,
                Duration::from_secs(3),
                "account-a",
                &account,
                &req,
                "fixture-model",
                &server.url,
            )),
        )
        .await
        .unwrap();
    let UpstreamStreamingResponse::NativeEvents(mut stream) = response.split_native_usage().0
    else {
        panic!("native stream")
    };
    assert_eq!(attempts.load(Ordering::SeqCst), 0);
    let mut frames = Vec::new();
    while let Some(frame) = stream.next().await {
        let frame = frame.unwrap();
        let data = std::str::from_utf8(&frame)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap();
        frames.push(serde_json::from_str::<Value>(data).unwrap());
    }
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    let terminal = frames.last().unwrap();
    assert_eq!(terminal["type"], "response.completed");
    check_sources(&terminal["response"], false);
    assert_eq!(
        frames
            .iter()
            .filter(|v| v["type"] == "response.web_search_call.completed")
            .count(),
        1
    );
    let annotation = frames
        .iter()
        .find(|v| v["type"] == "response.output_text.annotation.added")
        .unwrap();
    assert_eq!(annotation["output_index"], 1);
    assert_eq!(
        annotation["annotation"],
        terminal["response"]["output"][1]["content"][0]["annotations"][0]
    );
}

#[tokio::test]
async fn dots_hosted_search_failure_keeps_auto_turn_and_cannot_satisfy_forced_search() {
    for forced in [false, true] {
        let server = Server::start(
            vec![vec![hosted("search")], vec![delta("cannot verify"), done()]],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let (executor, attempts) = executor(false);
        let mut body = body(false, true);
        if forced {
            body["tools"][0]["type"] = json!("web_search_preview_2025_03_11");
            body["tool_choice"] = json!({"type":"web_search_preview_2025_03_11"});
        }
        let req = normalize_responses(body).unwrap();
        let result = EXECUTOR
            .scope(executor, run_json(&runtime, &server, &req))
            .await;
        let replies: Vec<_> = server
            .seen()
            .into_iter()
            .filter_map(|(_, v)| {
                v.pointer("/request/result/dynamicToolCallResponse")
                    .cloned()
            })
            .collect();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["success"], false);
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        if forced {
            let err = result.unwrap_err();
            assert_eq!(err.http_status, Some(502));
            assert_eq!(
                err.code.as_deref(),
                Some("dots_required_search_unavailable")
            );
        } else {
            let answer = result.unwrap();
            assert_eq!(answer["output"][0]["status"], "failed");
            assert!(answer.pointer("/output/0/action/sources").is_none());
            assert_eq!(answer["output"][1]["content"][0]["text"], "cannot verify");
        }
    }
}

#[tokio::test]
async fn dots_hosted_search_offline_does_not_execute_even_with_a_live_executor() {
    let server = Server::start(
        vec![
            vec![hosted("offline")],
            vec![delta("unavailable offline"), done()],
        ],
        false,
    )
    .await;
    let runtime = Runtime::default();
    let (executor, attempts) = executor(true);
    let mut body = body(false, true);
    body["tools"][0]["type"] = json!("web_search_preview");
    body["tools"][0]["external_web_access"] = json!(false);
    let req = normalize_responses(body).unwrap();
    assert!(!web_search::wants_live(&req));
    let answer = EXECUTOR
        .scope(executor, run_json(&runtime, &server, &req))
        .await
        .unwrap();
    assert_eq!(attempts.load(Ordering::SeqCst), 0);
    assert_eq!(answer["output"][0]["status"], "failed");
    assert_eq!(
        answer["output"][1]["content"][0]["text"],
        "unavailable offline"
    );
}

#[tokio::test]
async fn dots_hosted_search_preview_rejects_duplicate_alias_and_unsupported_options_before_send() {
    let server = Server::start(vec![], false).await;
    let runtime = Runtime::default();
    for tools in [
        json!([{"type":"web_search"},{"type":"web_search_preview"}]),
        json!([{"type":"web_search_preview","search_context_size":"high"}]),
        json!([{"type":"web_search_preview_2025_03_11","external_web_access":"false"}]),
    ] {
        let mut body = body(false, true);
        body["tools"] = tools;
        let req = normalize_responses(body).unwrap();
        let err = run_json(&runtime, &server, &req).await.unwrap_err();
        assert_eq!(err.http_status, Some(400));
        assert_eq!(err.code.as_deref(), Some("dots_unsupported_request"));
    }
    assert!(server.methods().is_empty());
}

#[tokio::test]
async fn dots_hosted_search_never_executes_an_unbound_or_undeclared_event() {
    for (with_search, unbind, code) in [
        (true, true, "dots_tool_invalid"),
        (false, false, "dots_tool_unknown"),
    ] {
        let mut event = hosted("search");
        if unbind {
            event
                .pointer_mut("/result/serverRequest/itemToolCall/params")
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("turnId");
        }
        let server = Server::start(vec![vec![event]], false).await;
        let req = if with_search {
            normalize_responses(body(false, false)).unwrap()
        } else {
            request(false)
        };
        let runtime = Runtime::default();
        let (executor, attempts) = executor(true);
        let err = EXECUTOR
            .scope(executor, run_json(&runtime, &server, &req))
            .await
            .unwrap_err();
        assert_eq!(err.code.as_deref(), Some(code));
        assert_eq!(attempts.load(Ordering::SeqCst), 0);
        assert!(!server.methods().iter().any(|m| m == "RespondServerRequest"));
    }
}
