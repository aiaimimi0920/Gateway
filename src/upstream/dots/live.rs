//! No detached reader: dropping the public body drops the same exchange and interrupts its turn.
use super::{
    output::Projection,
    runtime::{Exchange, Update},
    Runtime,
};
use crate::{
    error::GatewayError,
    protocol::{
        canonical::CanonicalRelayRequest,
        stream_error::{ProtocolStreamError, StreamError},
    },
    routing::candidate::ProviderAccountPayload,
    upstream::response_types::UpstreamStreamingResponse,
};
use bytes::Bytes;
use serde_json::Value;
use std::time::Duration;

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
        let state = Live {
            exchange: Some(exchange),
            projection,
            terminal_ready: false,
        };
        let stream = futures::stream::unfold(Some(state), |state| async move {
            let mut state = state?;
            match state.next().await {
                Ok(Some(frame)) => Some((Ok(frame), Some(state))),
                Ok(None) => None,
                Err(error) => {
                    let code = error
                        .code
                        .clone()
                        .unwrap_or_else(|| "dots_stream_failed".into());
                    Some((
                        Err(StreamError::Protocol(ProtocolStreamError::classified(
                            code, error,
                        ))),
                        None,
                    ))
                }
            }
        });
        Ok(UpstreamStreamingResponse::NativeEvents(Box::pin(stream)))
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
}

impl Live {
    async fn next(&mut self) -> Result<Option<Bytes>, GatewayError> {
        loop {
            if let Some(frame) = self.projection.take_frame() {
                if self.terminal_ready && !self.projection.has_frames() {
                    // This poll returns the final frame. Until this boundary a
                    // dropped body must retain and clean up its uncommitted turn.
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
                    self.projection.complete(&answer)?;
                    self.terminal_ready = true;
                }
            }
        }
    }
}
