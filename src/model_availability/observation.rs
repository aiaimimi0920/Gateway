//! Observe only final public output. Do not retain response data or count reasoning/tool arguments.
use super::{now, storage};
use crate::{
    error::{ErrorKind, GatewayError},
    pipeline::PipelineContext,
    protocol::canonical::EndpointKind,
    state::AppState,
};
use serde::{de::IgnoredAny, Deserialize};
use serde_json::Value;
use std::{
    borrow::Cow,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
};

#[derive(Default, Clone, Debug)]
pub(crate) struct Evidence(Arc<AtomicU8>);

const TOOL: u8 = 1;
const TEXT: u8 = 2;
const COMPLETE: u8 = 4;
const FALLBACK: u8 = 8;

fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn is_tool_type(kind: &str) -> bool {
    matches!(
        kind,
        "function_call"
            | "tool_use"
            | "server_tool_use"
            | "custom_tool_call"
            | "input_json_delta"
            | "mcp_call"
            | "web_search_call"
            | "computer_call"
            | "local_shell_call"
            | "shell_call"
            | "apply_patch_call"
            | "code_interpreter_call"
            | "file_search_call"
    )
}

fn part(v: &Value) -> u8 {
    match v["type"].as_str() {
        Some("output_text" | "text" | "text_delta") if nonempty(&v["text"]) => TEXT,
        Some(kind) if is_tool_type(kind) => TOOL,
        Some("message") => content(&v["content"]),
        _ => 0,
    }
}

fn content(v: &Value) -> u8 {
    if nonempty(v) {
        return TEXT;
    }
    v.as_array()
        .map_or(0, |parts| parts.iter().fold(0, |bits, p| bits | part(p)))
}

fn flags(body: &Value, event: Option<&str>) -> u8 {
    let kind = body["type"].as_str().or(event);
    let mut bits = match kind {
        Some("response.output_text.delta") if nonempty(&body["delta"]) => TEXT,
        Some("response.output_text.done") if nonempty(&body["text"]) => TEXT,
        Some(
            "response.function_call_arguments.delta"
            | "response.mcp_call_arguments.delta"
            | "response.custom_tool_call_input.delta",
        ) => TOOL,
        Some("content_block_delta") => part(&body["delta"]),
        Some("content_block_start") => part(&body["content_block"]),
        Some("response.output_item.added" | "response.output_item.done") => part(&body["item"]),
        Some("response.content_part.done") => part(&body["part"]),
        _ => 0,
    };
    let v = body.get("response").unwrap_or(body);
    bits |= content(&v["output"]) | content(&v["content"]) | content(&v["output_text"]);
    if let Some(choices) = v["choices"].as_array() {
        for c in choices {
            let m = c.get("delta").unwrap_or(&c["message"]);
            bits |= content(&m["content"]) | content(&c["text"]);
            if m["tool_calls"]
                .as_array()
                .is_some_and(|calls| !calls.is_empty())
                || m["function_call"].is_object()
            {
                bits |= TOOL;
            }
        }
    }
    bits
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StrOrList<'a> {
    #[serde(borrow)]
    Str(Cow<'a, str>),
    #[serde(borrow)]
    List(Vec<PartRef<'a>>),
    Other(IgnoredAny),
}

#[derive(Default, Deserialize)]
struct PartRef<'a> {
    #[serde(rename = "type", borrow, default)]
    kind: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    text: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    content: Option<StrOrList<'a>>,
}

#[derive(Deserialize)]
struct ObjOnly {}

#[derive(Default, Deserialize)]
struct MsgRef<'a> {
    #[serde(borrow, default)]
    content: Option<StrOrList<'a>>,
    #[serde(default)]
    tool_calls: Option<Vec<IgnoredAny>>,
    #[serde(default)]
    function_call: Option<ObjOnly>,
    #[serde(rename = "type", borrow, default)]
    kind: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    text: Option<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct ChoiceRef<'a> {
    #[serde(borrow, default)]
    delta: Option<MsgRef<'a>>,
    #[serde(borrow, default)]
    message: Option<MsgRef<'a>>,
    #[serde(borrow, default)]
    text: Option<Cow<'a, str>>,
}

#[derive(Default, Deserialize)]
struct BodyRef<'a> {
    #[serde(borrow, default)]
    output: Option<StrOrList<'a>>,
    #[serde(borrow, default)]
    content: Option<StrOrList<'a>>,
    #[serde(borrow, default)]
    output_text: Option<StrOrList<'a>>,
    #[serde(borrow, default)]
    choices: Option<Vec<ChoiceRef<'a>>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DeltaField<'a> {
    #[serde(borrow)]
    Text(Cow<'a, str>),
    #[serde(borrow)]
    Msg(Box<MsgRef<'a>>),
    Other(IgnoredAny),
}

#[derive(Deserialize)]
struct FrameRef<'a> {
    #[serde(rename = "type", borrow, default)]
    kind: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    delta: Option<DeltaField<'a>>,
    #[serde(borrow, default)]
    text: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    content_block: Option<PartRef<'a>>,
    #[serde(borrow, default)]
    item: Option<PartRef<'a>>,
    #[serde(borrow, default)]
    part: Option<PartRef<'a>>,
    #[serde(borrow, default)]
    response: Option<BodyRef<'a>>,
    #[serde(flatten, borrow)]
    body: BodyRef<'a>,
}

fn nonempty_str(s: Option<&str>) -> bool {
    s.is_some_and(|s| !s.trim().is_empty())
}

fn part_ref(p: &PartRef<'_>) -> u8 {
    match p.kind.as_deref() {
        Some("output_text" | "text" | "text_delta") if nonempty_str(p.text.as_deref()) => TEXT,
        Some(kind) if is_tool_type(kind) => TOOL,
        Some("message") => content_ref(p.content.as_ref()),
        _ => 0,
    }
}

fn content_ref(v: Option<&StrOrList<'_>>) -> u8 {
    match v {
        Some(StrOrList::Str(s)) if !s.trim().is_empty() => TEXT,
        Some(StrOrList::List(parts)) => parts.iter().fold(0, |b, p| b | part_ref(p)),
        _ => 0,
    }
}

fn body_ref_flags(b: &BodyRef<'_>) -> u8 {
    let mut bits = content_ref(b.output.as_ref())
        | content_ref(b.content.as_ref())
        | content_ref(b.output_text.as_ref());
    if let Some(choices) = &b.choices {
        for c in choices {
            if nonempty_str(c.text.as_deref()) {
                bits |= TEXT;
            }
            if let Some(m) = c.delta.as_ref().or(c.message.as_ref()) {
                bits |= content_ref(m.content.as_ref());
                if m.tool_calls.as_ref().is_some_and(|calls| !calls.is_empty())
                    || m.function_call.is_some()
                {
                    bits |= TOOL;
                }
            }
        }
    }
    bits
}

fn frame_flags(f: &FrameRef<'_>, event: Option<&str>) -> u8 {
    let kind = f.kind.as_deref().or(event);
    let mut bits = match kind {
        Some("response.output_text.delta") => match &f.delta {
            Some(DeltaField::Text(s)) if !s.trim().is_empty() => TEXT,
            _ => 0,
        },
        Some("response.output_text.done") if nonempty_str(f.text.as_deref()) => TEXT,
        Some(
            "response.function_call_arguments.delta"
            | "response.mcp_call_arguments.delta"
            | "response.custom_tool_call_input.delta",
        ) => TOOL,
        Some("content_block_delta") => match &f.delta {
            Some(DeltaField::Msg(m)) => match m.kind.as_deref() {
                Some("output_text" | "text" | "text_delta") if nonempty_str(m.text.as_deref()) => {
                    TEXT
                }
                Some(k) if is_tool_type(k) => TOOL,
                _ => 0,
            },
            _ => 0,
        },
        Some("content_block_start") => f.content_block.as_ref().map_or(0, part_ref),
        Some("response.output_item.added" | "response.output_item.done") => {
            f.item.as_ref().map_or(0, part_ref)
        }
        Some("response.content_part.done") => f.part.as_ref().map_or(0, part_ref),
        _ => 0,
    };
    bits |= body_ref_flags(f.response.as_ref().unwrap_or(&f.body));
    bits
}

impl Evidence {
    pub(crate) fn frame(&self, event: Option<&str>, data: &str) {
        let current = self.0.load(Ordering::Relaxed);
        if current & TEXT != 0 || data.is_empty() || data == "[DONE]" {
            return;
        }
        if matches!(
            event,
            Some(
                "ping"
                    | "message_stop"
                    | "content_block_stop"
                    | "response.queued"
                    | "response.in_progress"
                    | "response.reasoning_text.delta"
                    | "response.reasoning_text.done"
                    | "response.reasoning_summary_text.delta"
                    | "response.reasoning_summary_text.done"
                    | "response.reasoning_summary_part.added"
                    | "response.reasoning_summary_part.done"
            )
        ) {
            return;
        }
        if current & TOOL != 0
            && matches!(
                event,
                Some(
                    "response.function_call_arguments.delta"
                        | "response.function_call_arguments.done"
                        | "response.mcp_call_arguments.delta"
                        | "response.mcp_call_arguments.done"
                        | "response.custom_tool_call_input.delta"
                        | "response.custom_tool_call_input.done"
                )
            )
        {
            return;
        }
        let bits = match serde_json::from_str::<FrameRef<'_>>(data) {
            Ok(frame) => frame_flags(&frame, event),
            Err(_) => serde_json::from_str::<Value>(data).map_or(0, |v| flags(&v, event)),
        };
        if bits != 0 {
            self.0.fetch_or(bits, Ordering::Relaxed);
        }
    }
    pub(super) fn is_pure_tool(&self) -> bool {
        let bits = self.0.load(Ordering::Acquire);
        bits & COMPLETE != 0 && bits & (TEXT | TOOL) == TOOL
    }
    pub(super) fn result(&self) -> (bool, bool) {
        let bits = self.0.load(Ordering::Acquire);
        (
            bits & (TEXT | COMPLETE) == TEXT | COMPLETE,
            bits & FALLBACK != 0,
        )
    }
}

pub(crate) struct Observation {
    id: String,
    started: i64,
    fallback: bool,
    probe: bool,
    pub evidence: Evidence,
}

impl Observation {
    pub(crate) fn new(state: &AppState, ctx: &PipelineContext) -> Option<Self> {
        state.local_runtime.as_ref()?;
        ctx.session.as_ref()?;
        if !matches!(
            ctx.canonical_req.endpoint_kind,
            EndpointKind::ChatCompletions
                | EndpointKind::Messages
                | EndpointKind::Responses
                | EndpointKind::Completions
        ) {
            return None;
        }
        // Attribute availability to the model actually routed after entitlement-pool
        // pre_model_mapping, never to a virtual source model that was never called.
        let raw = ctx.canonical_req.requested_model.as_deref()?;
        let route = ctx
            .cash_route_snapshot
            .clone()
            .unwrap_or_else(|| state.route_config.snapshot());
        let id = route.availability_id(raw);
        if ctx.availability_probe.is_none() && !route.availability_catalog().contains(id) {
            return None;
        }
        Some(Self {
            id: id.to_owned(),
            started: now() - ctx.started_at.elapsed().as_secs() as i64,
            fallback: ctx.availability_fallback,
            probe: ctx.availability_probe.is_some(),
            evidence: ctx.availability_probe.clone().unwrap_or_default(),
        })
    }

    // Synchronous before handing off stream finalizers: the internal consumer can see EOF immediately.
    pub(crate) fn complete(&self) {
        self.evidence.0.fetch_or(
            COMPLETE | if self.fallback { FALLBACK } else { 0 },
            Ordering::Release,
        );
    }

    pub(crate) async fn publish(self, state: &AppState) {
        if self.probe || state.shutdown.is_requested() {
            return;
        }
        if self.evidence.is_pure_tool() {
            return;
        }
        if let Some(local) = &state.local_runtime {
            let (ok, fb) = self.evidence.result();
            if let Err(error) = storage::finish(
                local,
                &self.id,
                self.started,
                None,
                storage::FinishOutcome::Result(ok, fb),
            )
            .await
            {
                tracing::warn!(%error, "model availability feedback could not be saved");
            }
        }
    }
}

pub(crate) async fn buffered(state: &AppState, ctx: &PipelineContext, body: &Value) {
    if let Some(obs) = Observation::new(state, ctx) {
        obs.evidence.0.store(flags(body, None), Ordering::Relaxed);
        if body["error"].is_null()
            && !matches!(body["status"].as_str(), Some("failed" | "cancelled"))
        {
            obs.complete();
        }
        obs.publish(state).await;
    }
}

pub(crate) fn relevant(error: &GatewayError, attempted: bool) -> bool {
    matches!(
        error.code.as_deref(),
        Some(
            "no_route_candidates"
                | "authorized_candidates_unavailable"
                | "account_group_candidates_unavailable"
                | "upstream_credential_unavailable"
                | "upstream_balance_unavailable"
                | "oauth_reauthorization_required"
                | "site_health_route_restricted"
                | "model_circuit_open"
        )
    ) || (attempted
        && !matches!(
            error.kind,
            ErrorKind::BadRequest | ErrorKind::ContentFilter | ErrorKind::ContextLength
        ))
}

pub(crate) async fn failure(state: &AppState, ctx: &PipelineContext, error: &GatewayError) {
    if ctx.availability_probe.is_some()
        || !matches!(ctx.request_budget.stopped_reason(), None | Some("deadline"))
        || !relevant(error, ctx.route_attempt_count() > 0)
    {
        return;
    }
    if let Some(obs) = Observation::new(state, ctx) {
        obs.publish(state).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_visible_answer_counts() {
        for v in [
            json!({"choices":[{"delta":{"content":"巴黎"}}]}),
            json!({"output":[{"type":"message","content":[{"type":"output_text","text":"伦敦"}]}]}),
            json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"x"}}),
            json!({"type":"response.output_text.delta","delta":"x"}),
        ] {
            assert_eq!(flags(&v, None), TEXT);
        }
        assert_eq!(
            flags(
                &json!({"choices":[{"delta":{"content":"  ","reasoning_content":"ignored"}}]}),
                None
            ),
            0
        );
        assert_eq!(
            flags(
                &json!({"output":[{"type":"function_call","arguments":"{}"}]}),
                None
            ),
            TOOL
        );
        assert_eq!(
            flags(
                &json!({"type":"response.reasoning_text.delta","delta":"why"}),
                None
            ),
            0
        );
        for tool in [
            "server_tool_use",
            "mcp_call",
            "web_search_call",
            "apply_patch_call",
        ] {
            assert_eq!(flags(&json!({"output":[{"type":tool}]}), None), TOOL);
        }
        let ev = Evidence::default();
        ev.frame(
            Some("response.reasoning_text.delta"),
            r#"{"delta":"thinking"}"#,
        );
        ev.frame(None, "[DONE]");
        assert_eq!(ev.0.load(Ordering::Relaxed), 0);
        ev.frame(
            Some("response.output_item.added"),
            r#"{"item":{"type":"mcp_call"}}"#,
        );
        assert_eq!(ev.0.load(Ordering::Relaxed), TOOL);
        ev.frame(Some("response.output_text.delta"), r#"{"delta":"巴黎"}"#);
        assert_eq!(ev.0.load(Ordering::Relaxed), TOOL | TEXT);
    }
    #[test]
    fn user_input_denials_are_not_outages() {
        assert!(!relevant(&GatewayError::bad_request("parameter"), true));
        assert!(!relevant(&GatewayError::unauthorized("key"), false));
        assert!(relevant(
            &GatewayError::bad_request("none").with_code("no_route_candidates"),
            false
        ));
        assert!(relevant(&GatewayError::server_error("upstream"), true));
    }
}
