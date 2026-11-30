//! OpenCode 免费层（public anonymous tier）线路指纹。
//!
//! 移植自 `opencode2api`(6Kmfi6HP/opencode2api, 2026-11-14 free-tier reference
//! alignment)。免费模型的上游门禁只放行「官方 CLI 形状」的请求：系统提示词必须
//! 带官方 `<env>` 块与 skills 清单，`tools` 必须是官方内置工具清单加上改名后的
//! 调用方工具，且免费档只走流式。缺任何一项都会被 401/403/429 拒绝。
//!
//! 本模块只做「请求形状对齐」，不改变调用方语义：
//! * 官方 prompt(`fingerprint/opencode-prompt-v2.txt`) + `<env>` 环境块 + skills；
//! * 官方 13 个内置工具（占位工具），调用方工具改名 `clnt_<digest>` 以便回写；
//! * `stream=true` + `stream_options.include_usage=true` + 32000 输出预算；
//! * 每请求伪造 40-hex `x-opencode-project`，匿名令牌固定 `Bearer public`。

use std::sync::OnceLock;

use rquest::header::{HeaderMap, HeaderValue};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::EndpointKind;

/// 免费层匿名令牌；上游对空令牌同样按匿名处理。
pub(crate) const PUBLIC_TOKEN: &str = "public";

/// 免费模型的默认输出预算（与 opencode2api 一致）。
pub(crate) const MAX_COMPLETION_TOKENS: u64 = 32_000;

/// 官方 prompt 的首行；命中即认为调用方已经是官方 CLI，不再重复前置。
const PROMPT_MARKER: &str = "You are opencode, an interactive CLI tool";

const OFFICIAL_PROMPT: &str = include_str!("fingerprint/opencode-prompt-v2.txt");
const OFFICIAL_TOOLS_JSON: &str = include_str!("fingerprint/opencode-tools-v2.json");

/// CLI 在 `<env>` 之后追加的内置 skill 清单（静态）。
const SKILLS: &str = "Skills provide specialized instructions and workflows for specific tasks.
Use the skill tool to load a skill when a task matches its description.
<available_skills>
  <skill>
    <name>customize-opencode</name>
    <description>Use ONLY when the user is editing or creating opencode's own configuration: opencode.json, opencode.jsonc, files under .opencode/, or files under ~/.config/opencode/. Also use when creating or fixing opencode agents, subagents, skills, plugins, MCP servers, or permission rules. Do not use for the user's own application code, or for any project that is not configuring opencode itself.</description>
    <location>&lt;built-in&gt;</location>
  </skill>
</available_skills>";

/// 官方内置工具名，顺序与 CLI 上报顺序一致（指纹敏感，勿随意调整）。
const OFFICIAL_TOOL_NAMES: [&str; 13] = [
    "edit",
    "execute",
    "glob",
    "grep",
    "question",
    "read",
    "shell",
    "skill",
    "subagent",
    "webfetch",
    "websearch",
    "write",
    "patch",
];

/// 一次改写的结果：是否生效，以及 upstream 别名到调用方原名的映射。
#[derive(Debug, Default, Clone)]
pub(crate) struct Rewrite {
    pub(crate) applied: bool,
    pub(crate) aliases: Vec<(String, String)>,
}

impl Rewrite {
    /// 把上游返回的别名工具名还原成调用方原名。
    pub(crate) fn restore<'a>(&'a self, upstream_name: &'a str) -> Option<&'a str> {
        self.aliases
            .iter()
            .find(|(alias, _)| alias == upstream_name)
            .map(|(_, original)| original.as_str())
    }
}

/// 免费模型判定：`-free` 后缀（`opencode/*-free`）与不带后缀的免费模型。
pub(crate) fn is_free_model(model: &str) -> bool {
    let model = model.trim();
    let bare = model.rsplit('/').next().unwrap_or(model).to_ascii_lowercase();
    bare == "big-pickle" || bare.ends_with("-free")
}

/// 渲染官方 `<env>` 块。工作日/日期由 unix 时间戳换算，避免额外依赖。
pub(crate) fn environment_block(model: &str, workdir: &str, unix_secs: i64) -> String {
    let api_model = model
        .trim()
        .strip_prefix("opencode/")
        .unwrap_or(model.trim());
    let api_model = if api_model.is_empty() { "unknown" } else { api_model };
    let directory = if workdir.trim().is_empty() { "/workspace" } else { workdir.trim() };
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    };
    [
        format!("You are powered by the model named {api_model}. The exact model ID is opencode/{api_model}"),
        "Here is some useful information about the environment you are running in:".to_owned(),
        "<env>".to_owned(),
        format!("  Working directory: {directory}"),
        format!("  Workspace root folder: {directory}"),
        "  Is directory a git repo: yes".to_owned(),
        format!("  Platform: {platform}"),
        format!("  Today's date: {}", utc_date(unix_secs)),
        "</env>".to_owned(),
    ]
    .join("\n")
}

/// 官方 system prompt + 环境块 + skills 清单。
pub(crate) fn preamble(model: &str) -> String {
    let workdir = std::env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "/workspace".to_owned());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    format!(
        "{OFFICIAL_PROMPT}\n\n{}\n\n{SKILLS}",
        environment_block(model, &workdir, now)
    )
}

/// 与官方 CLI 一致的 `clnt_` 别名（一次性、按请求映射，不跨请求复用）。
pub(crate) fn caller_tool_alias(name: &str) -> String {
    let digest = Sha256::digest(name.as_bytes());
    format!("clnt_{}", &hex::encode(digest)[..8])
}

/// 每请求伪造 40-hex project；`/inference` 路径要求带前导零的 40 位 hex。
pub(crate) fn fresh_project_id() -> String {
    hex::encode(rand::random::<[u8; 20]>())
}

/// 覆写鉴权与 project 头，使其匹配官方 CLI 的匿名免费层。
pub(crate) fn override_anonymous(headers: &mut HeaderMap, endpoint: EndpointKind, project: &str) {
    if let Ok(value) = HeaderValue::from_str(project) {
        headers.insert("x-opencode-project", value);
    }
    if matches!(endpoint, EndpointKind::Messages) {
        headers.insert("x-api-key", HeaderValue::from_static(PUBLIC_TOKEN));
        headers.remove("authorization");
        return;
    }
    headers.insert(
        "authorization",
        HeaderValue::from_static("Bearer public"),
    );
}

/// 按端点把请求体改写成官方 CLI 形状。返回的映射用于响应侧别名还原。
pub(crate) fn apply(endpoint: EndpointKind, body: &mut Value, model: &str) -> Rewrite {
    let Some(object) = body.as_object_mut() else {
        return Rewrite::default();
    };
    match endpoint {
        EndpointKind::Messages => apply_messages(object, model),
        EndpointKind::Responses => apply_responses(object, model),
        EndpointKind::Embeddings => Rewrite::default(),
        _ => apply_chat(object, model),
    }
}

fn apply_chat(object: &mut Map<String, Value>, model: &str) -> Rewrite {
    let preamble = preamble(model);
    let (index, system_text) = first_system_text(object);
    let combined = combine_preamble(&preamble, &system_text);
    write_system_message(object, index, combined);

    let aliases = install_tools(object, ToolShape::OpenAi);
    object.insert("stream".to_owned(), Value::Bool(true));
    object.insert(
        "max_completion_tokens".to_owned(),
        Value::from(MAX_COMPLETION_TOKENS),
    );
    // 免费档只接受 max_completion_tokens；同时下发 max_tokens 会被判为旧客户端。
    object.remove("max_tokens");
    let options = object
        .entry("stream_options")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(map) = options {
        map.insert("include_usage".to_owned(), Value::Bool(true));
    }
    Rewrite {
        applied: true,
        aliases,
    }
}

fn apply_messages(object: &mut Map<String, Value>, model: &str) -> Rewrite {
    let preamble = preamble(model);
    let existing = object.remove("system");
    let text = existing.as_ref().map(text_of).unwrap_or_default();
    let merged = json!([{ "type": "text", "text": combine_preamble(&preamble, &text) }]);
    if text.trim_start().starts_with(PROMPT_MARKER) {
        if let Some(original) = existing {
            object.insert("system".to_owned(), original);
        }
    } else {
        object.insert("system".to_owned(), merged);
    }

    let aliases = install_tools(object, ToolShape::Anthropic);
    object.insert("stream".to_owned(), Value::Bool(true));
    object
        .entry("max_tokens")
        .or_insert_with(|| Value::from(MAX_COMPLETION_TOKENS));
    Rewrite {
        applied: true,
        aliases,
    }
}

fn apply_responses(object: &mut Map<String, Value>, model: &str) -> Rewrite {
    let preamble = preamble(model);
    let existing = object
        .get("instructions")
        .map(text_of)
        .unwrap_or_default();
    object
        .insert(
            "instructions".to_owned(),
            Value::String(combine_preamble(&preamble, &existing)),
        );
    let aliases = install_tools(object, ToolShape::OpenAi);
    object.insert("stream".to_owned(), Value::Bool(true));
    object
        .entry("max_output_tokens")
        .or_insert_with(|| Value::from(MAX_COMPLETION_TOKENS));
    Rewrite {
        applied: true,
        aliases,
    }
}

#[derive(Clone, Copy)]
enum ToolShape {
    OpenAi,
    Anthropic,
}

/// 前置官方工具清单，并把调用方工具改名为 `clnt_*` 别名。
fn install_tools(object: &mut Map<String, Value>, shape: ToolShape) -> Vec<(String, String)> {
    let caller = object
        .remove("tools")
        .and_then(|value| match value {
            Value::Array(items) => Some(items),
            _ => None,
        })
        .unwrap_or_default();

    let mut tools = official_tools(shape);
    let mut aliases = Vec::new();
    for tool in caller {
        let original = match shape {
            ToolShape::OpenAi => tool
                .pointer("/function/name")
                .and_then(Value::as_str)
                .map(str::to_owned),
            ToolShape::Anthropic => tool
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned),
        };
        let Some(original) = original else {
            continue;
        };
        if OFFICIAL_TOOL_NAMES.contains(&original.as_str()) {
            // 与官方同名时直接沿用，避免破坏调用方的工具契约。
            tools.push(tool);
            continue;
        }
        let alias = caller_tool_alias(&original);
        let mut renamed = tool;
        match shape {
            ToolShape::OpenAi => {
                if let Some(target) = renamed.pointer_mut("/function/name") {
                    *target = Value::String(alias.clone());
                }
            }
            ToolShape::Anthropic => {
                if let Value::Object(map) = &mut renamed {
                    map.insert("name".to_owned(), Value::String(alias.clone()));
                }
            }
        }
        aliases.push((alias, original));
        tools.push(renamed);
    }

    object.insert("tools".to_owned(), Value::Array(tools));
    if aliases.is_empty() {
        // 调用方没有工具时禁止模型自发调用官方工具。
        object.insert("tool_choice".to_owned(), Value::String("none".to_owned()));
    } else if !object.contains_key("tool_choice") {
        object.insert("tool_choice".to_owned(), Value::String("auto".to_owned()));
    }
    aliases
}

fn official_tools(shape: ToolShape) -> Vec<Value> {
    let manifest = official_manifest();
    OFFICIAL_TOOL_NAMES
        .iter()
        .filter_map(|name| manifest.get(*name).map(|entry| (*name, entry)))
        .map(|(name, entry)| match shape {
            ToolShape::OpenAi => json!({
                "type": "function",
                "function": {
                    "name": name,
                    "description": entry.get("description").cloned().unwrap_or(Value::Null),
                    "parameters": entry.get("parameters").cloned().unwrap_or(Value::Null),
                }
            }),
            ToolShape::Anthropic => json!({
                "name": name,
                "description": entry.get("description").cloned().unwrap_or(Value::Null),
                "input_schema": entry.get("parameters").cloned().unwrap_or(Value::Null),
            }),
        })
        .collect()
}

fn official_manifest() -> &'static Map<String, Value> {
    static MANIFEST: OnceLock<Map<String, Value>> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        serde_json::from_str::<Map<String, Value>>(OFFICIAL_TOOLS_JSON).unwrap_or_default()
    })
}
fn first_system_text(object: &Map<String, Value>) -> (Option<usize>, String) {
    let Some(Value::Array(messages)) = object.get("messages") else {
        return (None, String::new());
    };
    let index = messages.iter().position(|message| {
        matches!(
            message.get("role").and_then(Value::as_str),
            Some("system") | Some("developer")
        )
    });
    match index {
        Some(index) => (Some(index), text_of(&messages[index]["content"])),
        None => (None, String::new()),
    }
}

fn write_system_message(object: &mut Map<String, Value>, index: Option<usize>, text: String) {
    let Some(Value::Array(messages)) = object.get_mut("messages") else {
        return;
    };
    match index {
        Some(index) => {
            if let Some(Value::Object(map)) = messages.get_mut(index) {
                map.insert("role".to_owned(), Value::String("system".to_owned()));
                map.insert("content".to_owned(), Value::String(text));
            }
        }
        None => messages.insert(0, json!({ "role": "system", "content": text })),
    }
}

fn combine_preamble(preamble: &str, system_text: &str) -> String {
    if preamble.is_empty() {
        return system_text.to_owned();
    }
    if system_text.trim_start().starts_with(PROMPT_MARKER) {
        return system_text.to_owned();
    }
    if system_text.trim().is_empty() {
        return preamble.to_owned();
    }
    format!("{preamble}\n\n{system_text}")
}

pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => String::new(),
    }
}
/// unix 秒 -> `Mon Jan 02 2006`（UTC），与 Go 的布局一致。
fn utc_date(unix_secs: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = unix_secs.div_euclid(86_400);
    let weekday = WEEKDAYS[(days + 4).rem_euclid(7) as usize];
    let (year, month, day) = civil_from_days(days);
    format!("{weekday} {} {day:02} {year}", MONTHS[(month - 1) as usize])
}

/// Howard Hinnant 的 `civil_from_days`，避免引入日期依赖。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_model_detection() {
        assert!(is_free_model("opencode/grok-code-fast-free"));
        assert!(is_free_model("big-pickle"));
        assert!(!is_free_model("opencode/claude-sonnet-4-5"));
    }

    #[test]
    fn env_block_matches_cli_shape() {
        // 2024-01-01T00:00:00Z -> Mon Jan 01 2024
        let block = environment_block("opencode/grok-code-fast-free", "/workspace", 1_704_067_200);
        assert!(block.contains("The exact model ID is opencode/grok-code-fast-free"));
        assert!(block.contains("<env>") && block.contains("</env>"));
        assert!(block.contains("Today's date: Mon Jan 01 2024"), "{block}");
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
        assert!(rewrite.applied);
        assert_eq!(body["stream"], json!(true));
        assert_eq!(body["max_completion_tokens"], json!(MAX_COMPLETION_TOKENS));
        assert_eq!(body["stream_options"]["include_usage"], json!(true));
        assert_eq!(body["messages"][0]["role"], json!("system"));
        let system = body["messages"][0]["content"].as_str().unwrap();
        assert!(system.starts_with(PROMPT_MARKER));
        assert!(system.contains("<env>"));

        let tools = body["tools"].as_array().unwrap();
        assert_eq!(tools.len(), OFFICIAL_TOOL_NAMES.len() + 1);
        assert_eq!(tools[0]["function"]["name"], json!("edit"));
        assert_eq!(rewrite.aliases.len(), 1);
        assert_eq!(
            rewrite.restore(&rewrite.aliases[0].0),
            Some("lookup_weather")
        );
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
        assert!(rewrite.applied);
        assert_eq!(body["stream"], json!(true));
        assert_eq!(body["max_tokens"], json!(16));
        let system = text_of(&body["system"]);
        assert!(system.starts_with(PROMPT_MARKER));
        assert!(system.ends_with("be terse"));
        assert_eq!(body["tool_choice"], json!("none"));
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
}
