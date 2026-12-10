//! Preserve whether legacy multipart normalization discarded caller semantics.
//! Only the HTTP ingress sets this bit; it is never supplied in JSON or sent upstream.
tokio::task_local! { static LOSSY_MULTIPART: bool; }

pub(crate) async fn within<F: std::future::Future>(lossy: bool, future: F) -> F::Output {
    LOSSY_MULTIPART.scope(lossy, future).await
}

pub(crate) fn lossy_multipart() -> bool {
    LOSSY_MULTIPART.try_with(|v| *v).unwrap_or(false)
}
