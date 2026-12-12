//! Bounded diagnostics: classify sources without printing URLs, proxy credentials or raw errors.
use super::*;
use std::error::Error;

#[derive(Debug, Clone)]
pub struct NativeTransportEvidence {
    category: &'static str,
    pre_origin_connect: bool,
}

impl NativeTransportEvidence {
    pub fn category(&self) -> &'static str {
        self.category
    }

    pub fn safe_to_retry(&self) -> bool {
        self.pre_origin_connect
            && !matches!(self.category, "tls_certificate" | "proxy_authentication")
    }
}

impl GatewayError {
    /// A response body was already handed off. Never infer replay permission from
    /// its source chain, or render the request URL / upstream error text.
    pub fn native_stream_interrupted(error: &reqwest::Error) -> Self {
        let mut category = if error.is_timeout() {
            "timeout"
        } else {
            "response_body"
        };
        let mut source = error.source();
        for _ in 0..12 {
            let Some(current) = source else { break };
            if let Some(io) = current.downcast_ref::<std::io::Error>() {
                category = io_category(io.kind()).unwrap_or(category);
            }
            source = current.source();
        }
        native_error(
            NativeTransportEvidence { category, pre_origin_connect: false },
            error.is_timeout(),
            None,
            format!("Native transport error: response body interrupted (category={category}, phase=after_handoff)"),
        )
    }

    pub fn provider_response_status(&self) -> Option<u16> {
        if self.native_transport.is_some() || self.request_budget_stop_reason().is_some() {
            None
        } else {
            self.http_status
        }
    }

    pub fn native_connect_retry_allowed(&self) -> bool {
        self.request_budget_stop_reason().is_none()
            && self.retryable
            && self
                .native_transport
                .as_ref()
                .is_some_and(|e| e.safe_to_retry())
    }
}

pub fn classify_native_send_error(
    error: reqwest::Error,
    provider: &str,
    no_redirect_observed: bool,
) -> GatewayError {
    // URL/query text must not influence category matching either.
    let error = error.without_url();
    let evidence = evidence(&error, no_redirect_observed);
    let message = format!(
        "Native transport error: error sending request (category={}, phase={})",
        evidence.category,
        if evidence.pre_origin_connect {
            "pre_origin_connect"
        } else {
            "delivery_unknown"
        },
    );
    native_error(evidence, error.is_timeout(), Some(provider), message)
}

fn native_error(
    evidence: NativeTransportEvidence,
    timeout: bool,
    provider: Option<&str>,
    message: String,
) -> GatewayError {
    let mut result = GatewayError::service_unavailable(message);
    result.kind = if timeout {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    result.http_status = Some(if timeout { 504 } else { 502 });
    result.provider_name = provider.map(str::to_owned);
    result.code = Some(format!("native_transport_{}", evidence.category));
    // Unknown delivery is never an implicit replay/failover permission.
    result.retryable = evidence.safe_to_retry();
    result.fallback_hint = FallbackHint::Abort {
        reason: "native_network_failure".into(),
    };
    result.native_transport = Some(evidence);
    result
}

fn io_category(kind: std::io::ErrorKind) -> Option<&'static str> {
    use std::io::ErrorKind::*;
    match kind {
        ConnectionRefused => Some("connection_refused"),
        ConnectionReset => Some("connection_reset"),
        ConnectionAborted => Some("connection_aborted"),
        TimedOut => Some("timeout"),
        NotConnected => Some("not_connected"),
        _ => None,
    }
}

fn evidence(error: &reqwest::Error, no_redirect_observed: bool) -> NativeTransportEvidence {
    let mut category = if error.is_timeout() {
        "timeout"
    } else {
        "send"
    };
    let mut source: Option<&(dyn Error + 'static)> = Some(error);
    for _ in 0..12 {
        let Some(current) = source else { break };
        if let Some(io) = current.downcast_ref::<std::io::Error>() {
            category = io_category(io.kind()).unwrap_or(category);
        }
        // Examine only a bounded prefix, emit only allowlisted labels, never source text.
        let text: String = current.to_string().chars().take(1024).collect();
        let text = text.to_ascii_lowercase();
        if text.contains("certificate") || text.contains("cert_") {
            category = "tls_certificate";
            break;
        }
        if text.contains("407")
            || text.contains("proxy authentication")
            || text.contains("proxy authorization required")
        {
            category = "proxy_authentication";
            break;
        }
        if text.contains("dns") || text.contains("resolve") || text.contains("getaddrinfo") {
            category = "dns";
        } else if text.contains("tunnel") || text.contains("proxy") {
            category = "proxy_connect";
        } else if text.contains("tls") || text.contains("ssl") || text.contains("handshake") {
            category = "tls_handshake";
        }
        source = current.source();
    }
    NativeTransportEvidence {
        category,
        pre_origin_connect: no_redirect_observed && error.is_connect(),
    }
}
