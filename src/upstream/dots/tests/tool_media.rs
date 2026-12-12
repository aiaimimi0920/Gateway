//! Public tool-result normalization through the real HTTP transport, without media rewriting.
use super::{fixture::Server, *};
use crate::protocol::{openai::normalize_chat_completions, responses::normalize_responses};
use base64::{engine::general_purpose::STANDARD, Engine};

pub(super) fn image(format: image::ImageFormat) -> String {
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(3, 2)
        .write_to(&mut buffer, format)
        .unwrap();
    let mime = if format == image::ImageFormat::Png {
        "image/png"
    } else {
        "image/jpeg"
    };
    format!(
        "data:{mime};base64,{}",
        STANDARD.encode(buffer.into_inner())
    )
}

fn normalize(body: Value, responses: bool) -> CanonicalRelayRequest {
    if responses {
        normalize_responses(body).unwrap()
    } else {
        normalize_chat_completions(body).unwrap()
    }
}

fn initial(responses: bool) -> Value {
    if responses {
        return request(true).raw_body;
    }
    let mut function = request(true).raw_body["tools"][0].clone();
    function.as_object_mut().unwrap().remove("type");
    json!({
        "model":"fixture-model","messages":[{"role":"user","content":"hello"}],
        "tools":[{"type":"function","function":function}]
    })
}

fn followup(mut body: Value, head: &Value, parts: Vec<Value>, responses: bool) -> Value {
    if responses {
        body["previous_response_id"] = head["id"].clone();
        body["input"] = json!([{
            "type":"function_call_output","call_id":head["output"][0]["call_id"],"output":parts
        }]);
    } else {
        let message = &head["choices"][0]["message"];
        body["messages"] = json!([
            {"role":"user","content":"hello"},
            {"role":"assistant","content":message["content"],"tool_calls":message["tool_calls"]},
            {"role":"tool","tool_call_id":message["tool_calls"][0]["id"],"content":parts}
        ]);
    }
    body
}

fn image_part(url: &str, responses: bool) -> Value {
    if responses {
        json!({"type":"input_image","image_url":url})
    } else {
        json!({"type":"image_url","image_url":{"url":url}})
    }
}

#[tokio::test]
async fn dots_tool_images_preserve_exact_bytes_and_original_rpc_identity_for_both_ingresses() {
    for responses in [false, true] {
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
            for mixed in [false, true] {
                let server = Server::start(
                    vec![
                        vec![tool("native-request")],
                        vec![delta("accepted"), done()],
                    ],
                    false,
                )
                .await;
                let runtime = Runtime::default();
                let body = initial(responses);
                let first = run_json(&runtime, &server, &normalize(body.clone(), responses))
                    .await
                    .unwrap();
                let url = image(format);
                let mut parts = Vec::new();
                let mut wire = Vec::new();
                if mixed {
                    parts.push(json!({
                        "type":if responses {"input_text"} else {"text"},"text":"fixture caption"
                    }));
                    wire.push(json!({"inputText":{"text":"fixture caption"}}));
                }
                parts.push(image_part(&url, responses));
                wire.push(json!({"inputImage":{"imageUrl":url}}));
                let next = normalize(followup(body, &first, parts, responses), responses);
                run_json(&runtime, &server, &next).await.unwrap();
                assert_eq!(
                    server.methods(),
                    [
                        "Prewarm",
                        "Attach",
                        "AddUserMessage",
                        "Attach",
                        "RespondServerRequest"
                    ]
                );
                assert_eq!(
                    server.seen()[4].1["request"],
                    json!({
                        "threadId":"thread-fixture","requestId":"native-request",
                        "result":{"dynamicToolCallResponse":{
                            "success":true,"contentItems":{"values":wire}
                        }}
                    })
                );
            }
        }
    }
}

#[tokio::test]
async fn dots_invalid_tool_images_send_nothing_and_allow_correction_on_same_head() {
    for responses in [false, true] {
        let server = Server::start(
            vec![vec![tool("pending-image")], vec![delta("accepted"), done()]],
            false,
        )
        .await;
        let runtime = Runtime::default();
        let body = initial(responses);
        let head = run_json(&runtime, &server, &normalize(body.clone(), responses))
            .await
            .unwrap();
        for url in [
            "https://example.invalid/must-not-fetch.png",
            "data:image/png;base64,!!!!",
            "data:image/jpeg;base64,/9j/AA==",
            "data:image/gif;base64,R0lGODlh",
        ] {
            let bad = followup(
                body.clone(),
                &head,
                vec![image_part(url, responses)],
                responses,
            );
            assert!(run_json(&runtime, &server, &normalize(bad, responses))
                .await
                .is_err());
            assert_eq!(server.methods(), ["Prewarm", "Attach", "AddUserMessage"]);
        }
        let url = image(image::ImageFormat::Png);
        let fixed = followup(body, &head, vec![image_part(&url, responses)], responses);
        run_json(&runtime, &server, &normalize(fixed, responses))
            .await
            .unwrap();
        assert_eq!(server.methods().len(), 5);
        assert_eq!(
            server.seen()[4].1["request"]["result"]["dynamicToolCallResponse"]["contentItems"]
                ["values"],
            json!([{"inputImage":{"imageUrl":url}}])
        );
    }
}
