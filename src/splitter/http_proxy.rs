use super::{
    ManagedWorker, SplitterManager, WorkerRequestLease, SPLITTER_RELOAD_PATH, SPLITTER_STATUS_PATH,
};
use anyhow::anyhow;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{
    CONNECTION, CONTENT_LENGTH, HOST, PROXY_AUTHENTICATE, PROXY_AUTHORIZATION, TE, TRAILER,
    TRANSFER_ENCODING, UPGRADE,
};
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures::StreamExt;
use http_body::Body as _;
pub(super) async fn ensure_worker_available(
    State(manager): State<SplitterManager>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if path == "/healthz"
        || path == "/readyz"
        || path == SPLITTER_STATUS_PATH
        || path == SPLITTER_RELOAD_PATH
    {
        return next.run(request).await;
    }

    if manager.routing_worker().is_none() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error": {
                    "message": "Gateway splitter has no available worker",
                    "code": "gateway_splitter_unavailable",
                }
            })),
        )
            .into_response();
    }

    next.run(request).await
}

pub(super) async fn proxy_request(
    State(manager): State<SplitterManager>,
    request: Request<Body>,
) -> impl IntoResponse {
    let worker = match manager.routing_worker() {
        Some(worker) => worker,
        None => {
            manager.reconcile_worker_processes().await;
            let Some(worker) = manager.routing_worker() else {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    Json(serde_json::json!({
                        "error": {
                            "message": "Gateway splitter has no available worker",
                            "code": "gateway_splitter_unavailable",
                        }
                    })),
                )
                    .into_response();
            };
            worker
        }
    };
    let Some(lease) = worker.try_acquire_lease() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error": {
                    "message": "Gateway splitter worker entered drain before request admission",
                    "code": "gateway_splitter_unavailable",
                }
            })),
        )
            .into_response();
    };

    let max_body_bytes = manager.max_request_body_bytes();
    let (parts, body) = request.into_parts();
    if let Some(declared_len) = parts
        .headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<usize>().ok())
    {
        if declared_len > max_body_bytes {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(serde_json::json!({
                    "error": {
                        "message": format!(
                            "Request body too large: content-length {} exceeds limit {}",
                            declared_len, max_body_bytes
                        ),
                        "code": "request_too_large",
                    }
                })),
            )
                .into_response();
        }
    }

    let request_body = if body.is_end_stream() {
        rquest::Body::default()
    } else {
        let mut total_bytes = 0usize;
        let data_stream = body.into_data_stream().map(move |chunk| match chunk {
            Ok(bytes) => {
                total_bytes = total_bytes.saturating_add(bytes.len());
                if total_bytes > max_body_bytes {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("request body exceeded limit of {} bytes", max_body_bytes),
                    ))
                } else {
                    Ok(bytes)
                }
            }
            Err(error) => Err(std::io::Error::other(error)),
        });
        rquest::Body::wrap_stream(data_stream)
    };

    match send_request_to_worker(&manager, worker.as_ref(), &parts, request_body, lease).await {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(
                worker_id = %worker.id,
                ?error,
                "Failed to proxy request to active worker"
            );
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "error": {
                        "message": error.to_string(),
                        "code": "gateway_splitter_proxy_failed",
                    }
                })),
            )
                .into_response()
        }
    }
}

async fn send_request_to_worker(
    manager: &SplitterManager,
    worker: &ManagedWorker,
    parts: &axum::http::request::Parts,
    request_body: rquest::Body,
    lease: WorkerRequestLease,
) -> anyhow::Result<Response<Body>> {
    let target = format!(
        "{}{}",
        worker.base_url,
        parts
            .uri
            .path_and_query()
            .map(|value| value.as_str())
            .unwrap_or("/")
    );

    let mut builder = manager
        .inner
        .proxy_client
        .request(parts.method.clone(), target);
    for (name, value) in &parts.headers {
        if !is_hop_by_hop_header(name) {
            builder = builder.header(name, value.clone());
        }
    }
    builder = builder.header("x-gateway-splitter-worker-id", worker.id.as_str());
    builder = builder.body(request_body);

    let upstream = match builder.send().await {
        Ok(response) => response,
        Err(error) => {
            if error.is_connect() || !worker.status.read().can_receive_traffic() {
                manager.reconcile_worker_processes().await;
            }
            return Err(error.into());
        }
    };
    let status = upstream.status();
    let upstream_headers = upstream.headers().clone();
    let stream = Box::pin(upstream.bytes_stream());
    let stream = futures::stream::unfold((stream, lease), |(mut stream, lease)| async move {
        stream.next().await.map(|item| {
            (
                item.map_err(|error| std::io::Error::other(error.to_string())),
                (stream, lease),
            )
        })
    });

    let mut response = Response::builder()
        .status(status)
        .body(Body::from_stream(stream))
        .map_err(|error| anyhow!("failed to build worker response: {}", error))?;

    for (name, value) in &upstream_headers {
        if !is_hop_by_hop_header(name) {
            response.headers_mut().append(name, value.clone());
        }
    }
    response.headers_mut().insert(
        HeaderName::from_static("x-gateway-splitter-worker-id"),
        HeaderValue::from_str(worker.id.as_str())
            .unwrap_or_else(|_| HeaderValue::from_static("unknown")),
    );

    Ok(response)
}

pub(super) fn is_hop_by_hop_header(name: &HeaderName) -> bool {
    matches!(
        *name,
        CONNECTION
            | HOST
            | PROXY_AUTHENTICATE
            | PROXY_AUTHORIZATION
            | TE
            | TRAILER
            | TRANSFER_ENCODING
            | UPGRADE
    )
}
