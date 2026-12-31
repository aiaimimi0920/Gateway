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
        catalogue::load(&client, url, key).await?
    };
    let candidates = if is_openrouter {
        vec![DiscoveredProtocol::ChatCompletions]
    } else {
        registry::ALL.to_vec()
    };
    let mut results = stream::iter(candidates.into_iter().enumerate().map(|(index, protocol)| {
        let client = &client;
        let models = &models;
        async move {
            (
                index,
                probe_protocol(client, url, models, key, protocol).await,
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

async fn probe_protocol(
    client: &rquest::Client,
    url: &str,
    models: &[String],
    key: &str,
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
    // Reserve every original non-streaming candidate inside the existing
    // 24-attempt contract. Optional SSE requests must not crowd them out.
    let mut streaming_budget = 24usize.saturating_sub(bases.len() * ordered.len().min(3));
    let operation = async {
        'bases: for base in bases {
            for model in ordered.iter().take(3) {
                if report.attempts.len() >= 24 {
                    break 'bases;
                }
                let (path, body) = registry::request(protocol, model);
                let endpoint = format!("{base}{path}");
                let request =
                    registry::authenticate(client.post(&endpoint).json(&body), protocol, key);
                let mut attempt = ProbeAttempt {
                    endpoint,
                    model: Some((*model).clone()),
                    status: "pending".into(),
                    http_status: None,
                    streaming: false,
                };
                report.attempts.push(attempt.clone());
                match request.send().await {
                    Ok(response) => {
                        let status = response.status().as_u16();
                        attempt.http_status = Some(status);
                        attempt.status = match status {
                            401 => "authentication_required",
                            403 => "access_denied",
                            404 | 405 => "not_found",
                            429 => "rate_limited",
                            200..=299 => "invalid_response",
                            _ => "rejected",
                        }
                        .into();
                        if status == 403 {
                            match super::failure::rejected(response).await {
                                super::DiscoveryFailure::CatalogueHttp {
                                    client_restricted: true,
                                    ..
                                } => {
                                    attempt.status = "client_restricted".into();
                                    *report.attempts.last_mut().unwrap() = attempt;
                                    return None;
                                }
                                super::DiscoveryFailure::CatalogueHttp {
                                    site_blocked: true,
                                    ..
                                } => {
                                    attempt.status = "site_access_denied".into();
                                    *report.attempts.last_mut().unwrap() = attempt;
                                    return None;
                                }
                                _ => {
                                    *report.attempts.last_mut().unwrap() = attempt;
                                    continue;
                                }
                            }
                        }
                        if (200..300).contains(&status) {
                            match read_json(response).await {
                                Ok(body) if super::failure::client_restricted_json(&body) => {
                                    attempt.status = "client_restricted".into();
                                    *report.attempts.last_mut().unwrap() = attempt;
                                    return None;
                                }
                                Ok(body) if registry::has_reply(protocol, &body) => {
                                    attempt.status = "supported".into();
                                    *report.attempts.last_mut().unwrap() = attempt;
                                    report.status = "supported".into();
                                    return Some(ProtocolCapability {
                                        protocol,
                                        api_base: base,
                                        verified_models: vec![(*model).clone()],
                                        failed_models: Vec::new(),
                                    });
                                }
                                Err(error)
                                    if error
                                        .downcast_ref::<rquest::Error>()
                                        .is_some_and(|e| e.is_timeout()) =>
                                {
                                    attempt.status = "timeout".into();
                                }
                                _ => {}
                            }
                        } else if matches!(status, 400 | 406 | 415 | 422)
                            && streaming::supports(protocol)
                        {
                            if matches!(
                                super::failure::rejected(response).await,
                                super::DiscoveryFailure::CatalogueHttp {
                                    client_restricted: true,
                                    ..
                                }
                            ) {
                                attempt.status = "client_restricted".into();
                                *report.attempts.last_mut().unwrap() = attempt;
                                return None;
                            }
                        }
                        let try_sse = streaming::supports(protocol)
                            && report.attempts.len() < 24
                            && streaming_budget > 0
                            && (matches!(status, 400 | 406 | 415 | 422)
                                || attempt.status == "invalid_response");
                        *report.attempts.last_mut().unwrap() = attempt;
                        if try_sse {
                            streaming_budget -= 1;
                            let stream_attempt =
                                probe_stream(client, &base, model, key, protocol).await;
                            let supported = stream_attempt.status == "supported";
                            let stop = matches!(
                                stream_attempt.status.as_str(),
                                "client_restricted" | "site_access_denied"
                            );
                            let denied_or_limited =
                                matches!(stream_attempt.http_status, Some(401 | 403 | 429));
                            report.attempts.push(stream_attempt);
                            if supported {
                                report.status = "supported".into();
                                return Some(ProtocolCapability {
                                    protocol,
                                    api_base: base,
                                    verified_models: vec![(*model).clone()],
                                    failed_models: Vec::new(),
                                });
                            }
                            // A mode fallback is not an authorization fallback.
                            if stop || denied_or_limited {
                                return None;
                            }
                        }
                        // Aggregators can return 401/403 for a model's upstream channel,
                        // even though the same account works with another catalogue model.
                        if matches!(status, 405 | 429) {
                            break;
                        }
                    }
                    Err(error) => {
                        attempt.status = "transport_error".into();
                        if error.is_timeout() {
                            attempt.status = "timeout".into();
                        }
                        *report.attempts.last_mut().unwrap() = attempt;
                        break;
                    }
                }
            }
        }
        None
    };
    let capability = operation.await;
    if capability.is_none() && report.attempts.iter().any(|a| a.status == "timeout") {
        report.status = "timeout".into();
    }
    (capability, report)
}

async fn probe_stream(
    client: &rquest::Client,
    base: &str,
    model: &str,
    key: &str,
    protocol: DiscoveredProtocol,
) -> ProbeAttempt {
    let (path, _) = registry::request(protocol, model);
    let endpoint = format!("{base}{path}");
    let request = streaming::request(client, &endpoint, protocol, model, key);
    let mut attempt = ProbeAttempt {
        endpoint,
        model: Some(model.to_owned()),
        status: "pending".into(),
        http_status: None,
        streaming: true,
    };
    match request.send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            attempt.http_status = Some(status);
            attempt.status = match status {
                401 => "authentication_required",
                403 => match super::failure::rejected(response).await {
                    super::DiscoveryFailure::CatalogueHttp {
                        client_restricted: true,
                        ..
                    } => "client_restricted",
                    super::DiscoveryFailure::CatalogueHttp {
                        site_blocked: true, ..
                    } => "site_access_denied",
                    _ => "access_denied",
                },
                404 | 405 => "not_found",
                429 => "rate_limited",
                200..=299 => match streaming::has_reply(response, protocol).await {
                    Ok(streaming::StreamEvidence::Supported) => "supported",
                    Ok(streaming::StreamEvidence::ClientRestricted) => "client_restricted",
                    Err(error)
                        if error
                            .downcast_ref::<rquest::Error>()
                            .is_some_and(|e| e.is_timeout()) =>
                    {
                        "timeout"
                    }
                    _ => "invalid_response",
                },
                _ => "rejected",
            }
            .into();
        }
        Err(error) => {
            attempt.status = if error.is_timeout() {
                "timeout"
            } else {
                "transport_error"
            }
            .into()
        }
    }
    attempt
}
