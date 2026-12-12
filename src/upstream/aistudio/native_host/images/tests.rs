use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[test]
fn only_exact_https_authorities_are_accepted() {
    for host in [
        "aistudio.google.com",
        "www.google.com",
        "www.gstatic.com",
        "ssl.gstatic.com",
    ] {
        assert!(target(&format!("https://{host}/a.png?v=2")).is_some());
    }
    for raw in [
        "http://www.google.com",
        "https://www.google.com:443/a",
        "https://@www.google.com",
        "https://www.google.com./",
        "https://www.google.com.invalid/",
        "https://%77ww.google.com/",
        "https://www.google.com\\@other/",
        "https://www.google.com/#fragment",
        "https://www.google.com/a\r\n",
        "https://127.0.0.1/",
        "https://user:pass@www.google.com/",
    ] {
        assert!(target(raw).is_none());
    }
}

async fn fixture(status: u16, mime: &str, body: usize, chunked: bool) -> bool {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/image", listener.local_addr().unwrap())).unwrap();
    let extra = if chunked {
        "Transfer-Encoding: chunked".to_owned()
    } else {
        format!("Content-Length: {body}")
    };
    let headers = format!("HTTP/1.1 {status} Test\r\nContent-Type: {mime}\r\n{extra}\r\nLocation: /again\r\nConnection: close\r\n\r\n");
    let server = async {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            assert!(request.len() < 4096);
            request.push(socket.read_u8().await.unwrap());
        }
        let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
        assert!(request.starts_with("get /image http/1.1"));
        assert!(!request.contains("cookie:") && !request.contains("authorization:"));
        socket.write_all(headers.as_bytes()).await.unwrap();
        if chunked {
            socket
                .write_all(format!("{body:x}\r\n").as_bytes())
                .await
                .unwrap();
        }
        if socket.write_all(&vec![7; body]).await.is_ok() && chunked {
            let _ = socket.write_all(b"\r\n0\r\n\r\n").await;
        }
        drop(socket);
        assert!(timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err());
    };
    let client = rquest::Client::builder().no_proxy().build().unwrap();
    let (_, found) = tokio::join!(server, probe(client, url));
    found
}

#[tokio::test]
async fn checks_status_type_and_streamed_limit_without_redirects_or_credentials() {
    assert!(fixture(200, "image/png", LIMIT, false).await);
    assert!(fixture(200, "image/jpeg", 2, true).await);
    assert!(!fixture(200, "image/png", LIMIT + 1, true).await);
    assert!(!fixture(200, "image/png", 0, false).await);
    assert!(!fixture(200, "text/plain", 10, false).await);
    assert!(!fixture(302, "image/png", 2, false).await);
}
