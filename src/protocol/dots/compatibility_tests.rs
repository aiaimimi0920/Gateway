use super::{request::prepare, CustomInput, TEST_DESKTOP_TOOLS};
use crate::protocol::responses::{desktop_tools_fixture, normalize_responses};
use serde_json::{json, Value};

const EXEC_GRAMMAR: &str = r"
start: pragma_source | plain_source
pragma_source: PRAGMA_LINE NEWLINE SOURCE
plain_source: SOURCE

PRAGMA_LINE: /[ \t]*\/\/ @exec:[^\r\n]*/
NEWLINE: /\r?\n/
SOURCE: /[\s\S]+/
";

fn desktop() -> Value {
    let mut body = desktop_tools_fixture("fixture", true);
    body["input"][0]["tools"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "type":"namespace","name":"functions","tools":[{
                "type":"custom","name":"exec","format":{
                    "type":"grammar","syntax":"lark","definition":EXEC_GRAMMAR
                }
            }]
        }));
    body
}

#[test]
fn dots_default_desktop_request_is_projected_without_leaking_client_metadata() {
    let body = desktop();
    let req = normalize_responses(body.clone()).unwrap();
    let prepared = prepare(&req, "fixture").unwrap();
    assert!(prepared.desktop_bridge && prepared.serial_tools);
    assert!(prepared.prewarm["developerInstructions"]
        .as_str()
        .unwrap()
        .contains("moderate level"));
    let tool = &prepared.tool_names["gateway_tool_1"];
    assert_eq!(tool.namespace.as_deref(), Some("functions"));
    assert!(tool.custom == Some(CustomInput::CodexExec));
    assert_eq!(prepared.add_message["effort"], "low");
    for fields in [&prepared.prewarm, &prepared.add_message] {
        for key in [
            "include",
            "client_metadata",
            "prompt_cache_key",
            "reasoning",
            "text",
        ] {
            assert!(fields.get(key).is_none());
        }
    }
    let mut other = body;
    other["client_metadata"]["turn_id"] = json!("next-turn");
    other["prompt_cache_key"] = json!("untrusted-hint");
    let changed = normalize_responses(other).unwrap();
    assert_eq!(
        prepared.signature,
        prepare(&changed, "fixture").unwrap().signature
    );
    assert!(TEST_DESKTOP_TOOLS
        .sync_scope(false, || prepare(&req, "fixture"))
        .is_err());
}

#[test]
fn dots_desktop_validates_known_grammar_and_exact_string_payload() {
    let mut body = desktop();
    body["input"][0]["tools"][1]["tools"][0]["format"]["definition"] = json!("start: \"x\"");
    assert!(prepare(&normalize_responses(body).unwrap(), "fixture").is_err());
    let source = "  // 注释\r\nreturn 1;\n";
    let raw = json!({"input":source});
    for value in [raw.clone(), json!(raw.to_string())] {
        assert_eq!(
            CustomInput::CodexExec.decode(&value).as_deref(),
            Some(source)
        );
    }
    for value in [
        json!({"input":""}),
        json!({"input":"x","extra":false}),
        json!({"input":123}),
        json!(r#"{"input":"first","input":"second"}"#),
    ] {
        assert!(CustomInput::CodexExec.decode(&value).is_none());
    }
    assert_eq!(
        CustomInput::Text.decode(&json!({"input":""})).as_deref(),
        Some("")
    );
}
