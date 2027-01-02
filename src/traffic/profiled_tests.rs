//! Real client sockets and coding layers, no account or external service.
use super::*;
use crate::{routing::config::RouteConfigStore, traffic::Meter};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

#[path = "../../tests/console_contract_support/mod.rs"]
mod support;

fn meter() -> Meter {
    let state = support::build_state(Arc::new(RouteConfigStore::new()), None);
    Meter::new(&state, "http")
}

fn client() -> rquest::Client {
    rquest::Client::builder().no_proxy().build().unwrap()
}

async fn peer(
    payload: Vec<u8>,
    coding: &'static str,
    stall: bool,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let job = tokio::spawn(async move {
        let (mut socket, _) = timeout(Duration::from_secs(5), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut data = vec![];
        while !data.ends_with(b"\r\n\r\n") {
            assert!(data.len() < 16384);
            data.push(socket.read_u8().await.unwrap());
        }
        let headers = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: {coding}\r\nConnection: close\r\n\r\n", payload.len());
        socket.write_all(headers.as_bytes()).await.unwrap();
        if stall {
            socket.write_all(&payload[..2]).await.unwrap();
            // Deliberately leave a partial codec header on the wire until drop.
            let _ = timeout(Duration::from_secs(5), socket.read_u8())
                .await
                .unwrap();
        } else {
            socket.write_all(&payload).await.unwrap();
        }
        String::from_utf8(data).unwrap().to_ascii_lowercase()
    });
    (url, job)
}

#[tokio::test]
async fn profiled_wire_preserves_negotiation_range_and_opaque_entities() {
    use rquest::IntoEmulation;
    let profile = rquest_util::Emulation::Chrome136.into_emulation();
    assert!(!profile.headers.contains_key(header::ACCEPT_ENCODING));
    let client = client();
    for (custom, range) in [(None, false), (Some("br"), false), (Some("gzip"), true)] {
        let run = |accounting: bool| {
            let client = client.clone();
            async move {
                let meter = meter();
                let (url, job) = peer(vec![1, 2, 3], "opaque", false).await;
                let mut builder = client.get(&url);
                if let Some(value) = custom {
                    builder = builder.header(header::ACCEPT_ENCODING, value);
                }
                if range {
                    builder = builder.header(header::RANGE, "bytes=0-2");
                }
                let response = if accounting {
                    meter.scope(send(builder, Budget::Managed)).await.unwrap()
                } else {
                    builder.send().await.unwrap()
                };
                assert_eq!(response.uri().to_string(), url);
                assert_eq!(response.headers()[header::CONTENT_ENCODING], "opaque");
                assert_eq!(response.headers()[header::CONTENT_LENGTH], "3");
                assert_eq!(&response.bytes().await.unwrap()[..], &[1, 2, 3]);
                let request = job.await.unwrap();
                if accounting {
                    let r = meter.0.report.lock();
                    let hop = &r.attempts[0];
                    assert_eq!(hop.response_encoding, "other");
                    assert_eq!(
                        (hop.response_wire_bytes, hop.response_observed_bytes),
                        (3, 3)
                    );
                }
                request
                    .lines()
                    .filter(|l| !l.starts_with("host:"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        };
        let actual = run(true).await;
        assert_eq!(actual, run(false).await);
        if range {
            assert!(actual.contains("accept-encoding: identity"));
        }
    }
}

#[tokio::test]
async fn profiled_drop_never_drains_an_ignored_response() {
    for coding in ["zstd", "identity"] {
        let meter = meter();
        let bytes = if coding == "zstd" {
            zstd::bulk::compress(b"test", 1).unwrap()
        } else {
            b"test".to_vec()
        };
        let (url, job) = peer(bytes, coding, false).await;
        let response = meter
            .scope(send(client().get(url), Budget::Managed))
            .await
            .unwrap();
        job.await.unwrap();
        drop(response);
        let r = meter.0.report.lock();
        let hop = &r.attempts[0];
        assert_eq!(
            (hop.response_wire_bytes, hop.response_observed_bytes),
            (0, 0)
        );
        assert_eq!(hop.response_encoding, coding);
    }
}

#[tokio::test]
async fn profiled_stall_keeps_decoded_deadline_and_partial_wire_count() {
    let d = Duration::from_millis(300);
    for budget in [Budget::Total(d), Budget::Idle(d)] {
        let meter = meter();
        let compressed = zstd::bulk::compress(b"test", 1).unwrap();
        let (url, job) = peer(compressed, "zstd", true).await;
        let request = client().get(url).timeout(Duration::from_secs(8));
        let response = meter.scope(send(request, budget)).await.unwrap();
        assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
        let error = timeout(Duration::from_secs(3), response.bytes())
            .await
            .unwrap()
            .unwrap_err();
        assert!(error.is_timeout());
        job.await.unwrap();
        let r = meter.0.report.lock();
        let hop = &r.attempts[0];
        assert_eq!(hop.response_encoding, "zstd");
        assert_eq!(
            (hop.response_wire_bytes, hop.response_observed_bytes),
            (2, 0)
        );
    }
}

#[cfg(feature = "cpa-rust-transport")]
#[tokio::test]
async fn profiled_cpa_counts_only_original_bytes_before_stacked_decoding() {
    use gateway_cpa_http_transport::{Client, Profile};
    use hyper_util::client::proxy::matcher::Matcher;
    let meter = meter();
    let original = "模型输出".repeat(4096);
    let once = zstd::bulk::compress(original.as_bytes(), 1).unwrap();
    let twice = zstd::bulk::compress(&once, 1).unwrap();
    let len = twice.len() as u64;
    let (url, job) = peer(twice, "zstd, zstd", false).await;
    let mut request = client().get(url).build().unwrap();
    let attempt = meter.scope(async { cpa(&mut request) }).await;
    let transport =
        Client::with_profile_and_proxy(Profile::Cpa, None, true, Matcher::builder().build())
            .unwrap();
    let response = transport
        .send(request, Duration::from_secs(5))
        .await
        .unwrap();
    let response = cpa_response(response, attempt);
    assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
    assert_eq!(response.bytes().await.unwrap(), original.as_bytes());
    job.await.unwrap();
    let r = meter.0.report.lock();
    let hop = &r.attempts[0];
    assert_eq!(hop.response_wire_bytes, len);
    assert_eq!(hop.response_observed_bytes, original.len() as u64);
    assert_eq!(hop.response_encoding, "stacked");
    assert_eq!(hop.status, Some(200));
}
