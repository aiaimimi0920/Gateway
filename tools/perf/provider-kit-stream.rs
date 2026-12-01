//! Standalone probe of the actual provider-kit decoder, not a Gateway server.
#[path = "../../crates/gateway-provider-kit/src/sse.rs"]
mod sse;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

fn main() {
    let port: u16 = std::env::args().nth(1).unwrap().parse().unwrap();
    assert_ne!(port, 4200);
    let mut socket = None;
    for i in 0..96 {
        let start = Instant::now();
        // A fresh socket every eight requests; all other requests reuse it.
        if i % 8 == 0 {
            let tcp =
                TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(5))
                    .unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            tcp.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            socket = Some(BufReader::new(tcp));
        }
        let reader = socket.as_mut().unwrap();
        reader
            .get_mut()
            .write_all(b"GET /fixture HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.starts_with("HTTP/1.1 200 "));
        let mut length = None;
        loop {
            line.clear();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
            if let Some(size) = line.strip_prefix("Content-Length: ") {
                length = Some(size.trim().parse::<usize>().unwrap());
            }
        }
        let mut remaining = length.unwrap();
        assert_eq!(remaining, 65536 + 8 + 14);
        let mut decoder = sse::BoundedSseDecoder::new(128 * 1024);
        let mut first = None;
        let mut count = 0;
        let mut buf = [0; 128];
        while remaining != 0 {
            let take = buf.len().min(remaining);
            reader.read_exact(&mut buf[..take]).unwrap();
            remaining -= take;
            for frame in decoder.push_chunk(&buf[..take]).unwrap() {
                if count == 0 {
                    first = Some(start.elapsed().as_nanos());
                    assert_eq!(frame.data.len(), 65536);
                    assert!(frame.data.bytes().all(|b| b == b'x'));
                } else {
                    assert_eq!(frame.data, "[DONE]");
                }
                count += 1;
            }
        }
        assert!(decoder.finish().unwrap().is_none());
        assert_eq!(count, 2);
        println!("{i} {} {}", first.unwrap(), start.elapsed().as_nanos());
    }
}
