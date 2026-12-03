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
        "data: {{\"choices\":[{{\"index\":0,\"delta\":{{\"tool_calls\":[{{\"index\":0,\"function\":{{\"name\":\"{alias}\"}}}}]}}}}]}}\n\n"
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
async fn stream_leading_bom_is_preserved_when_restoring_tool_name() {
    let mut tail = vec![UTF8_BOM[2]];
    tail.extend_from_slice(chat_frame(&alias_of("lookup_weather")).as_bytes());
    let out = collect(restore(
        boxed(vec![UTF8_BOM[..2].to_vec(), tail]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    let text = std::str::from_utf8(out.strip_prefix(UTF8_BOM).unwrap()).unwrap();
    assert!(text.contains("\"name\":\"lookup_weather\"") && text.ends_with("\n\n"));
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
        "event: x\r\ndata: {{\"choices\":[{{\"index\":0,\"message\":{{\"tool_calls\":[{{\"index\":0,\"function\":{{\"name\":\"{}\"}}}}]}}}}]}}\r\n\r\n",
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
async fn eof_never_publishes_unvalidated_residue() {
    let input = b"data: {\"choices\":[]}".to_vec();
    let mut stream = restore(boxed(vec![input.clone()]), Wire::Chat, chat_table());
    assert!(stream.next().await.unwrap().is_err());
    assert!(stream.next().await.is_none());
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
async fn frames_larger_than_the_cap_fail_before_publication() {
    let mut frame = b"data: ".to_vec();
    frame.resize(
        crate::protocol::opencode::free_tier::stream::MAX_FRAME_BYTES + 1024,
        b'x',
    );
    frame.extend_from_slice(b"\n\n");
    let mut stream = restore(boxed(vec![frame.clone()]), Wire::Chat, chat_table());
    assert!(stream.next().await.unwrap().is_err());
    assert!(stream.next().await.is_none());
}

#[tokio::test]
async fn untouched_bytes_keep_order_across_chunks_eof_and_transport_error() {
    let input = b"data:{}\r\n: comment\r\nid: 7\r\n\r\ndata: [DONE]\n\n";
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
    assert!(stream.next().await.unwrap().is_err());
    assert!(stream.next().await.is_none());
}

#[tokio::test]
async fn oversized_unfinished_frames_cancel_the_source_without_passthrough() {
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
            .unwrap();
        assert!(first.is_err());
        assert!(stream.next().await.is_none());
        assert!(tx.is_closed());
    }
}

#[tokio::test]
async fn unknown_tools_fail_with_empty_or_nonempty_tables_and_do_not_emit_tail() {
    for table in [ToolRenames::default(), chat_table()] {
        for (wire, frame) in [
            (Wire::Chat, chat_frame("read")),
            (Wire::Responses, "data: {\"type\":\"response.output_item.added\",\"item\":{\"type\":\"function_call\",\"name\":\"shell\",\"id\":\"fc_1\"}}\n\n".into()),
            (Wire::Messages, "data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"tool_use\",\"name\":\"skill\"}}\n\n".into()),
        ] {
            let mut stream = restore(boxed(vec![format!("{frame}data: [DONE]\n\n").into_bytes()]), wire, table.clone());
            assert!(stream.next().await.unwrap().is_err());
            assert!(stream.next().await.is_none());
        }
    }
}

#[tokio::test]
async fn escaped_keys_duplicate_keys_and_incomplete_aliases_cannot_bypass_validation() {
    for frame in [
        r#"data: {"choices":[{"index":0,"delta":{"tool_\u0063alls":[{"index":0,"function":{"na\u006de":"read"}}]}}]}"#.to_owned(),
        r#"data: {"choices":[],"choices":[{"delta":{"tool_calls":[{"function":{"name":"read"}}]}}]}"#.to_owned(),
        chat_frame("mcp_"),
    ] {
        let mut stream = restore(boxed(vec![format!("{frame}\n\n").into_bytes()]), Wire::Chat, chat_table());
        assert!(stream.next().await.unwrap().is_err());
        assert!(stream.next().await.is_none());
    }
}

#[tokio::test]
async fn chat_id_only_and_fragmented_names_wait_for_authorization() {
    let alias = alias_of("lookup_weather");
    let first = b"data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\"}]}}]}\n\n".to_vec();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<Bytes, FakeError>>();
    let source = futures::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    let mut stream = restore(Box::pin(source), Wire::Chat, chat_table());
    tx.send(Ok(Bytes::from(first))).unwrap();
    tx.send(Ok(Bytes::from(chat_frame(&alias[..4])))).unwrap();
    assert!(futures::poll!(stream.next()).is_pending());
    tx.send(Ok(Bytes::from(chat_frame(&alias[4..])))).unwrap();
    let out = stream.next().await.unwrap().unwrap();
    let text = String::from_utf8(out.to_vec()).unwrap();
    assert!(text.contains("call_1"));
    assert!(text.contains("\"name\":\"lookup_weather\""));
    assert!(!text.contains("mcp_"));
    drop(tx);
    assert!(stream.next().await.is_none());
}

#[tokio::test]
async fn multiline_data_is_collapsed_to_one_line_with_crlf_and_fields_preserved() {
    let frame = format!("event: x\r\ndata: {{\"choices\":[\r\n: comment\r\ndata: {{\"index\":0,\"delta\":{{\"tool_calls\":[{{\"index\":0,\"function\":{{\"name\":\"{}\"}}}}]}}}}]}}\r\nid: 7\r\n\r\n", alias_of("lookup_weather"));
    let out = collect(restore(
        boxed(vec![frame.into_bytes()]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("data:").count(), 1, "{text}");
    assert!(text.starts_with("event: x\r\ndata: "));
    assert!(text.ends_with(": comment\r\nid: 7\r\n\r\n"));
    let data = text
        .lines()
        .find_map(|line| line.strip_prefix("data: "))
        .unwrap();
    let json: serde_json::Value = serde_json::from_str(data).unwrap();
    assert_eq!(
        json["choices"][0]["delta"]["tool_calls"][0]["function"]["name"],
        "lookup_weather"
    );
}

#[tokio::test]
async fn tool_argument_continuations_require_an_authorized_slot() {
    let delta = b"data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{}\"}}]}}]}\n\n".to_vec();
    let valid = collect(restore(
        boxed(vec![
            chat_frame(&alias_of("lookup_weather")).into_bytes(),
            delta.clone(),
        ]),
        Wire::Chat,
        chat_table(),
    ))
    .await;
    assert!(String::from_utf8(valid).unwrap().contains("lookup_weather"));
    let mut invalid = restore(boxed(vec![delta]), Wire::Chat, chat_table());
    assert!(invalid.next().await.unwrap().is_err());
    let mut orphan = restore(boxed(vec![b"data: {\"type\":\"response.function_call_arguments.delta\",\"item_id\":\"fc_orphan\",\"delta\":\"{}\"}\n\n".to_vec()]), Wire::Responses, chat_table());
    assert!(orphan.next().await.unwrap().is_err());
}
