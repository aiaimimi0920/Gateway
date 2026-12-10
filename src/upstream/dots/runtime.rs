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
                    if prepared.tool_results.is_empty() {
                        session.rpc.thread("Resume", json!({
                            "threadId":session.events.thread,"wait":true,"sharedAccess":false
                        })).await?;
                        session.wire = Some(session.rpc.attach(&session.events.thread).await?);
                        let turn = admit(&session.rpc, &session.events.thread, &prepared, true).await?;
                        session.events.begin_turn(turn, prepared.summary)?;
                    } else {
                        session.wire = Some(session.rpc.attach(&session.events.thread).await?);
                        for result in &prepared.tool_results {
                            let call = session.events.calls.iter().find(|c| c.call_id == result.call_id)
                                .expect("validated whole tool result set");
                            session.rpc.thread("RespondServerRequest", json!({
                                "threadId":session.events.thread,"requestId":call.request_id,
                                "result":{"dynamicToolCallResponse":{
                                    "contentItems":{"values":result.content_items},"success":result.success}}
                            })).await?;
                            session.events.answered.insert(call.request_id.clone());
                        }
                        session.events.next_segment();
                    }
                    Ok(session)
                }
                None => self.start(rpc, &prepared, model).await,
            }
        }).await.map_err(|_| failure("dots_timeout", "Dots 请求超时；未自动重放。"))??;
        Ok(Exchange {
            runtime: self.clone(),
            session: Some(session),
            binding,
            signature: prepared.signature,
            deadline,
            settle: None,
            finished: false,
        })
    }

    async fn start(
        &self,
        rpc: Rpc,
        prepared: &Prepared,
        model: &str,
    ) -> Result<Session, GatewayError> {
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
        Ok(Session {
            rpc,
            wire: Some(wire),
            events,
            permit: Some(permit),
            history: history::fingerprint(&prepared.history)?,
            response_id: format!("resp_dots_{}", uuid::Uuid::new_v4().simple()),
        })
    }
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
            let session = self.session.as_mut().expect("active exchange");
            if let Some(delta) = session.events.updates.pop_front() {
                return Ok(Update::Delta(delta));
            }
            if session.events.complete {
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
                    session.events.accept(value)?;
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
                    return self.finish();
                }
                Err(_) => return Err(failure("dots_timeout", "Dots 请求超时；未自动重放。")),
            }
        }
    }

    fn finish(&mut self) -> Result<Update, GatewayError> {
        let session = self.session.as_mut().expect("active exchange");
        let answer = session.events.answer();
        history::assistant(&mut session.history, &answer)?;
        self.finished = true;
        Ok(Update::Complete(answer))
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
