//! Follow native same-origin redirects without granting arbitrary upstream egress.
tokio::task_local! {
    static REDIRECT_OBSERVED: std::cell::Cell<bool>;
    static ENCODED: bool;
}
#[derive(Clone, Copy)]
pub(crate) struct FollowedRedirect;

/// Scope evidence to this send, not the pooled client or a thread shared by tasks.
pub(crate) async fn send(
    builder: reqwest::RequestBuilder,
    provider: &str,
) -> Result<reqwest::Response, crate::error::GatewayError> {
    let encoded = builder
        .try_clone()
        .and_then(|b| b.build().ok())
        .is_some_and(|r| r.headers().contains_key(reqwest::header::CONTENT_ENCODING));
    ENCODED
        .scope(
            encoded,
            REDIRECT_OBSERVED.scope(std::cell::Cell::new(false), async {
                let mut response = crate::pipeline::perf::receive(builder.send())
                    .await
                    .map_err(|error| {
                        crate::error::classify_native_send_error(
                            error,
                            provider,
                            !REDIRECT_OBSERVED.with(|seen| seen.get()),
                        )
                    })?;
                if REDIRECT_OBSERVED.with(|seen| seen.get()) {
                    response.extensions_mut().insert(FollowedRedirect);
                }
                Ok(response)
            }),
        )
        .await
}

pub(super) fn policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if ENCODED.try_with(|v| *v).unwrap_or_default() {
            return attempt.stop();
        }
        if attempt.previous().len() >= 10 {
            return attempt.error("native redirect limit reached");
        }
        // The configured provider remains the authority. A redirect cannot switch
        // host/port/scheme, leak explicit headers, or downgrade HTTPS to HTTP.
        match attempt.previous().first() {
            // Even a same-origin 307 could otherwise post a compact window to create.
            Some(original) if original.path().ends_with("/responses/compact") => attempt.stop(),
            Some(original) if original.origin() == attempt.url().origin() => {
                let _ = REDIRECT_OBSERVED.try_with(|seen| seen.set(true));
                crate::traffic::native::redirect(attempt.status().as_u16());
                attempt.follow()
            }
            _ => attempt.stop(),
        }
    })
}

#[cfg(test)]
#[path = "native_connect_tests.rs"]
mod connect_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::StatusCode, response::Redirect, routing::post, Router};

    #[tokio::test]
    async fn native_redirect_retains_post_body_and_stays_on_configured_origin() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let foreign = format!("http://{}/forbidden", other.local_addr().unwrap());
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let app = Router::new()
                .route(
                    "/v1/responses/compact",
                    post(|| async { Redirect::temporary("/finish") }),
                )
                .route("/start", post(|| async { Redirect::temporary("/finish") }))
                .route("/finish", post(|body: String| async move { body }))
                .route(
                    "/foreign",
                    post(move || {
                        let foreign = foreign.clone();
                        async move { Redirect::temporary(&foreign) }
                    }),
                )
                .route("/loop", post(|| async { Redirect::temporary("/loop") }));
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = stopped.await;
                })
                .await
                .unwrap();
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(policy())
            .build()
            .unwrap();
        let response = client
            .post(format!("http://{address}/start"))
            .body("original body")
            .send()
            .await
            .unwrap();
        let status = response.status();
        let body = response.text().await.unwrap();
        let compact = client
            .post(format!("http://{address}/v1/responses/compact"))
            .body("compact")
            .send()
            .await
            .unwrap();
        assert_eq!(compact.status(), StatusCode::TEMPORARY_REDIRECT);
        let blocked = client
            .post(format!("http://{address}/foreign"))
            .send()
            .await
            .unwrap()
            .status();
        let foreign_request =
            tokio::time::timeout(std::time::Duration::from_millis(50), other.accept()).await;
        let looping = client.post(format!("http://{address}/loop")).send().await;
        drop(client);
        let _ = stop.send(());
        task.await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "original body");
        assert_eq!(blocked, StatusCode::TEMPORARY_REDIRECT);
        assert!(foreign_request.is_err(), "cross-origin egress was allowed");
        assert!(looping.unwrap_err().is_redirect());
    }
}
