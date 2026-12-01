use super::*;
use crate::protocol::stream_error::ProtocolStreamError;
use futures::StreamExt;

/// 传输层只需能从协议错误转换；测试用不可达的占位错误。
#[derive(Clone, Debug)]
pub(crate) struct FakeError;

impl From<ProtocolStreamError> for FakeError {
    fn from(_: ProtocolStreamError) -> Self {
        FakeError
    }
}

fn boxed(chunks: Vec<Vec<u8>>) -> BoxByteStream<FakeError> {
    let items: Vec<Result<Bytes, FakeError>> = chunks
        .into_iter()
        .map(|chunk| Ok(Bytes::from(chunk)))
        .collect();
    Box::pin(futures::stream::iter(items))
}

async fn collect(stream: BoxByteStream<FakeError>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut stream = stream;
    while let Some(chunk) = stream.next().await {
        out.extend_from_slice(&chunk.expect("no transport error"));
    }
    out
}

fn chat_table() -> ToolRenames {
    let mut table = ToolRenames::default();
    table.add("lookup_weather");
    table
}

/// 复用生产别名函数，避免测试自己拼出不一致的别名。
fn alias_of(client: &str) -> String {
    let mut table = ToolRenames::default();
    table.add(client)
}

fn chat_frame(alias: &str) -> String {
    format!(
        "data: {{\"choices\":[{{\"delta\":{{\"tool_calls\":[{{\"function\":{{\"name\":\"{alias}\"}}}}]}}}}]}}\n\n"
    )
}

#[tokio::test]
async fn empty_table_returns_stream_untouched() {
    let input = b"data: {}\n\n".to_vec();
    let mut stream = restore(
        boxed(vec![input.clone()]),
        Wire::Chat,
        ToolRenames::default(),
    );
    let chunk = stream.next().await.expect("one chunk").expect("ok");
    assert_eq!(&chunk[..], input.as_slice());
}

#[tokio::test]
async fn chat_tool_name_is_restored_across_chunks() {
    let frame = chat_frame(&alias_of("lookup_weather"));
    let split = frame.len() / 2;
    let out = collect(restore(
        boxed(vec![
            frame.as_bytes()[..split].to_vec(),
            frame.as_bytes()[split..].to_vec(),
        ]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\"name\":\"lookup_weather\""), "{text}");
    assert!(text.ends_with("\n\n"), "{text:?}");
}

#[tokio::test]
async fn non_tool_frame_and_done_marker_are_byte_identical() {
    let input = b"event: message\ndata: {\"choices\":[]}\n\ndata: [DONE]\n\n".to_vec();
    let out = collect(restore(
        boxed(vec![input.clone()]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    assert_eq!(out, input);
}

#[tokio::test]
async fn crlf_event_line_is_preserved_while_data_frame_rewrites() {
    let frame = format!(
        "event: x\r\ndata: {{\"choices\":[{{\"message\":{{\"tool_calls\":[{{\"function\":{{\"name\":\"{}\"}}}}]}}}}]}}\r\n\r\n",
        alias_of("lookup_weather")
    );
    let out = collect(restore(
        boxed(vec![frame.into_bytes()]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with("event: x\r\n"), "{text:?}");
    assert!(text.contains("\"name\":\"lookup_weather\""), "{text}");
}

#[tokio::test]
async fn eof_flushes_unterminated_residue() {
    // 上游在帧中间断开：既没有空行结束，也没有行尾；字节必须原样补齐输出。
    let input = b"data: {\"choices\":[]}".to_vec();
    let out = collect(restore(
        boxed(vec![input.clone()]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    assert_eq!(out, input);
}

#[tokio::test]
async fn messages_tool_use_block_restores() {
    let mut table = ToolRenames::default();
    let alias = table.add("lookup_weather");
    let frame = format!(
        "data: {{\"type\":\"content_block_start\",\"content_block\":{{\"type\":\"tool_use\",\"name\":\"{alias}\"}}}}\n\n"
    );
    let out = collect(restore(
        boxed(vec![frame.into_bytes()]),
        Wire::Messages,
        table,
    ))
    .await;
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\"name\":\"lookup_weather\""), "{text}");
}

#[tokio::test]
async fn frames_larger_than_the_cap_are_flushed_verbatim() {
    // 超过单帧上限的不解析帧必须原样透传，不能因上限而丢数据。
    let mut frame = b"data: ".to_vec();
    frame.resize(
        crate::protocol::opencode::free_tier::stream::MAX_FRAME_BYTES + 1024,
        b'x',
    );
    frame.extend_from_slice(b"\n\n");
    let out = collect(restore(
        boxed(vec![frame.clone()]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    assert_eq!(out, frame);
}

#[tokio::test]
async fn untouched_bytes_keep_order_across_chunks_eof_and_transport_error() {
    let input = b"data:{}\r\n: comment\r\nid: 7\r\n\r\ndata: [DONE]\n:partial";
    let out = collect(restore(
        boxed(input.chunks(1).map(|p| p.to_vec()).collect()),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    assert_eq!(out, input);
    let source =
        futures::stream::iter([Ok(Bytes::from_static(b"data:{}\n:partial")), Err(FakeError)]);
    let mut stream = restore(Box::pin(source), Wire::Chat, chat_table());
    assert_eq!(
        stream.next().await.unwrap().unwrap().as_ref(),
        b"data:{}\n:partial"
    );
    assert!(stream.next().await.unwrap().is_err());
    assert!(stream.next().await.is_none());
}

#[tokio::test]
async fn oversized_unfinished_frames_emit_before_eof_then_resume_rewriting() {
    for fill in [b'x', b'\n'] {
        let mut block = vec![b'x'; 65536];
        if fill == b'\n' {
            for byte in block.iter_mut().skip(127).step_by(128) {
                *byte = fill;
            }
        }
        let block = Bytes::from(block);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<Bytes, FakeError>>();
        let source = futures::stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|item| (item, rx))
        });
        let mut stream = restore(Box::pin(source), Wire::Chat, chat_table());
        for _ in 0..MAX_FRAME_BYTES / block.len() {
            tx.send(Ok(block.clone())).unwrap();
        }
        tx.send(Ok(Bytes::from_static(b"tail"))).unwrap();
        let first = tokio::time::timeout(std::time::Duration::from_secs(8), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(first.len(), MAX_FRAME_BYTES);
        assert!(first.chunks(block.len()).all(|part| part == block.as_ref()));
        assert_eq!(stream.next().await.unwrap().unwrap().as_ref(), b"tail");
        tx.send(Ok(Bytes::from_static(b"\r\n\r"))).unwrap();
        tx.send(Ok(Bytes::from(format!(
            "\n{}",
            chat_frame(&alias_of("lookup_weather"))
        ))))
        .unwrap();
        drop(tx);
        assert_eq!(
            collect(stream).await,
            format!("\r\n\r\n{}", chat_frame("lookup_weather")).as_bytes()
        );
    }
}
