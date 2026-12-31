//! Same-origin discovery, bounded requests, explicit outcomes; no upstream error bodies persist.
use super::{
    catalogue, registry, streaming, CredentialDiscovery, DiscoveredProtocol, ProbeAttempt,
    ProtocolCapability, ProtocolProbe,
};
use futures::{stream, StreamExt};
use serde_json::Value;

pub(super) fn checked_url(value: &str) -> anyhow::Result<url::Url> {
    let url = url::Url::parse(value).map_err(|_| anyhow::anyhow!("Invalid service URL."))?;
    anyhow::ensure!(
        !crate::protocol::kiro_api_key::owns_base(value),
        "Kiro CLI Key does not support generic API discovery."
    );
    anyhow::ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Service URL must be HTTP(S), without credentials, query or fragment."
    );
    Ok(url)
}

pub(super) async fn read_json(response: rquest::Response) -> anyhow::Result<Value> {
    read_json_bounded(response, 1_048_576).await
}

pub(super) async fn read_json_bounded(
    response: rquest::Response,
    limit: usize,
) -> anyhow::Result<Value> {
    anyhow::ensure!(
        response.status().is_success(),
        "Upstream rejected discovery."
    );
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        anyhow::ensure!(
            bytes.len() + chunk.len() <= limit,
            "Discovery response exceeds its size limit."
        );
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("Discovery returned invalid JSON."))
}

pub(super) async fn discover(
    url: &str,
    key: &str,
    hints: &[String],
    account: Option<&crate::routing::candidate::ProviderAccountPayload>,
) -> anyhow::Result<CredentialDiscovery> {
    checked_url(url)?;
    let client = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .timeout(super::REQUEST_TIMEOUT)
        .build()?;
    // Known OpenRouter endpoints need neither alias scanning nor unrelated protocol probes.
    let is_openrouter = super::openrouter::matches(url);
    let models = if !hints.is_empty() {
        let mut models = Vec::new();
        for model in hints {
            if !models.contains(model) {
                models.push(model.clone());
            }
        }
        models
    } else if is_openrouter {
        super::openrouter::load(&client, key)
            .await
            .map_err(|_| super::DiscoveryFailure::Catalogue)?
    } else {
        catalogue::load(&client, url, key, account).await?
    };
    let mut candidates = if is_openrouter {
        vec![DiscoveredProtocol::ChatCompletions]
    } else {
        registry::ALL.to_vec()
    };
    if let Some(flow) = account.and_then(|p| p.call_flow) {
        candidates.retain(|protocol| flow.call_adapter.allows(*protocol));
    }
    let config = super::request_identity::ProbeConfig { key, account };
    let mut results = stream::iter(candidates.into_iter().enumerate().map(|(index, protocol)| {
        let client = &client;
        let models = &models;
        async move {
            (
                index,
                probe_protocol(client, url, models, config, protocol).await,
            )
        }
    }))
    .buffer_unordered(4)
    .collect::<Vec<_>>()
    .await;
    results.sort_by_key(|r| r.0);
    let mut protocols = Vec::new();
    let mut probes = Vec::new();
    for (_, (capability, probe)) in results {
        if let Some(c) = capability {
            protocols.push(c);
        }
        probes.push(probe);
    }
    if protocols.is_empty() {
        return Err(super::DiscoveryFailure::Protocols(probes).into());
    }
    let source_url = url.trim_end_matches('/').to_owned();
    let binding = {
        let source_url = source_url.clone();
        let key = key.to_owned();
        tokio::task::spawn_blocking(move || super::binding(&source_url, &key)).await??
    };
    let first = &protocols[0];
    Ok(CredentialDiscovery {
        source_url,
        api_base: first.api_base.clone(),
        protocol: first.protocol,
        verified_models: first.verified_models.clone(),
        models,
        protocols,
        probes,
        checked_at: time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)?,
        binding,
    })
}

const SHORT_PROMPT: &str = "Reply with only OK.";
// A meaningful ordinary request, not random padding or a guessed minimum size.
const NORMAL_PROMPT: &str = "A development team maintains a JSON-over-HTTP service that discovers which AI inference protocols an upstream provider supports. Some providers return an ordinary JSON model catalogue, some support stream-only inference, and some return a JSON error despite a successful HTTP status. Design a small test matrix to distinguish protocol compatibility, authentication denial, invalid requests, rate limiting, and incomplete event streams. Describe how to preserve a manually selected protocol when verification is inconclusive, bound network requests, and avoid exposing secrets in logs. Return a short practical engineering recommendation in three bullets. Do not call tools.";
const MAX_ATTEMPTS: usize = 24;

fn supported(protocol: DiscoveredProtocol, base: &str, model: &str) -> ProtocolCapability {
    ProtocolCapability {
        protocol,
        api_base: base.to_owned(),
        verified_models: vec![model.to_owned()],
        failed_models: Vec::new(),
    }
}

fn mode_fallback(attempt: &ProbeAttempt) -> bool {
    matches!(attempt.http_status, Some(400 | 406 | 415 | 422))
        || attempt.status == "invalid_response"
}

fn denied(attempt: &ProbeAttempt) -> bool {
    matches!(
        attempt.status.as_str(),
        "client_restricted" | "site_access_denied"
    ) || matches!(attempt.http_status, Some(401 | 403 | 429))
}

async fn probe_protocol(
    client: &rquest::Client,
    url: &str,
    models: &[String],
    config: super::request_identity::ProbeConfig<'_>,
    protocol: DiscoveredProtocol,
) -> (Option<ProtocolCapability>, ProtocolProbe) {
    let mut report = ProtocolProbe {
        protocol,
        routing_ready: protocol.routing_ready(),
        status: "unconfirmed".into(),
        attempts: Vec::new(),
    };
    let ordered = super::sampling::models(models, protocol);
    let bases = registry::bases(url, protocol).unwrap_or_default();
    // Reserve a slot for every original candidate. Only spare slots may
    // be consumed by normal-size and streaming retries.
    let mut extras = MAX_ATTEMPTS.saturating_sub(bases.len() * ordered.len().min(3));
    let mut normal_json_used = false;
    let mut normal_sse_used = false;
    let operation = async {
        'bases: for base in bases {
            for model in ordered.iter().take(3) {
                if report.attempts.len() >= MAX_ATTEMPTS {
                    break 'bases;
                }
                let mut attempt =
                    probe_once(client, &base, model, config, protocol, false, SHORT_PROMPT).await;
                report.attempts.push(attempt.clone());
                let too_small = attempt.status == "request_too_small";
                if too_small && !normal_json_used && extras > 0 {
                    normal_json_used = true;
                    extras = extras.saturating_sub(1);
                    attempt =
                        probe_once(client, &base, model, config, protocol, false, NORMAL_PROMPT)
                            .await;
                    report.attempts.push(attempt.clone());
                }
                if attempt.status == "supported" {
                    return Some(supported(protocol, &base, model));
                }
                if matches!(
                    attempt.status.as_str(),
                    "client_restricted" | "site_access_denied"
                ) {
                    return None;
                }
                if denied(&attempt) {
                    // Never retry a rejected request in a different mode.
                    if attempt.http_status == Some(429) {
                        return None;
                    }
                    continue;
                }
                if streaming::supports(protocol)
                    && report.attempts.len() < MAX_ATTEMPTS
                    && mode_fallback(&attempt)
                    && extras > 0
                {
                    extras = extras.saturating_sub(1);
                    let normal = too_small && !normal_sse_used;
                    normal_sse_used |= normal;
                    let mut streamed = probe_once(
                        client,
                        &base,
                        model,
                        config,
                        protocol,
                        true,
                        if normal { NORMAL_PROMPT } else { SHORT_PROMPT },
                    )
                    .await;
                    report.attempts.push(streamed.clone());
                    if streamed.status == "request_too_small"
                        && !normal_sse_used
                        && extras > 0
                    {
                        normal_sse_used = true;
                        extras = extras.saturating_sub(1);
                        streamed =
                            probe_once(client, &base, model, config, protocol, true, NORMAL_PROMPT)
                                .await;
                        report.attempts.push(streamed.clone());
                    }
                    if streamed.status == "supported" {
                        return Some(supported(protocol, &base, model));
                    }
                    if denied(&streamed) {
                        return None;
                    }
                }
                if matches!(attempt.status.as_str(), "transport_error" | "timeout")
                    || attempt.http_status == Some(405)
                {
                    break;
                }
            }
        }
        None
    };
    let capability = operation.await;
    if capability.is_some() {
        report.status = "supported".into();
    } else if report.attempts.iter().any(|a| a.status == "timeout") {
        report.status = "timeout".into();
    }
    (capability, report)
}

async fn probe_once(
    client: &rquest::Client,
    base: &str,
    model: &str,
    config: super::request_identity::ProbeConfig<'_>,
    protocol: DiscoveredProtocol,
    stream: bool,
    prompt: &str,
) -> ProbeAttempt {
    let (path, _) = registry::request(protocol, model);
    let mut attempt = ProbeAttempt {
        endpoint: format!("{base}{path}"),
        model: Some(model.to_owned()),
        status: "pending".into(),
        http_status: None,
        streaming: stream,
    };
    let request =
        match super::request_identity::build(client, base, model, protocol, config, stream, prompt)
        {
            Ok(request) => request,
            Err(_) => {
                attempt.status = "request_plan_rejected".into();
                return attempt;
            }
        };
    match request.send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            attempt.http_status = Some(status);
            attempt.status = if (200..300).contains(&status) {
                if stream {
                    match streaming::has_reply(response, protocol).await {
                        Ok(streaming::StreamEvidence::Supported) => "supported",
                        Ok(streaming::StreamEvidence::ClientRestricted) => "client_restricted",
                        Ok(streaming::StreamEvidence::RequestTooSmall) => "request_too_small",
                        Err(error) if is_timeout(&error) => "timeout",
                        _ => "invalid_response",
                    }
                } else {
                    match read_json(response).await {
                        Ok(body) if super::failure::client_restricted_json(&body) => {
                            "client_restricted"
                        }
                        Ok(body) if super::failure::request_too_small_json(&body) => {
                            "request_too_small"
                        }
                        Ok(body) if registry::has_reply(protocol, &body) => "supported",
                        Err(error) if is_timeout(&error) => "timeout",
                        _ => "invalid_response",
                    }
                }
            } else {
                match status {
                    401 => "authentication_required",
                    403 | 400 | 406 | 415 | 422 => match super::failure::rejected(response).await {
                        super::DiscoveryFailure::CatalogueHttp {
                            client_restricted: true,
                            ..
                        } => "client_restricted",
                        super::DiscoveryFailure::CatalogueHttp {
                            site_blocked: true, ..
                        } => "site_access_denied",
                        super::DiscoveryFailure::CatalogueHttp {
                            request_too_small: true,
                            ..
                        } => "request_too_small",
                        _ if status == 403 => "access_denied",
                        _ => "rejected",
                    },
                    404 | 405 => "not_found",
                    429 => "rate_limited",
                    _ => "rejected",
                }
            }
            .into();
        }
        Err(error) => {
            attempt.status = if error.is_timeout() {
                "timeout"
            } else {
                "transport_error"
            }
            .into();
        }
    }
    attempt
}

fn is_timeout(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<rquest::Error>()
        .is_some_and(|e| e.is_timeout())
}
