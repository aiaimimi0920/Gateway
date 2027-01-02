//! Loopback response tests exercise the real parser, body bridge and decompression chain.
use super::*;
use http::{header, Method};
use std::io::Write;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn gzip(input: &[u8]) -> Vec<u8> {
    let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    writer.write_all(input).unwrap();
    writer.finish().unwrap()
}

async fn exchange(method: Method, status: u16, headers: &str, body: Vec<u8>) -> rquest::Response {
    exchange_observed(method, status, headers, body, None).await
}

async fn exchange_observed(
    method: Method,
    status: u16,
    headers: &str,
    body: Vec<u8>,
    observer: Option<ResponseObserver>,
) -> rquest::Response {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let head = format!("HTTP/1.1 {status} Test\r\n{headers}Connection: close\r\n\r\n");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut incoming = Vec::new();
        while !incoming.ends_with(b"\r\n\r\n") {
            assert!(incoming.len() < 16384);
            incoming.push(stream.read_u8().await.unwrap());
        }
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.write_all(&body).await.unwrap();
    });
    // Test-only no-proxy selection; do not mutate process-wide proxy variables.
    let mut client = Client::new(None, true).unwrap();
    client.proxies = Matcher::builder().build();
    let mut request = rquest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .request(method, format!("http://{address}/"))
        .build()
        .unwrap();
    if let Some(observer) = observer {
        request.extensions_mut().insert(observer);
    }
    let response = client.send(request, Duration::from_secs(5)).await.unwrap();
    server.await.unwrap();
    response
}

#[tokio::test]
async fn counts_received_bytes_only_when_read_before_decompression() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    for (encoding, encoded) in [("gzip", true), ("identity", false)] {
        for read in [true, false] {
            let data = b"response stream".repeat(1500);
            let body = if encoded { gzip(&data) } else { data.clone() };
            let sent = body.len();
            let bytes = Arc::new(AtomicUsize::new(0));
            let observed = bytes.clone();
            let observer = ResponseObserver::new(move |coding, size| {
                assert_eq!(coding, encoding);
                observed.fetch_add(size, Ordering::Relaxed);
            });
            let response = exchange_observed(
                Method::GET,
                200,
                &format!("Content-Encoding: {encoding}\r\n"),
                body,
                Some(observer),
            )
            .await;
            assert_eq!(bytes.load(Ordering::Relaxed), 0);
            if read {
                assert_eq!(&response.bytes().await.unwrap()[..], &data);
            } else {
                drop(response);
            }
            assert_eq!(bytes.load(Ordering::Relaxed), if read { sent } else { 0 });
        }
    }
}

#[tokio::test]
async fn no_body_responses_preserve_representation_metadata() {
    for (method, status) in [(Method::HEAD, 200), (Method::GET, 304), (Method::GET, 204)] {
        let response = exchange(method, status, "Content-Encoding: gzip\r\n", Vec::new()).await;
        assert_eq!(
            response.headers().get(header::CONTENT_ENCODING).unwrap(),
            "gzip"
        );
        assert!(response.bytes().await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn repeated_encoding_fields_decode_in_reverse_order() {
    let response = exchange(
        Method::GET,
        200,
        "Content-Encoding: gzip\r\nContent-Encoding: gzip\r\n",
        gzip(&gzip(b"layered")),
    )
    .await;
    assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
    assert_eq!(&response.bytes().await.unwrap()[..], b"layered");
}

#[tokio::test]
async fn gzip_decodes_all_members() {
    let mut body = gzip(b"first");
    body.extend(gzip(b"second"));
    let response = exchange(Method::GET, 200, "Content-Encoding: gzip\r\n", body).await;
    assert_eq!(&response.bytes().await.unwrap()[..], b"firstsecond");
}

#[tokio::test]
async fn unknown_encoding_keeps_entire_chain_opaque() {
    let body = gzip(b"opaque");
    let response = exchange(
        Method::GET,
        200,
        "Content-Encoding: gzip\r\nContent-Encoding: future-encoding\r\n",
        body.clone(),
    )
    .await;
    assert_eq!(
        response
            .headers()
            .get_all(header::CONTENT_ENCODING)
            .iter()
            .count(),
        2
    );
    assert_eq!(&response.bytes().await.unwrap()[..], body);
}
