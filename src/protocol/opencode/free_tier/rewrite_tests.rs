use super::envelope::text_of;
use super::identity::environment_block;
use super::*;
use crate::protocol::opencode::EndpointKind;
use serde_json::{json, Value};

fn apply(endpoint: EndpointKind, body: &mut Value, model: &str) -> Rewrite {
    super::apply(endpoint, body, model).unwrap()
}

#[test]
fn free_model_detection() {
    use crate::protocol::opencode::catalog::metered_free_chat_restricted;
    assert!(metered_free_chat_restricted("opencode/grok-code-fast-free"));
    assert!(metered_free_chat_restricted("big-pickle"));
    assert!(metered_free_chat_restricted("opencode/big-pickle"));
    assert!(!metered_free_chat_restricted("jev-embed-free"));
    assert!(!metered_free_chat_restricted("opencode/claude-sonnet-4-5"));
}

#[test]
fn env_block_matches_cli_shape() {
    // 2024-01-01T00:00:00Z -> Mon Jan 01 2024
    let block = environment_block("opencode/grok-code-fast-free", 1_704_067_200);
    assert!(block.contains("The exact model ID is opencode/grok-code-fast-free"));
    // 残缺数组（重复开头、缺 </env>）必须在这里暴露；只查 contains 会漏掉。
    assert_eq!(block.matches("<env>").count(), 1, "{block}");
    let generated = identity::preamble("test-model");
    for field in [
        "Working directory:",
        "Workspace root folder:",
        "Is directory a git repo:",
    ] {
        assert!(
            !generated.contains(field),
            "unexpected gateway-injected field: {field}"
        );
    }
    assert!(block.contains("Today's date: Mon Jan 01 2024"), "{block}");
    assert!(block.trim_end().ends_with("</env>"), "{block}");
}

#[test]
fn chat_request_is_rewritten_into_cli_shape() {
    let mut body = json!({
        "model": "opencode/grok-code-fast-free",
        "messages": [{ "role": "user", "content": "hi" }],
        "tools": [{ "type": "function", "function": { "name": "lookup_weather", "parameters": { "type": "object" } } }]
    });
    let rewrite = apply(
        EndpointKind::ChatCompletions,
        &mut body,
        "opencode/grok-code-fast-free",
    );
    assert_eq!(body["stream"], json!(true));
    assert_eq!(body["max_completion_tokens"], json!(MAX_COMPLETION_TOKENS));
    assert_eq!(body["stream_options"]["include_usage"], json!(true));
    assert_eq!(body["messages"][0]["role"], json!("system"));
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.starts_with(PROMPT_MARKER));
    assert!(system.contains("<env>"));

    let tools = body["tools"].as_array().unwrap();
    assert_eq!(tools.len(), OFFICIAL_TOOL_NAMES.len() + 1);
    // 调用方工具原位改名保留且排在前面，官方清单恒追加在后。
    let renamed = tools[0]["function"]["name"].as_str().unwrap();
    assert!(renamed.starts_with("mcp_"), "{renamed}");
    assert_eq!(
        tools.last().unwrap()["function"]["name"],
        json!(OFFICIAL_TOOL_NAMES[OFFICIAL_TOOL_NAMES.len() - 1])
    );
    let renames = rewrite.renames(Wire::Chat).expect("alias table");
    assert_eq!(renames.table.len(), 1);
    assert_eq!(renames.table.resolve(renamed), Some("lookup_weather"));
}

#[test]
fn messages_request_is_rewritten_into_cli_shape() {
    let mut body = json!({
        "model": "opencode/grok-code-fast-free",
        "system": "be terse",
        "messages": [{ "role": "user", "content": "hi" }],
        "max_tokens": 16
    });
    let rewrite = apply(
        EndpointKind::Messages,
        &mut body,
        "opencode/grok-code-fast-free",
    );
    assert!(rewrite.table.is_empty());
    assert_eq!(body["stream"], json!(true));
    assert_eq!(body["max_tokens"], json!(16));
    let system = text_of(&body["system"]);
    assert!(system.starts_with(PROMPT_MARKER));
    assert!(system.ends_with("be terse"));
    assert_eq!(body["tool_choice"], json!({"type":"none"}));
    assert_eq!(
        body["tools"].as_array().unwrap().len(),
        OFFICIAL_TOOL_NAMES.len()
    );
    assert_eq!(
        body["tools"][0]["name"],
        json!(OFFICIAL_TOOL_NAMES[0]),
        "Anthropic 工具用扁平 input_schema"
    );
    assert!(body["tools"][0].get("input_schema").is_some());
}

#[test]
fn official_prompt_is_not_duplicated() {
    let mut body = json!({
        "messages": [
            { "role": "system", "content": format!("{PROMPT_MARKER} ...") },
            { "role": "user", "content": "hi" }
        ]
    });
    apply(EndpointKind::ChatCompletions, &mut body, "big-pickle");
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert_eq!(system.matches(PROMPT_MARKER).count(), 1);
}

#[test]
fn project_id_is_40_hex() {
    let project = fresh_project_id();
    assert_eq!(project.len(), 40);
    assert!(project.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn named_choice_cannot_select_an_injected_tool() {
    // 免费档拒绝携带其它客户端词汇的工具名；同名工具也必须改名，官方项照常追加。
    let mut body = json!({
        "model": "big-pickle",
        "messages": [{ "role": "user", "content": "hi" }],
        "tools": [{ "type": "function", "function": { "name": "edit", "parameters": { "type": "object" } } }],
        "tool_choice": { "type": "function", "function": { "name": "edit" } }
    });
    for (endpoint, choice) in [
        (EndpointKind::ChatCompletions, body["tool_choice"].clone()),
        (
            EndpointKind::Responses,
            json!({"type":"function","name":"read"}),
        ),
        (EndpointKind::Messages, json!({"type":"tool","name":"edit"})),
        (
            EndpointKind::Responses,
            json!({"type":"allowed_tools","tools":[{"type":"function","name":"edit"}]}),
        ),
    ] {
        body["tool_choice"] = choice;
        let original = body.clone();
        let err = super::apply(endpoint, &mut body, "big-pickle").unwrap_err();
        assert_eq!(
            err.code.as_deref(),
            Some("opencode_free_tool_choice_unsupported")
        );
        assert_eq!(body, original);
    }
}

#[test]
fn tool_limit_counts_distinct_names_and_never_issues_untracked_aliases() {
    let tools: Vec<_> = (0..256)
        .map(|i| json!({"type":"function","function":{"name":format!("f{i}")}}))
        .collect();
    let mut body = json!({"messages":[],"tools":tools});
    body["tools"].as_array_mut().unwrap().push(tools[0].clone());
    let mut accepted = body.clone();
    let table = apply(EndpointKind::ChatCompletions, &mut accepted, "big-pickle").table;
    for (i, t) in accepted["tools"].as_array().unwrap()[..257]
        .iter()
        .enumerate()
    {
        assert_eq!(
            table.resolve(t["function"]["name"].as_str().unwrap()),
            tools[i % 256]["function"]["name"].as_str()
        );
    }
    body["tools"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"function","function":{"name":"overflow"}}));
    let err = super::apply(EndpointKind::ChatCompletions, &mut body, "big-pickle").unwrap_err();
    assert_eq!(err.code.as_deref(), Some("opencode_free_tool_limit"));
}

#[test]
fn tool_choice_auto_only_filled_when_absent() {
    let tools = json!([{ "type": "function", "function": { "name": "lookup_weather" } }]);
    let mut absent = json!({ "messages": [], "tools": tools });
    apply(EndpointKind::ChatCompletions, &mut absent, "big-pickle");
    assert_eq!(absent["tool_choice"], json!("auto"));

    let mut explicit = json!({ "messages": [], "tools": tools, "tool_choice": "required" });
    apply(EndpointKind::ChatCompletions, &mut explicit, "big-pickle");
    assert_eq!(explicit["tool_choice"], json!("required"));
}

#[test]
fn responses_all_tools_use_flat_function_definitions() {
    let mut body = json!({
        "model": "big-pickle",
        "input": "hi",
        "tools": [
            { "type": "function", "name": "lookup_weather", "strict": true, "parameters": { "type": "object" } }
        ]
    });
    let rewrite = apply(EndpointKind::Responses, &mut body, "big-pickle");
    let tools = body["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 14);
    for tool in tools {
        assert_eq!(tool["type"], "function");
        assert!(tool["name"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(tool["parameters"].is_object());
        assert!(tool.get("function").is_none());
    }
    assert_eq!(tools[0]["strict"], true);
    let renamed = tools[0]["name"].as_str().unwrap();
    assert!(renamed.starts_with("mcp_"), "{renamed}");
    let table = rewrite.renames(Wire::Responses).unwrap().table;
    assert_eq!(table.resolve(renamed), Some("lookup_weather"));
}

#[test]
fn history_references_follow_the_wire_names() {
    let mut body = json!({
        "model": "big-pickle",
        "messages": [
            { "role": "user", "content": "hi" },
            { "role": "assistant", "content": null, "tool_calls": [
                { "id": "call_1", "type": "function", "function": { "name": "lookup_weather", "arguments": "{}" } }
            ]},
            { "role": "tool", "tool_call_id": "call_1", "content": "sunny" }
        ],
        "tools": [{ "type": "function", "function": { "name": "lookup_weather", "parameters": { "type": "object" } } }]
    });
    let rewrite = apply(EndpointKind::ChatCompletions, &mut body, "big-pickle");
    // 系统提示会被前置，因此按角色定位助手消息，不假定固定下标。
    let messages = body["messages"].as_array().unwrap();
    let assistant = messages
        .iter()
        .position(|m| m["role"] == json!("assistant"))
        .unwrap();
    let alias = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|t| {
            t["function"]["name"]
                .as_str()
                .filter(|n| n.starts_with("mcp_"))
        })
        .unwrap()
        .to_owned();
    assert_eq!(
        body["messages"][assistant]["tool_calls"][0]["function"]["name"],
        json!(alias)
    );
    let table = rewrite.renames(Wire::Chat).unwrap().table;
    assert_eq!(table.resolve(&alias), Some("lookup_weather"));
}

#[test]
fn anthropic_history_tool_use_follows_the_wire_names() {
    let mut body = json!({
        "model": "big-pickle",
        "messages": [
            { "role": "user", "content": "hi" },
            { "role": "assistant", "content": [
                { "type": "tool_use", "id": "tu_1", "name": "lookup_weather", "input": {} }
            ]}
        ],
        "tools": [{ "name": "lookup_weather", "input_schema": { "type": "object" } }]
    });
    let rewrite = apply(EndpointKind::Messages, &mut body, "big-pickle");
    let alias = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|t| t["name"].as_str().filter(|n| n.starts_with("mcp_")))
        .unwrap()
        .to_owned();
    assert_eq!(body["messages"][1]["content"][0]["name"], json!(alias));
    let table = rewrite.renames(Wire::Messages).unwrap().table;
    assert_eq!(table.resolve(&alias), Some("lookup_weather"));
}

#[test]
fn responses_history_references_follow_the_wire_names() {
    let mut body = json!({
        "model": "big-pickle",
        "input": [
            { "type": "message", "role": "user", "content": "hi" },
            { "type": "function_call", "call_id": "call_1", "name": "lookup_weather", "arguments": "{}" },
            { "type": "function_call_output", "call_id": "call_1", "output": "sunny" }
        ],
        "tools": [{ "type": "function", "name": "lookup_weather", "parameters": { "type": "object" } }]
    });
    let rewrite = apply(EndpointKind::Responses, &mut body, "big-pickle");
    let alias = body["tools"][0]["name"].as_str().unwrap().to_owned();
    assert!(alias.starts_with("mcp_"), "{alias}");
    assert_eq!(body["input"][1]["name"], json!(alias));
    let table = rewrite.renames(Wire::Responses).unwrap().table;
    assert_eq!(table.resolve(&alias), Some("lookup_weather"));
}

#[test]
fn no_caller_tools_still_requires_response_authorization() {
    let mut body = json!({
        "messages": [{ "role": "user", "content": "hi" }],
        "tool_choice": null
    });
    // 无 `tools` 字段时上游仍会看到官方清单；这里只断言调用方别名表为空。
    let rewrite = apply(EndpointKind::ChatCompletions, &mut body, "big-pickle");
    assert!(rewrite.table.is_empty());
    assert!(rewrite.renames(Wire::Chat).is_some());
    assert_eq!(body["tool_choice"], "none");
}

#[test]
fn chat_budget_is_migrated_without_overriding_the_caller() {
    for (fields, expected) in [
        (json!({}), 32000),
        (json!({"max_tokens":128}), 128),
        (json!({"max_completion_tokens":16}), 16),
        (json!({"max_tokens":128,"max_completion_tokens":8}), 8),
    ] {
        let mut body = fields;
        body["messages"] = json!([]);
        apply(EndpointKind::ChatCompletions, &mut body, "big-pickle");
        assert_eq!(body["max_completion_tokens"], expected);
        assert!(body.get("max_tokens").is_none());
    }
}

#[test]
fn structured_system_blocks_and_developer_role_are_preserved() {
    let blocks = json!([
        {"type":"text", "text":"first", "cache_control":{"type":"ephemeral"}},
        {"type":"text", "text":"second", "extra":{"keep":true}}
    ]);
    let mut body = json!({"system":blocks,"max_tokens":16,"messages":[]});
    apply(EndpointKind::Messages, &mut body, "big-pickle");
    assert_eq!(
        &body["system"].as_array().unwrap()[1..],
        blocks.as_array().unwrap()
    );
    let once = body["system"].clone();
    super::envelope::prepend_text(&mut body["system"], "unused");
    assert_eq!(body["system"], once);

    let second = json!({"role":"system","content":"later"});
    let mut chat =
        json!({"messages":[{"role":"developer","content":blocks,"name":"policy"},second]});
    apply(EndpointKind::ChatCompletions, &mut chat, "big-pickle");
    assert_eq!(chat["messages"][0]["role"], "developer");
    assert_eq!(chat["messages"][0]["name"], "policy");
    assert_eq!(
        &chat["messages"][0]["content"].as_array().unwrap()[1..],
        blocks.as_array().unwrap()
    );
    assert_eq!(chat["messages"][1], second);
}

#[test]
fn unsupported_tool_shapes_are_rejected_before_rewrite() {
    for tool in [
        json!({"type":"web_search"}),
        json!({"type":"custom","name":"run"}),
        json!({"type":"function","function":{"name":"nested"}}),
    ] {
        let mut body = json!({"input":"hi","tools":[tool]});
        let before = body.clone();
        assert_eq!(
            super::apply(EndpointKind::Responses, &mut body, "big-pickle")
                .unwrap_err()
                .code
                .as_deref(),
            Some("invalid_opencode_api")
        );
        assert_eq!(body, before);
    }

    let mut messages = json!({"system":[],"messages":[],"tools":[{
        "type":"custom","name":"run","input_schema":{"type":"object"}
    }]});
    let before = messages.clone();
    assert_eq!(
        super::apply(EndpointKind::Messages, &mut messages, "big-pickle")
            .unwrap_err()
            .code
            .as_deref(),
        Some("invalid_opencode_api")
    );
    assert_eq!(messages, before);
}
