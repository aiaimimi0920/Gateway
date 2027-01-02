//! Native Responses uses a reusable reqwest entity. Retain redirect semantics
//! and attach counters to the response itself before it leaves the send task.
use super::{body::encoding, Attempt};
use crate::error::GatewayError;
use std::cell::RefCell;

#[derive(Clone, Copy, Default)]
pub(crate) struct Entity {
    pub decoded: Option<u64>,
    pub compression_us: u64,
    pub incremental: bool,
}

struct Upload {
    attempt: Attempt,
    len: u64,
    entity: Entity,
    encoding: &'static str,
}

impl Upload {
    fn submitted(&self) {
        self.attempt.request(
            self.len,
            self.entity.decoded.unwrap_or(self.len),
            self.encoding,
            self.entity.incremental,
            self.entity.compression_us,
        );
    }
}

tokio::task_local! { static UPLOAD: RefCell<Upload>; }

/// reqwest follows redirects inside a single adapter call. Intermediate
/// response bodies are not exposed by the client, so flag the partial reading.
pub(crate) fn redirect(status: u16) {
    let _ = UPLOAD.try_with(|upload| {
        let mut u = upload.borrow_mut();
        u.attempt.status(status, "unknown", false);
        u.attempt.incomplete();
        if let Some(next) = Attempt::begin("http") {
            u.attempt = next;
            if !matches!(status, 307 | 308) {
                u.len = 0;
                u.entity = Entity::default();
                u.encoding = "identity";
            }
            u.submitted();
        }
    });
}

pub(crate) async fn send(
    builder: reqwest::RequestBuilder,
    entity: Entity,
    send: impl AsyncFnOnce(reqwest::RequestBuilder) -> Result<reqwest::Response, GatewayError>,
) -> Result<reqwest::Response, GatewayError> {
    let Some(attempt) = Attempt::begin("http") else {
        return send(builder).await;
    };
    let Some(request) = builder.try_clone().and_then(|b| b.build().ok()) else {
        attempt.incomplete();
        return send(builder).await;
    };
    let len = request
        .body()
        .and_then(|b| b.as_bytes())
        .map_or(0, |b| b.len() as u64);
    let upload = Upload {
        attempt,
        len,
        entity,
        encoding: encoding(request.headers()),
    };
    drop(request);
    upload.submitted();
    UPLOAD
        .scope(RefCell::new(upload), async {
            let result = send(builder).await;
            let attempt = UPLOAD.with(|u| u.borrow().attempt.clone());
            match result {
                Ok(mut response) => {
                    attempt.headers(response.status().as_u16(), response.headers());
                    response.extensions_mut().insert(attempt);
                    Ok(response)
                }
                Err(error) => {
                    if error
                        .native_transport
                        .as_ref()
                        .is_some_and(|e| e.safe_to_retry())
                    {
                        // Proven pre-origin connect failure, no POST could be sent.
                        UPLOAD.with(|u| {
                            let u = u.borrow();
                            attempt.update(|a| {
                                a.request_wire_bytes -= u.len;
                                a.request_decoded_bytes -= u.entity.decoded.unwrap_or(u.len);
                                a.zstd -= u64::from(u.encoding == "zstd" && u.len > 0);
                                if a.count == 1 {
                                    a.incremental = false;
                                }
                            });
                        });
                    } else {
                        attempt.incomplete();
                    }
                    Err(error)
                }
            }
        })
        .await
}
