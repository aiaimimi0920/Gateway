//! Observe only final public output. Do not retain response data or count reasoning/tool arguments.
use super::{now, storage};
use crate::{
    error::{ErrorKind, GatewayError},
    pipeline::PipelineContext,
    protocol::canonical::EndpointKind,
    state::AppState,
};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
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

fn part(v: &Value) -> u8 {
    match v["type"].as_str() {
        Some("output_text" | "text" | "text_delta") if nonempty(&v["text"]) => TEXT,
        Some("function_call" | "tool_use" | "custom_tool_call" | "input_json_delta") => TOOL,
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
        Some("response.function_call_arguments.delta") => TOOL,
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

impl Evidence {
    pub(crate) fn frame(&self, event: Option<&str>, data: &str) {
        if self.0.load(Ordering::Relaxed) & TEXT != 0 {
            return;
        }
        if let Ok(value) = serde_json::from_str::<Value>(data) {
            self.0.fetch_or(flags(&value, event), Ordering::Relaxed);
        }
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
        let raw = ctx
            .pre_mapped_from_model
            .as_deref()
            .or(ctx.canonical_req.requested_model.as_deref())?;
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
        let bits = self.evidence.0.load(Ordering::Acquire);
        if bits & COMPLETE != 0 && bits & (TEXT | TOOL) == TOOL {
            return;
        }
        if let Some(local) = &state.local_runtime {
            if let Err(error) = storage::finish(
                local,
                &self.id,
                self.started,
                None,
                Some(self.evidence.result()),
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
