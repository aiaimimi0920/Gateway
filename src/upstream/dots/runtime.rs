//! A co-polled exchange owns the cloud turn until a verified terminal or explicit tool pause.
use super::state::Runtime;
#[cfg(test)]
use super::state::{CAPACITY, PENDING_TTL};
use super::{
    events::{Delta, Events},
    failure, history,
    state::{Binding, Session},
    stop,
    transport::Rpc,
};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{CanonicalRelayRequest, CanonicalRelayResponse},
        dots::request::{self, Prepared},
    },
    routing::candidate::ProviderAccountPayload,
};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::time::{timeout_at, Instant};

const TOOL_SETTLE: Duration = Duration::from_millis(250);

pub(super) struct Exchange {
    runtime: Runtime,
    session: Option<Session>,
    binding: Binding,
    signature: String,
    deadline: Instant,
    settle: Option<Instant>,
    bridge_tools_released: bool,
    search: Option<super::search::Executor>,
    finished: bool,
}

pub(super) enum Update {
    Delta(Delta),
    Complete(CanonicalRelayResponse),
}

impl Runtime {
    pub(super) async fn execute_at(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
        endpoint: &str,
    ) -> Result<CanonicalRelayResponse, GatewayError> {
        let mut exchange = self
            .open(
                http,
                timeout,
                provider_account_id,
                payload,
                request,
                model,
                endpoint,
            )
            .await?;
        loop {
            if let Update::Complete(answer) = exchange.next().await? {
                exchange.record_answer(&answer)?;
                exchange.commit();
                return Ok(answer);
            }
        }
    }

    pub(super) async fn open(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
        endpoint: &str,
    ) -> Result<Exchange, GatewayError> {
        let mut prepared = request::prepare(request, model).map_err(stop)?;
        let binding = Binding::new(provider_account_id, payload, model);
        if binding.caller.is_empty()
            && (!request.tools.is_empty()
                || prepared.desktop_bridge
                || prepared.replays_reasoning
                || !prepared.tool_results.is_empty()
                || request.previous_response_id.is_some())
        {
            return Err(stop(
                GatewayError::unauthorized("Dots 工具与会话续接要求已认证且非空的调用方身份。")
                    .with_code("dots_caller_scope_required"),
            ));
        }
        crate::upstream::dots_input_images::validate(&mut prepared)
            .await
            .map_err(stop)?;
        let rpc = Rpc::new(http, timeout, payload, endpoint)?;
        let deadline = Instant::now() + timeout;
        let session = timeout_at(deadline, async {
            match self.claim(&binding, &prepared, request)? {
                Some(mut session) => {
                    // Prewarm creates an ephemeral thread. It can be reattached by ID,
                    // but Resume looks up a saved thread and may return thread not found.
                    session.wire = Some(session.rpc.attach(&session.events.thread).await?);
                    if prepared.tool_results.is_empty() {
                        if self.tool_image_steer_bridge && session.full_history {
                            session
                                .image_replay
                                .augment(&mut prepared, session.history.len());
                        }
                        let turn =
                            admit(&session.rpc, &session.events.thread, &prepared, true).await?;
                        session.events.begin_turn(turn, prepared.summary)?;
                    } else {
                        if self.tool_image_steer_bridge {
                            super::tool_image_bridge::steer(
                                &session.rpc,
                                &session.events,
                                &prepared.tool_results,
                            )
                            .await?;
                        }
                        for result in &prepared.tool_results {
                            let call = session
                                .events
                                .calls
                                .iter()
                                .find(|c| c.call_id == result.call_id)
                                .expect("validated whole tool result set");
                            respond_tool(
                                &session.rpc,
                                &session.events.thread,
                                &call.request_id,
                                &result.content_items,
                                result.success,
                            )
                            .await?;
                            session.events.answered.insert(call.request_id.clone());
                        }
                        if self.tool_image_steer_bridge && session.full_history {
                            session.image_replay.record(
                                &session.events,
                                &prepared.tool_results,
                                session.history.len(),
                            );
                        }
                        session.events.next_segment();
                    }
                    Ok(session)
                }
                None => self.start(rpc, &prepared, model).await,
            }
        })
        .await
        .map_err(|_| super::errors::timeout("Dots 请求超时；未自动重放。"))??;
        check_deadline(deadline)?;
        Ok(Exchange {
            runtime: self.clone(),
            session: Some(session),
            binding,
            signature: prepared.signature,
            deadline,
            settle: None,
            bridge_tools_released: false,
            search: if prepared.live_search {
                super::search::EXECUTOR.try_with(Clone::clone).ok()
            } else {
                None
            },
            finished: false,
        })
    }

    async fn start(
        &self,
        rpc: Rpc,
        prepared: &Prepared,
        model: &str,
    ) -> Result<Session, GatewayError> {
        super::tool_image_history::reject_unbound_images(prepared)?;
        let permit = self.acquire()?;
        let prewarm = rpc.thread("Prewarm", prepared.prewarm.clone()).await?;
        super::events::check_model(prewarm.get("model"), model)?;
        let thread = prewarm
            .pointer("/thread/id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.len() <= 256)
            .ok_or_else(|| failure("dots_thread_missing", "Dots Prewarm 未返回有效线程。"))?;
        let wire = rpc.attach(thread).await?;
        let turn = admit(&rpc, thread, prepared, false).await?;
        let mut events = Events::new(
            thread.into(),
            turn,
            model,
            prepared.tool_names.clone(),
            &prewarm,
        )?;
        events.summary_enabled = prepared.summary;
        events.desktop_bridge = prepared.desktop_bridge;
        events.serial_tools = prepared.serial_tools;
        events.required_tool = prepared.required_tool;
        Ok(Session {
            rpc,
            wire: Some(wire),
            events,
            permit: Some(permit),
            history: history::fingerprint(&prepared.history)?,
            full_history: true,
            image_replay: Default::default(),
            response_id: format!("resp_dots_{}", uuid::Uuid::new_v4().simple()),
        })
    }
}

fn check_deadline(deadline: Instant) -> Result<(), GatewayError> {
    if Instant::now() >= deadline {
        return Err(super::errors::timeout("Dots 请求超时；未自动重放。"));
    }
    Ok(())
}

async fn respond_tool(
    rpc: &Rpc,
    thread: &str,
    request_id: &str,
    content_items: &[Value],
    success: bool,
) -> Result<(), GatewayError> {
    rpc.thread(
        "RespondServerRequest",
        json!({
            "threadId":thread,"requestId":request_id,
            "result":{"dynamicToolCallResponse":{
                "contentItems":{"values":content_items},"success":success}}
        }),
    )
    .await?;
    Ok(())
}

async fn admit(
    rpc: &Rpc,
    thread: &str,
    prepared: &Prepared,
    resumed: bool,
) -> Result<String, GatewayError> {
    let mut add = prepared.add_message.clone();
    if resumed {
        add["input"] = prepared.tail_input.clone();
    }
    add["threadId"] = json!(thread);
    add["clientUserMessageId"] = json!(uuid::Uuid::new_v4().to_string());
    let admission = rpc.thread("AddUserMessage", add).await?;
    admission
        .pointer("/turn/id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.len() <= 256)
        .map(str::to_owned)
        .ok_or_else(|| {
            failure(
                "dots_admission_unknown",
                "Dots 未确认 turn ID；结果未知，未自动重放。",
            )
        })
}

impl Exchange {
    pub fn id(&self) -> &str {
        &self.session.as_ref().expect("active exchange").response_id
    }
    pub async fn next(&mut self) -> Result<Update, GatewayError> {
        assert!(!self.finished, "completed exchange polled again");
        loop {
            // timeout_at polls a ready inner future first; buffered events need an explicit guard.
            check_deadline(self.deadline)?;
            let session = self.session.as_mut().expect("active exchange");
            if let Some(delta) = session.events.updates.pop_front() {
                return Ok(Update::Delta(delta));
            }
            if session.events.complete || self.bridge_tools_released {
                return self.finish();
            }
            let deadline = self
                .settle
                .map_or(self.deadline, |settle| self.deadline.min(settle));
            match timeout_at(
                deadline,
                session.wire.as_mut().expect("active Attach").next(),
            )
            .await
            {
                Ok(Ok(Some(value))) => {
                    check_deadline(self.deadline)?;
                    session.events.accept(value)?;
                    if let Some(call) = session.events.search_call.take() {
                        let result =
                            super::search::execute(self.search.as_ref(), call.query, self.deadline)
                                .await;
                        check_deadline(self.deadline)?;
                        let success = result.sources.is_some();
                        let items = [json!({"inputText":{"text":result.text()}})];
                        timeout_at(
                            self.deadline,
                            respond_tool(
                                &session.rpc,
                                &session.events.thread,
                                &call.request_id,
                                &items,
                                success,
                            ),
                        )
                        .await
                        .map_err(|_| {
                            super::errors::timeout("Dots 搜索结果确认超时；未自动重放。")
                        })??;
                        session.events.answered.insert(call.request_id);
                        session.events.search_succeeded |= success;
                        session.events.updates.push_back(Delta::Search(result));
                        self.settle = None;
                    }
                    if let Some(rejected) = session.events.rejected_tool.take() {
                        let items = [json!({"inputText":{"text":rejected.message}})];
                        timeout_at(
                            self.deadline,
                            respond_tool(
                                &session.rpc,
                                &session.events.thread,
                                &rejected.request_id,
                                &items,
                                false,
                            ),
                        )
                        .await
                        .map_err(|_| {
                            super::errors::timeout("Dots 工具结果确认超时；未自动重放。")
                        })??;
                        session.events.answered.insert(rejected.request_id);
                        self.settle = None;
                    }
                    if !session.events.calls.is_empty() && self.settle.is_none() {
                        self.settle = Some(Instant::now() + TOOL_SETTLE);
                    }
                }
                Ok(Ok(None)) => {
                    return Err(failure(
                        "dots_stream_incomplete",
                        "Dots 流在真实终态前结束。",
                    ))
                }
                Ok(Err(error)) => return Err(error),
                Err(_) if !session.events.calls.is_empty() && Instant::now() < self.deadline => {
                    if session.events.desktop_bridge || session.events.serial_tools {
                        // Do not publish an executable call until we have checked the pause
                        // batch. A serial client must never see two calls in one response.
                        self.bridge_tools_released = true;
                        session.events.updates.extend(
                            session
                                .events
                                .response
                                .tool_calls
                                .iter()
                                .cloned()
                                .map(Delta::Tool),
                        );
                        continue;
                    }
                    return self.finish();
                }
                Err(_) => return Err(super::errors::timeout("Dots 请求超时；未自动重放。")),
            }
        }
    }

    fn finish(&mut self) -> Result<Update, GatewayError> {
        let session = self.session.as_mut().expect("active exchange");
        let answer = session.events.answer();
        self.finished = true;
        Ok(Update::Complete(answer))
    }

    pub fn record_answer(&mut self, answer: &CanonicalRelayResponse) -> Result<(), GatewayError> {
        let session = self.session.as_mut().expect("active exchange");
        let count = if session.events.desktop_bridge {
            usize::from(!answer.text.is_empty()) + answer.tool_calls.len()
        } else {
            1
        };
        if !session.full_history || session.history.len() + count > history::MAX_MESSAGES {
            session.full_history = false;
            session.history.clear();
            session.image_replay.clear();
            return Ok(());
        }
        history::assistant(&mut session.history, answer, session.events.desktop_bridge)
    }

    pub fn record_response(&mut self, response: &Value) -> Result<(), GatewayError> {
        let session = self.session.as_mut().expect("active exchange");
        if session.full_history && !history::response(&mut session.history, response)? {
            // Keep the live ASB thread and delta/tool continuation, but never claim
            // to verify full replay once its bounded fingerprint cache is exhausted.
            session.full_history = false;
            session.history.clear();
            session.image_replay.clear();
        }
        Ok(())
    }

    pub fn commit(&mut self) {
        assert!(self.finished, "exchange committed before terminal");
        let session = self.session.take().expect("active exchange");
        self.runtime
            .park(self.binding.clone(), self.signature.clone(), session);
    }
}

#[cfg(all(test, feature = "line-dots-cloud-session-api"))]
#[path = "runtime_lifecycle_tests.rs"]
mod tests;
