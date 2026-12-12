//! No detached reader: dropping the public body drops the same exchange and interrupts its turn.
use super::{
    output::Projection,
    runtime::{Exchange, Update},
    Runtime,
};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::{CanonicalRelayRequest, TokenUsage},
        stream_error::{ProtocolStreamError, StreamError},
    },
    routing::candidate::ProviderAccountPayload,
    upstream::response_types::{StreamUsageHandle, UpstreamStreamingResponse},
};
use bytes::Bytes;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

impl Runtime {
    pub(super) async fn execute_stream_at(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
        endpoint: &str,
    ) -> Result<UpstreamStreamingResponse, GatewayError> {
        let exchange = self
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
        let projection =
            Projection::new(request, exchange.id().into(), reply_model(request, model));
        let usage = Arc::new(Mutex::new(None));
        let state = Live {
            exchange: Some(exchange),
            projection,
            terminal_ready: false,
            usage: Arc::clone(&usage),
            terminal_usage: None,
        };
        let stream = futures::stream::unfold(Some(state), |state| async move {
            let mut state = state?;
            match state.next().await {
                Ok(Some(frame)) => Some((Ok(frame), Some(state))),
                Ok(None) => None,
                Err(error) => {
                    // Raw supplier codes may contain secrets; diagnostics use a fixed label.
                    Some((
                        Err(StreamError::Protocol(ProtocolStreamError::classified(
                            "dots_stream_failed",
                            error,
                        ))),
                        None,
                    ))
                }
            }
        });
        Ok(UpstreamStreamingResponse::NativeEventsWithUsage {
            stream: Box::pin(stream),
            usage,
        })
    }

    pub(super) async fn execute_json_at(
        &self,
        http: &rquest::Client,
        timeout: Duration,
        provider_account_id: &str,
        payload: &ProviderAccountPayload,
        request: &CanonicalRelayRequest,
        model: &str,
        endpoint: &str,
    ) -> Result<Value, GatewayError> {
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
        let mut projection =
            Projection::new(request, exchange.id().into(), reply_model(request, model));
        while projection.take_frame().is_some() {}
        loop {
            match exchange.next().await? {
                Update::Delta(delta) => projection.observe(delta)?,
                Update::Complete(answer) => {
                    let mut value = projection.complete(&answer)?;
                    if request.endpoint_kind == crate::protocol::canonical::EndpointKind::Responses
                    {
                        exchange.record_response(&value)?;
                    } else {
                        exchange.record_answer(&answer)?;
                    }
                    if let Some(declaration) = &answer.model_declaration {
                        value["__gateway_dots_model_declaration"] =
                            serde_json::to_value(declaration)
                                .expect("model declaration serialization");
                    }
                    exchange.commit();
                    return Ok(value);
                }
            }
            while projection.take_frame().is_some() {}
        }
    }
}

fn reply_model(request: &CanonicalRelayRequest, upstream_model: &str) -> String {
    request
        .requested_model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .unwrap_or(upstream_model)
        .into()
}

struct Live {
    exchange: Option<Exchange>,
    projection: Projection,
    terminal_ready: bool,
    usage: StreamUsageHandle,
    terminal_usage: Option<TokenUsage>,
}

impl Live {
    async fn next(&mut self) -> Result<Option<Bytes>, GatewayError> {
        loop {
            if let Some(frame) = self.projection.take_frame() {
                if self.terminal_ready && !self.projection.has_frames() {
                    // This poll returns the final frame. Until this boundary a
                    // dropped body must retain and clean up its uncommitted turn.
                    *self.usage.lock().expect("Dots stream usage mutex poisoned") =
                        self.terminal_usage.take();
                    self.exchange.take().expect("uncommitted terminal").commit();
                }
                return Ok(Some(frame));
            }
            let Some(exchange) = self.exchange.as_mut() else {
                return Ok(None);
            };
            match exchange.next().await? {
                Update::Delta(delta) => self.projection.observe(delta)?,
                Update::Complete(answer) => {
                    let value = self.projection.complete(&answer)?;
                    if value["object"] == "response" {
                        exchange.record_response(&value)?;
                    } else {
                        exchange.record_answer(&answer)?;
                    }
                    self.terminal_usage = answer.usage.clone();
                    self.terminal_ready = true;
                }
            }
        }
    }
}
