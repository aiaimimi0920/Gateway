//! 仅根据关联线程的真实事件终结；EOF、模型改道及未知工具绝不伪造成功。
use super::{
    errors::{check_envelope, rpc_error},
    failure,
};
use crate::{
    error::GatewayError,
    protocol::canonical::{CanonicalRelayResponse, CanonicalToolCall, TokenUsage},
    protocol::dots::ToolIdentity,
    protocol::model_declaration::ModelDeclaration,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};

mod lifecycle;
mod tools;
pub(super) use tools::RejectedTool;

pub(super) const MAX_TURNS: usize = 4096;

pub(super) enum Delta {
    Text(String),
    Summary {
        item_id: String,
        index: usize,
        text: String,
    },
    Tool(CanonicalToolCall),
    Search(super::search::ResultItem),
}

pub(super) struct PendingCall {
    pub request_id: String,
    pub call_id: String,
    pub alias: String,
    pub custom: bool,
}

pub(super) struct Events {
    pub thread: String,
    pub turn: String,
    pub model: String,
    pub aliases: HashMap<String, ToolIdentity>,
    pub desktop_bridge: bool,
    pub serial_tools: bool,
    pub required_tool: bool,
    pub answered: HashSet<String>,
    pub calls: Vec<PendingCall>,
    pub rejected_tool: Option<RejectedTool>,
    pub search_call: Option<super::search::Call>,
    pub search_attempts: usize,
    pub search_succeeded: bool,
    tool_rejections: usize,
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
    used_client_tool: bool,
    events: usize,
    pub complete: bool,
}

impl Events {
    pub(super) fn new(
        thread: String,
        turn: String,
        model: &str,
        aliases: HashMap<String, ToolIdentity>,
        prewarm: &Value,
    ) -> Result<Self, GatewayError> {
        check_model(prewarm.get("model"), model)?;
        let declaration = ModelDeclaration::from_body(prewarm);
        Ok(Self {
            thread,
            turn,
            model: model.into(),
            aliases,
            desktop_bridge: false,
            serial_tools: false,
            required_tool: false,
            answered: HashSet::new(),
            calls: Vec::new(),
            rejected_tool: None,
            search_call: None,
            search_attempts: 0,
            search_succeeded: false,
            tool_rejections: 0,
            items: HashMap::new(),
            order: Vec::new(),
            retired_items: HashSet::new(),
            retired_turns: HashSet::new(),
            summary_items: HashSet::new(),
            resumed: false,
            summary_enabled: false,
            updates: VecDeque::new(),
            used_tools: false,
            used_client_tool: false,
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

    pub(super) fn has_turn_capacity(&self) -> bool {
        self.retired_turns.len() < MAX_TURNS - 1
    }

    pub(super) fn begin_turn(&mut self, turn: String, summary: bool) -> Result<(), GatewayError> {
        assert!(
            self.has_turn_capacity(),
            "claim checks turn capacity before admission"
        );
        if turn == self.turn || self.retired_turns.contains(&turn) {
            return Err(failure("dots_event_identity", "Dots 未返回新的回合标识。"));
        }
        self.next_segment();
        self.retired_turns
            .insert(std::mem::replace(&mut self.turn, turn));
        self.complete = false;
        self.used_tools = false;
        self.used_client_tool = false;
        self.search_attempts = 0;
        self.search_succeeded = false;
        self.tool_rejections = 0;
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
        check_envelope(&value)?;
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
                "error" => return Err(rpc_error(params)),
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
                    lifecycle::validate_item(params.get("item"), &self.aliases)?;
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
                    if turn.get("id").and_then(Value::as_str) != Some(self.turn.as_str()) {
                        return Err(failure(
                            "dots_event_identity",
                            "Dots 终态缺少匹配的回合标识。",
                        ));
                    }
                    if turn.get("error").is_some_and(|v| !v.is_null()) {
                        return Err(rpc_error(turn));
                    }
                    if !matches!(
                        turn.get("status").and_then(Value::as_str),
                        Some("TURN_STATUS_COMPLETED" | "completed")
                    ) || !self.calls.is_empty()
                    {
                        return Err(failure(
                            "dots_turn_failed",
                            "Dots turn 未成功完成或工具状态冲突。",
                        ));
                    }
                    self.complete = true;
                    if self.required_tool && !(self.used_client_tool || self.search_succeeded) {
                        if self.search_attempts > 0 {
                            return Err(failure(
                                "dots_required_search_unavailable",
                                "Dots 请求要求使用工具，但搜索未返回可用证据；未自动重放。",
                            ));
                        }
                        return Err(failure(
                            "dots_required_tool_not_called",
                            "Dots 未满足请求要求的工具调用；未自动重放。",
                        ));
                    }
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
        let outer = params.get("turnId");
        let inner = params.pointer("/turn/id");
        if outer
            .zip(inner)
            .is_some_and(|(outer, inner)| outer != inner)
        {
            return Err(failure(
                "dots_event_identity",
                "Dots 事件包含互相矛盾的回合标识。",
            ));
        }
        if let Some(turn) = outer.or(inner) {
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
