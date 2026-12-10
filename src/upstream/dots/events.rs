//! 仅根据关联线程的真实事件终结；EOF、模型改道及未知工具绝不伪造成功。
use super::{errors::rpc_error, failure};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayResponse, CanonicalToolCall, TokenUsage},
    protocol::model_declaration::ModelDeclaration,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};

pub(super) enum Delta {
    Text(String),
    Summary {
        item_id: String,
        index: usize,
        text: String,
    },
    Tool(CanonicalToolCall),
}

pub(super) struct PendingCall {
    pub request_id: String,
    pub call_id: String,
}

pub(super) struct Events {
    pub thread: String,
    pub turn: String,
    pub model: String,
    pub aliases: HashMap<String, String>,
    pub answered: HashSet<String>,
    pub calls: Vec<PendingCall>,
    pub response: CanonicalRelayResponse,
    items: HashMap<String, String>,
    order: Vec<String>,
    retired_items: HashSet<String>,
    retired_turns: HashSet<String>,
    summary_items: HashSet<String>,
    resumed: bool,
    pub summary_enabled: bool,
    pub updates: VecDeque<Delta>,
    used_tools: bool,
    events: usize,
    pub complete: bool,
}

impl Events {
    pub(super) fn new(
        thread: String,
        turn: String,
        model: &str,
        aliases: HashMap<String, String>,
        prewarm: &Value,
    ) -> Result<Self, GatewayError> {
        check_model(prewarm.get("model"), model)?;
        let declaration = ModelDeclaration::from_body(prewarm);
        Ok(Self {
            thread,
            turn,
            model: model.into(),
            aliases,
            answered: HashSet::new(),
            calls: Vec::new(),
            items: HashMap::new(),
            order: Vec::new(),
            retired_items: HashSet::new(),
            retired_turns: HashSet::new(),
            summary_items: HashSet::new(),
            resumed: false,
            summary_enabled: false,
            updates: VecDeque::new(),
            used_tools: false,
            events: 0,
            complete: false,
            response: CanonicalRelayResponse {
                bedrock_turn: None,
                vertex_turn: None,
                model_declaration: declaration,
                model: model.into(),
                text: String::new(),
                sources: Vec::new(),
                usage: None,
                tool_calls: Vec::new(),
                upstream_status: Some(200),
                finish_reason: None,
            },
        })
    }

    pub(super) fn next_segment(&mut self) {
        self.calls.clear();
        self.discard_response_body();
        self.response.usage = None;
        self.response.finish_reason = None;
    }

    pub(super) fn discard_response_body(&mut self) {
        // The parked head only needs replay identities and hashes, not its text.
        self.retired_items.extend(std::mem::take(&mut self.order));
        self.retired_items
            .extend(std::mem::take(&mut self.summary_items));
        self.items = HashMap::new();
        self.response.text = String::new();
        self.response.tool_calls = Vec::new();
        self.updates = VecDeque::new();
    }

    pub(super) fn begin_turn(&mut self, turn: String, summary: bool) -> Result<(), GatewayError> {
        if turn == self.turn || self.retired_turns.contains(&turn) {
            return Err(failure("dots_event_identity", "Dots 未返回新的回合标识。"));
        }
        self.next_segment();
        self.retired_turns
            .insert(std::mem::replace(&mut self.turn, turn));
        self.complete = false;
        self.used_tools = false;
        self.answered.clear();
        self.summary_enabled = summary;
        self.resumed = true;
        self.events = 0;
        Ok(())
    }

    pub(super) fn accept(&mut self, value: Value) -> Result<(), GatewayError> {
        self.events += 1;
        if self.events > 65_536 {
            return Err(failure("dots_event_limit", "Dots 事件数量超限。"));
        }
        if let Some(error) = value.get("error").filter(|v| !v.is_null()) {
            return Err(rpc_error(error));
        }
        if let Some(request) = value.pointer("/result/serverRequest") {
            return self.tool(request);
        }
        let Some(notifications) = value
            .pointer("/result/notification")
            .and_then(Value::as_object)
        else {
            return Ok(());
        };
        for (kind, notification) in notifications {
            let params = notification
                .get("params")
                .ok_or_else(|| failure("dots_event_invalid", "Dots 通知缺少 params。"))?;
            if !self.correlate(params)? {
                continue;
            }
            match kind.as_str() {
                "error" if params.get("willRetry").and_then(Value::as_bool) == Some(true) => {}
                "error" => return Err(rpc_error(params.get("error").unwrap_or(params))),
                "modelRerouted" => check_model(params.get("toModel"), &self.model)?,
                "configurationUpdate" => check_model(params.get("model"), &self.model)?,
                "rawResponseItemCompleted" => check_model(
                    params.pointer("/item/configurationUpdate/model"),
                    &self.model,
                )?,
                "itemAgentMessageDelta" => {
                    let id = bounded_string(params.get("itemId"))?;
                    if self.retired_items.contains(id) {
                        continue;
                    }
                    let delta = params
                        .get("delta")
                        .and_then(Value::as_str)
                        .ok_or_else(|| failure("dots_event_invalid", "Dots 文本增量无效。"))?;
                    if !self.items.contains_key(id) {
                        self.check_item_capacity()?;
                        if !self.order.is_empty() {
                            self.updates.push_back(Delta::Text("\n".into()));
                        }
                        self.order.push(id.into());
                    } else if self.order.last().map(String::as_str) != Some(id) {
                        return Err(failure(
                            "dots_text_interleaved",
                            "Dots 正文条目交错，无法无损投影。",
                        ));
                    }
                    self.items.entry(id.into()).or_default().push_str(delta);
                    self.updates.push_back(Delta::Text(delta.into()));
                }
                "itemReasoningSummaryPartAdded" => {
                    if self.summary_enabled {
                        let id = bounded_string(params.get("itemId"))?;
                        if self.retired_items.contains(id) {
                            continue;
                        }
                        if !self.summary_items.contains(id) {
                            self.check_item_capacity()?;
                        }
                        let index = summary_index(params)?;
                        self.summary_items.insert(id.into());
                        self.updates.push_back(Delta::Summary {
                            item_id: id.into(),
                            index,
                            text: String::new(),
                        });
                    }
                }
                "itemReasoningSummaryTextDelta" if self.summary_enabled => {
                    let id = bounded_string(params.get("itemId"))?;
                    if self.retired_items.contains(id) {
                        continue;
                    }
                    let index = summary_index(params)?;
                    let text = params
                        .get("delta")
                        .and_then(Value::as_str)
                        .ok_or_else(|| failure("dots_summary_invalid", "Dots 摘要增量无效。"))?;
                    if !self.summary_items.contains(id) {
                        self.check_item_capacity()?;
                    }
                    self.summary_items.insert(id.into());
                    self.updates.push_back(Delta::Summary {
                        item_id: id.into(),
                        index,
                        text: text.into(),
                    });
                }
                // Raw reasoning is not a summary and must never cross the public boundary.
                "itemReasoningTextDelta" => {}
                "itemStarted" | "itemCompleted" => {
                    validate_item(params.get("item"))?;
                    if kind == "itemStarted" {
                        continue;
                    }
                    if let Some(message) = params.pointer("/item/agentMessage") {
                        let id = bounded_string(message.get("id"))?;
                        if self.retired_items.contains(id) {
                            continue;
                        }
                        let text = message
                            .get("text")
                            .and_then(Value::as_str)
                            .ok_or_else(|| failure("dots_event_invalid", "Dots 完成文本无效。"))?;
                        if let Some(prior) = self.items.get(id) {
                            if prior != text {
                                return Err(failure(
                                    "dots_text_mismatch",
                                    "Dots 文本增量与完成条目不一致。",
                                ));
                            }
                        } else {
                            self.check_item_capacity()?;
                            if !self.order.is_empty() {
                                self.updates.push_back(Delta::Text("\n".into()));
                            }
                            self.order.push(id.into());
                            self.items.insert(id.into(), text.into());
                            self.updates.push_back(Delta::Text(text.into()));
                        }
                    }
                }
                "threadTokenUsageUpdated" => {
                    // A thread-level replay without a turn identity cannot prove this resumed turn's usage.
                    if !self.resumed
                        || params.get("turnId").and_then(Value::as_str) == Some(self.turn.as_str())
                    {
                        if let Some(usage) = params.pointer("/tokenUsage/last").and_then(read_usage)
                        {
                            self.response.usage = Some(usage);
                        }
                    }
                }
                "turnCompleted" => {
                    let turn = params
                        .get("turn")
                        .ok_or_else(|| failure("dots_terminal_invalid", "Dots 终态无效。"))?;
                    if let Some(error) = turn.get("error").filter(|v| !v.is_null()) {
                        return Err(rpc_error(error));
                    }
                    if turn.get("id").and_then(Value::as_str) != Some(self.turn.as_str())
                        || !matches!(
                            turn.get("status").and_then(Value::as_str),
                            Some("TURN_STATUS_COMPLETED" | "completed")
                        )
                        || !self.calls.is_empty()
                    {
                        return Err(failure(
                            "dots_turn_failed",
                            "Dots turn 未成功完成或工具状态冲突。",
                        ));
                    }
                    self.complete = true;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn check_item_capacity(&self) -> Result<(), GatewayError> {
        if self.retired_items.len() + self.items.len() + self.summary_items.len() >= 4096 {
            return Err(failure("dots_item_limit", "Dots 线程累计条目数量超限。"));
        }
        Ok(())
    }

    fn correlate(&self, params: &Value) -> Result<bool, GatewayError> {
        if params
            .get("threadId")
            .is_some_and(|value| value.as_str() != Some(self.thread.as_str()))
        {
            return Err(failure(
                "dots_event_identity",
                "Dots 返回了其他线程的事件。",
            ));
        }
        if let Some(turn) = params.get("turnId").or_else(|| params.pointer("/turn/id")) {
            if turn.as_str() != Some(self.turn.as_str()) {
                if turn
                    .as_str()
                    .is_some_and(|id| self.retired_turns.contains(id))
                {
                    return Ok(false);
                }
                return Err(failure(
                    "dots_event_identity",
                    "Dots 返回了未知回合的事件。",
                ));
            }
        }
        Ok(true)
    }

    fn tool(&mut self, request: &Value) -> Result<(), GatewayError> {
        let tool = request.get("itemToolCall").ok_or_else(|| {
            failure(
                "dots_unsupported_server_request",
                "Dots 请求了未开放的云端工具或审批。",
            )
        })?;
        let params = tool
            .get("params")
            .ok_or_else(|| failure("dots_tool_invalid", "Dots 工具参数无效。"))?;
        if !self.correlate(params)? {
            return Ok(());
        }
        if params
            .get("namespace")
            .is_some_and(|namespace| namespace.as_str() != Some(""))
        {
            return Err(failure(
                "dots_tool_namespace",
                "Dots 返回了未声明命名空间的工具。",
            ));
        }
        let request_id = request_id(tool.get("id"))?;
        if self.answered.contains(&request_id)
            || self.calls.iter().any(|call| call.request_id == request_id)
        {
            return Ok(());
        }
        if self.calls.len() >= 64 {
            return Err(failure("dots_tool_limit", "Dots 单批工具数量超限。"));
        }
        let alias = bounded_string(params.get("tool"))?;
        let name = self
            .aliases
            .get(alias)
            .ok_or_else(|| failure("dots_tool_unknown", "Dots 返回了未声明的工具。"))?;
        let arguments = match params.get("arguments") {
            Some(Value::String(text)) => serde_json::from_str::<Value>(text).ok(),
            Some(value) => Some(value.clone()),
            None => None,
        }
        .filter(Value::is_object)
        .ok_or_else(|| {
            failure(
                "dots_tool_invalid",
                "Dots 工具 arguments 必须是 JSON 对象。",
            )
        })?;
        let arguments = arguments.to_string();
        if arguments.len() > 256 * 1024 {
            return Err(failure("dots_tool_limit", "Dots 工具参数超限。"));
        }
        let call_id = format!("call_dots_{}", uuid::Uuid::new_v4().simple());
        self.response.tool_calls.push(CanonicalToolCall {
            id: Some(call_id.clone()),
            call_type: "function".into(),
            name: Some(name.clone()),
            arguments: Some(arguments),
            raw: HashMap::new(),
        });
        self.updates.push_back(Delta::Tool(
            self.response
                .tool_calls
                .last()
                .expect("inserted call")
                .clone(),
        ));
        self.calls.push(PendingCall {
            request_id,
            call_id,
        });
        self.used_tools = true;
        Ok(())
    }

    pub(super) fn answer(&mut self) -> CanonicalRelayResponse {
        self.response.text = self
            .order
            .iter()
            .filter_map(|id| self.items.get(id))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        self.response.finish_reason =
            Some(if self.complete { "stop" } else { "tool_calls" }.into());
        let mut response = self.response.clone();
        // Only `last` is established by the reference protocol. Its scope across
        // resumed tools is unverified, so never present it as whole-turn usage.
        response.usage = if !self.complete || self.used_tools {
            None
        } else {
            self.response.usage.clone()
        };
        response
    }
}

pub(super) fn check_model(value: Option<&Value>, expected: &str) -> Result<(), GatewayError> {
    if let Some(value) = value.filter(|v| !v.is_null()) {
        if value.as_str() != Some(expected) {
            return Err(failure(
                "dots_model_mismatch",
                "Dots 上游模型声明与请求不一致。",
            ));
        }
    }
    Ok(())
}

fn bounded_string(value: Option<&Value>) -> Result<&str, GatewayError> {
    value
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty() && v.len() <= 256)
        .ok_or_else(|| failure("dots_event_invalid", "Dots 事件标识无效。"))
}

fn request_id(value: Option<&Value>) -> Result<String, GatewayError> {
    let value = value.ok_or_else(|| failure("dots_tool_invalid", "Dots 工具请求缺少 id。"))?;
    if let Some(integer) = value.get("integer").and_then(Value::as_i64) {
        return Ok(integer.to_string());
    }
    bounded_string(value.get("string").or(Some(value))).map(str::to_string)
}

fn read_usage(value: &Value) -> Option<TokenUsage> {
    let number = |name| {
        value
            .get(name)?
            .as_u64()
            .or_else(|| value.get(name)?.as_str()?.parse().ok())
    };
    let prompt_tokens = number("inputTokens")?;
    let completion_tokens = number("outputTokens")?;
    Some(TokenUsage {
        prompt_tokens,
        completion_tokens,
        total_tokens: number("totalTokens")
            .or_else(|| prompt_tokens.checked_add(completion_tokens))?,
        cache_creation_input_tokens: number("cacheWriteInputTokens"),
        cache_read_input_tokens: number("cachedInputTokens"),
    })
}

fn summary_index(params: &Value) -> Result<usize, GatewayError> {
    match params.get("summaryIndex") {
        None => Ok(0),
        Some(value) => value
            .as_u64()
            .filter(|index| *index < 64)
            .map(|index| index as usize)
            .ok_or_else(|| failure("dots_summary_invalid", "Dots 摘要索引无效。")),
    }
}

fn validate_item(value: Option<&Value>) -> Result<(), GatewayError> {
    let item = value
        .and_then(Value::as_object)
        .ok_or_else(|| failure("dots_item_invalid", "Dots 条目无效。"))?;
    if item.len() != 1
        || item
            .keys()
            .any(|key| !matches!(key.as_str(), "agentMessage" | "reasoning" | "userMessage"))
    {
        return Err(failure(
            "dots_item_unsupported",
            "Dots 返回了本渠道未开放的云端工具或媒体条目。",
        ));
    }
    Ok(())
}
