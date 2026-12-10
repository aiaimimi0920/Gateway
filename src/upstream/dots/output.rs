//! Dots 的原生协议投影；仅接收已验证的可公开文本、摘要和工具调用。
use super::{events::Delta, failure};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{
            CanonicalRelayRequest, CanonicalRelayResponse, CanonicalToolCall, EndpointKind,
        },
        sse_parse::format_sse_event,
    },
};
use bytes::Bytes;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_ITEMS: usize = 4096;
const MAX_FRAMES: usize = 65_536;

enum Item {
    Message {
        id: String,
        text: String,
    },
    Summary {
        id: String,
        parts: Vec<(usize, String)>,
    },
    Tool {
        id: String,
        call: CanonicalToolCall,
    },
}

impl Item {
    fn id(&self) -> &str {
        match self {
            Self::Message { id, .. } | Self::Summary { id, .. } | Self::Tool { id, .. } => id,
        }
    }

    fn value(&self, status: &str) -> Value {
        match self {
            Self::Message { id, text } => json!({
                "id":id,"type":"message","role":"assistant","status":status,
                "content":[{"type":"output_text","text":text,"annotations":[]}]
            }),
            Self::Summary { id, parts } => json!({
                "id":id,"type":"reasoning","status":status,
                "summary":parts.iter().map(|(_, text)| json!({"type":"summary_text","text":text})).collect::<Vec<_>>()
            }),
            Self::Tool { id, call } => json!({
                "id":id,"type":"function_call","status":status,
                "call_id":call.id,"name":call.name,"arguments":call.arguments
            }),
        }
    }
}

pub(super) struct Projection {
    id: String,
    model: String,
    created: i64,
    responses: bool,
    include_usage: bool,
    output: Vec<Item>,
    message_index: Option<usize>,
    summaries: HashMap<String, usize>,
    summary_text: String,
    tool_count: usize,
    sequence: u64,
    frames: VecDeque<Bytes>,
    frame_bytes: usize,
    data_bytes: usize,
    completed: bool,
    failed: bool,
}

impl Projection {
    pub(super) fn new(request: &CanonicalRelayRequest, id: String, model: String) -> Self {
        let data_bytes = escaped_size(&id).saturating_add(escaped_size(&model));
        let mut this = Self {
            id,
            model,
            created: time::OffsetDateTime::now_utc().unix_timestamp(),
            responses: request.endpoint_kind == EndpointKind::Responses,
            include_usage: request
                .raw_body
                .pointer("/stream_options/include_usage")
                .and_then(Value::as_bool)
                == Some(true),
            output: Vec::new(),
            message_index: None,
            summaries: HashMap::new(),
            summary_text: String::new(),
            tool_count: 0,
            sequence: 0,
            frames: VecDeque::new(),
            frame_bytes: 0,
            data_bytes,
            completed: false,
            failed: data_bytes > MAX_BYTES / 4,
        };
        if !this.failed {
            let result = if this.responses {
                let response = this.response_value("in_progress", Value::Null);
                this.emit(
                    Some("response.created"),
                    json!({"response":response.clone()}),
                )
                .and_then(|_| this.emit(Some("response.in_progress"), json!({"response":response})))
            } else {
                this.chat(json!({"role":"assistant"}), Value::Null)
            };
            this.failed = result.is_err();
        }
        this
    }

    pub(super) fn observe(&mut self, delta: Delta) -> Result<(), GatewayError> {
        self.active()?;
        match delta {
            Delta::Text(text) => self.text(text),
            Delta::Summary {
                item_id,
                index,
                text,
            } => self.summary(item_id, index, text),
            Delta::Tool(call) => self.tool(call),
        }
    }

    pub(super) fn take_frame(&mut self) -> Option<Bytes> {
        let frame = self.frames.pop_front()?;
        self.frame_bytes -= frame.len();
        Some(frame)
    }

    pub(super) fn has_frames(&self) -> bool {
        !self.frames.is_empty()
    }

    pub(super) fn complete(
        &mut self,
        answer: &CanonicalRelayResponse,
    ) -> Result<Value, GatewayError> {
        self.active()?;
        let observed_tools = self.output.iter().filter_map(|item| match item {
            Item::Tool { call, .. } => Some(call),
            _ => None,
        });
        if answer.text != self.message_text()
            || !observed_tools.eq(answer.tool_calls.iter())
            || answer.finish_reason.is_none()
        {
            return Err(failure(
                "dots_output_mismatch",
                "Dots 完成内容与已发送增量不一致。",
            ));
        }
        let usage = usage_value(answer, self.responses);
        let response = if self.responses {
            self.response_value("completed", usage)
        } else {
            let mut message = json!({"role":"assistant","content":self.message_text()});
            if !self.summary_text.is_empty() {
                message["reasoning_summary"] = json!(self.summary_text);
            }
            if !answer.tool_calls.is_empty() {
                message["tool_calls"] =
                    Value::Array(answer.tool_calls.iter().map(chat_tool).collect());
                if self.message_text().is_empty() {
                    message["content"] = Value::Null;
                }
            }
            json!({"id":self.id,"object":"chat.completion","created":self.created,"model":self.model,
                "choices":[{"index":0,"message":message,"finish_reason":answer.finish_reason}],"usage":usage})
        };
        if response.to_string().len() > MAX_BYTES {
            return Err(failure("dots_output_limit", "Dots 输出大小超限。"));
        }
        if self.responses {
            for index in 0..self.output.len() {
                self.finish_item(index)?;
            }
            self.emit(
                Some("response.completed"),
                json!({"response":response.clone()}),
            )?;
        } else {
            self.chat(json!({}), json!(answer.finish_reason))?;
            if self.include_usage {
                let mut chunk = self.chat_value(json!({}), Value::Null);
                chunk["choices"] = json!([]);
                chunk["usage"] = usage_value(answer, false);
                self.emit(None, chunk)?;
            }
            self.enqueue(format_sse_event(None, "[DONE]"))?;
        }
        self.completed = true;
        Ok(response)
    }

    fn active(&self) -> Result<(), GatewayError> {
        if self.failed {
            return Err(failure("dots_output_limit", "Dots 输出大小超限。"));
        }
        if self.completed {
            return Err(failure("dots_output_completed", "Dots 输出已完成。"));
        }
        Ok(())
    }

    fn reserve(&mut self, amount: usize) -> Result<(), GatewayError> {
        if amount > MAX_BYTES.saturating_sub(self.data_bytes) {
            self.failed = true;
            return Err(failure("dots_output_limit", "Dots 输出大小超限。"));
        }
        self.data_bytes += amount;
        Ok(())
    }

    fn add_item(&mut self, item: Item) -> Result<usize, GatewayError> {
        if self.output.len() >= MAX_ITEMS {
            return Err(failure("dots_output_limit", "Dots 输出条目数量超限。"));
        }
        self.reserve(512 + escaped_size(item.id()))?;
        let index = self.output.len();
        let mut value = item.value("in_progress");
        match &item {
            Item::Message { .. } => value["content"] = json!([]),
            Item::Tool { .. } => value["arguments"] = json!(""),
            Item::Summary { .. } => {}
        }
        self.output.push(item);
        if self.responses {
            self.emit(
                Some("response.output_item.added"),
                json!({"output_index":index,"item":value}),
            )?;
        }
        Ok(index)
    }

    fn text(&mut self, text: String) -> Result<(), GatewayError> {
        if text.is_empty() {
            return Ok(());
        }
        self.reserve(escaped_size(&text))?;
        let index = match self.message_index {
            Some(index) => index,
            None => {
                let index = self.add_item(Item::Message {
                    id: format!("msg_{}", self.id),
                    text: String::new(),
                })?;
                self.message_index = Some(index);
                if self.responses {
                    self.emit(Some("response.content_part.added"), json!({
                        "output_index":index,"item_id":self.output[index].id(),"content_index":0,
                        "part":{"type":"output_text","text":"","annotations":[]}
                    }))?;
                }
                index
            }
        };
        if let Item::Message { text: target, .. } = &mut self.output[index] {
            target.push_str(&text);
        }
        if self.responses {
            self.emit(Some("response.output_text.delta"), json!({
                "output_index":index,"item_id":self.output[index].id(),"content_index":0,"delta":text
            }))
        } else {
            self.chat(json!({"content":text}), Value::Null)
        }
    }

    fn summary(
        &mut self,
        item_id: String,
        part_index: usize,
        text: String,
    ) -> Result<(), GatewayError> {
        if part_index >= 64 {
            return Err(failure("dots_summary_index", "Dots 摘要索引超限。"));
        }
        self.reserve(escaped_size(&text).saturating_mul(2))?;
        let index = match self.summaries.get(&item_id) {
            Some(index) => *index,
            None => {
                self.reserve(item_id.len())?;
                let index = self.add_item(Item::Summary {
                    id: format!("rs_{}_{}", self.id, self.output.len()),
                    parts: Vec::new(),
                })?;
                self.summaries.insert(item_id, index);
                index
            }
        };
        let Item::Summary { parts, .. } = &mut self.output[index] else {
            unreachable!()
        };
        // ASB 的显式索引可乱序到达；公开索引按首次出现固定，不补造缺失摘要。
        let public_index = parts
            .iter()
            .position(|(native, _)| *native == part_index)
            .unwrap_or(parts.len());
        let added = public_index == parts.len();
        if added {
            parts.push((part_index, String::new()));
        }
        parts[public_index].1.push_str(&text);
        self.summary_text.push_str(&text);
        if self.responses {
            if added {
                self.reserve(64)?;
                self.emit(Some("response.reasoning_summary_part.added"), json!({
                    "output_index":index,"item_id":self.output[index].id(),"summary_index":public_index,
                    "part":{"type":"summary_text","text":""}
                }))?;
            }
            self.emit(Some("response.reasoning_summary_text.delta"), json!({
                "output_index":index,"item_id":self.output[index].id(),"summary_index":public_index,"delta":text
            }))
        } else {
            self.chat(json!({"reasoning_summary":text}), Value::Null)
        }
    }

    fn tool(&mut self, call: CanonicalToolCall) -> Result<(), GatewayError> {
        let (Some(call_id), Some(name), Some(arguments)) = (&call.id, &call.name, &call.arguments)
        else {
            return Err(failure("dots_output_tool", "Dots 工具调用缺少必要字段。"));
        };
        if self
            .output
            .iter()
            .any(|item| matches!(item, Item::Tool { call: prior, .. } if prior.id == call.id))
        {
            return Err(failure("dots_output_tool", "Dots 工具调用标识重复。"));
        }
        self.reserve(
            escaped_size(call_id)
                .saturating_add(escaped_size(name))
                .saturating_add(escaped_size(arguments)),
        )?;
        let arguments = arguments.clone();
        let mut chat_call = chat_tool(&call);
        chat_call["index"] = json!(self.tool_count);
        let index = self.add_item(Item::Tool {
            id: format!("fc_{}_{}", self.id, self.output.len()),
            call,
        })?;
        self.tool_count += 1;
        if self.responses {
            self.emit(
                Some("response.function_call_arguments.delta"),
                json!({
                    "output_index":index,"item_id":self.output[index].id(),"delta":arguments
                }),
            )
        } else {
            self.chat(json!({"tool_calls":[chat_call]}), Value::Null)
        }
    }

    fn message_text(&self) -> &str {
        match self.message_index.map(|index| &self.output[index]) {
            Some(Item::Message { text, .. }) => text,
            _ => "",
        }
    }

    fn response_value(&self, status: &str, usage: Value) -> Value {
        json!({"id":self.id,"object":"response","created_at":self.created,"model":self.model,
            "status":status,"error":null,"incomplete_details":null,
            "output":self.output.iter().map(|item| item.value(status)).collect::<Vec<_>>(),"usage":usage})
    }

    fn finish_item(&mut self, index: usize) -> Result<(), GatewayError> {
        let item = self.output[index].value("completed");
        let item_id = self.output[index].id().to_owned();
        let mut events = Vec::new();
        match &self.output[index] {
            Item::Message { text, .. } => {
                events.push((
                    "response.output_text.done",
                    json!({"content_index":0,"text":text}),
                ));
                events.push((
                    "response.content_part.done",
                    json!({"content_index":0,"part":item["content"][0]}),
                ));
            }
            Item::Summary { parts, .. } => {
                for (summary_index, (_, text)) in parts.iter().enumerate() {
                    events.push((
                        "response.reasoning_summary_text.done",
                        json!({"summary_index":summary_index,"text":text}),
                    ));
                    events.push((
                        "response.reasoning_summary_part.done",
                        json!({
                            "summary_index":summary_index,"part":{"type":"summary_text","text":text}
                        }),
                    ));
                }
            }
            Item::Tool { call, .. } => {
                events.push((
                    "response.function_call_arguments.done",
                    json!({"arguments":call.arguments}),
                ));
            }
        }
        for (kind, mut payload) in events {
            payload["output_index"] = json!(index);
            payload["item_id"] = json!(item_id);
            self.emit(Some(kind), payload)?;
        }
        self.emit(
            Some("response.output_item.done"),
            json!({"output_index":index,"item":item}),
        )
    }

    fn chat_value(&self, delta: Value, finish_reason: Value) -> Value {
        let mut value = json!({"id":self.id,"object":"chat.completion.chunk","created":self.created,
            "model":self.model,"choices":[{"index":0,"delta":delta,"finish_reason":finish_reason}]});
        if self.include_usage {
            value["usage"] = Value::Null;
        }
        value
    }

    fn chat(&mut self, delta: Value, finish_reason: Value) -> Result<(), GatewayError> {
        self.emit(None, self.chat_value(delta, finish_reason))
    }

    fn emit(&mut self, event: Option<&str>, mut value: Value) -> Result<(), GatewayError> {
        if let Some(kind) = event {
            value["type"] = json!(kind);
            value["sequence_number"] = json!(self.sequence);
            self.sequence += 1;
        }
        self.enqueue(format_sse_event(event, &value.to_string()))
    }

    fn enqueue(&mut self, frame: String) -> Result<(), GatewayError> {
        if self.frames.len() >= MAX_FRAMES
            || frame.len() > MAX_BYTES.saturating_sub(self.frame_bytes)
        {
            self.failed = true;
            return Err(failure("dots_output_limit", "Dots 待发送帧队列超限。"));
        }
        self.frame_bytes += frame.len();
        self.frames.push_back(Bytes::from(frame));
        Ok(())
    }
}

fn escaped_size(value: &str) -> usize {
    value.bytes().fold(2usize, |size, byte| {
        size.saturating_add(match byte {
            b'"' | b'\\' => 2,
            0..=31 => 6,
            _ => 1,
        })
    })
}

fn chat_tool(call: &CanonicalToolCall) -> Value {
    json!({"id":call.id,"type":"function","function":{"name":call.name,"arguments":call.arguments}})
}

fn usage_value(answer: &CanonicalRelayResponse, responses: bool) -> Value {
    let Some(usage) = &answer.usage else {
        return Value::Null;
    };
    let mut value = if responses {
        json!({"input_tokens":usage.prompt_tokens,"output_tokens":usage.completion_tokens,"total_tokens":usage.total_tokens})
    } else {
        json!({"prompt_tokens":usage.prompt_tokens,"completion_tokens":usage.completion_tokens,"total_tokens":usage.total_tokens})
    };
    if let Some(cached) = usage.cache_read_input_tokens {
        value[if responses {
            "input_tokens_details"
        } else {
            "prompt_tokens_details"
        }] = json!({"cached_tokens":cached});
    }
    if let Some(created) = usage.cache_creation_input_tokens {
        value["cache_creation_input_tokens"] = json!(created);
    }
    value
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
