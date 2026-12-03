//! Preserve raw SSE bytes until a complete, bounded frame is safe to rewrite.
use std::{pin::Pin, task::Poll};

use bytes::Bytes;
use futures::Stream;

use super::aliases::{self, ToolRenames, Wire};
use crate::protocol::stream_error::ProtocolStreamError;
#[path = "tool_guard.rs"]
mod tool_guard;
use tool_guard::ToolGuard;

type BoxByteStream<E> = Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>;
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";

pub(crate) fn restore<E: From<ProtocolStreamError> + Send + 'static>(
    inner: BoxByteStream<E>,
    wire: Wire,
    aliases: ToolRenames,
) -> BoxByteStream<E> {
    Box::pin(Scanner {
        inner: Some(inner),
        wire,
        aliases,
        tools: ToolGuard::default(),
        chunk: Bytes::new(),
        frame: Vec::new(),
        held: Vec::new(),
        line: Line::Empty,
        first_frame: true,
        done: false,
    })
}

// Recognize a blank LF/CRLF line even when transport chunks split a CRLF.
#[derive(Clone, Copy)]
enum Line {
    Empty,
    CrOnly,
    Text,
}

impl Line {
    fn boundary(&mut self, byte: u8) -> bool {
        if byte == b'\n' {
            return !matches!(std::mem::replace(self, Self::Empty), Self::Text);
        }
        *self = match (*self, byte) {
            (Self::Empty, b'\r') => Self::CrOnly,
            _ => Self::Text,
        };
        false
    }
}

fn data_range(line: &[u8]) -> Option<std::ops::Range<usize>> {
    let content = line.strip_suffix(b"\n").unwrap_or(line);
    let content = content.strip_suffix(b"\r").unwrap_or(content);
    if content == b"data" {
        return Some(4..4);
    }
    let value = content.strip_prefix(b"data:")?;
    let value = value.strip_prefix(b" ").unwrap_or(value);
    Some(content.len() - value.len()..content.len())
}

fn finish(
    frame: Vec<u8>,
    wire: Wire,
    aliases: &ToolRenames,
    tools: &mut ToolGuard,
    first_frame: bool,
) -> Result<Bytes, ()> {
    // The SSE decoder ignores only the stream-leading encoding signature.
    let bom_len = if first_frame && frame.starts_with(UTF8_BOM) {
        UTF8_BOM.len()
    } else {
        0
    };
    let mut data = Vec::new();
    for line in frame[bom_len..].split_inclusive(|&b| b == b'\n') {
        if let Some(range) = data_range(line) {
            data.extend_from_slice(&line[range]);
            data.push(b'\n');
        }
    }
    if data == b"[DONE]\n" && tools.pending() {
        return Err(());
    }
    if data.iter().all(u8::is_ascii_whitespace) || data == b"[DONE]\n" {
        return Ok(frame.into());
    }
    // Parse every frame: escaped JSON keys and duplicate keys must not bypass authorization.
    let mut json = crate::protocol::unique_json::parse(&data).map_err(|_| ())?;
    let changed = tools.validate(wire, aliases, &mut json)?;
    if !aliases::restore_json(wire, aliases, &mut json)? && !changed {
        return Ok(frame.into());
    }
    let encoded = serde_json::to_vec(&json).map_err(|_| ())?;
    // One rewritten data line absorbs all original data lines; retain other SSE fields.
    let mut encoded = Some(encoded);
    let mut out = frame[..bom_len].to_vec();
    for line in frame[bom_len..].split_inclusive(|&b| b == b'\n') {
        if let Some(range) = data_range(line) {
            if let Some(bytes) = encoded.take() {
                out.extend_from_slice(b"data: ");
                out.extend_from_slice(&bytes);
                out.extend_from_slice(&line[range.end..]);
            }
        } else {
            out.extend_from_slice(line);
        }
    }
    Ok(out.into())
}

struct Scanner<E> {
    inner: Option<BoxByteStream<E>>,
    wire: Wire,
    aliases: ToolRenames,
    tools: ToolGuard,
    chunk: Bytes,
    frame: Vec<u8>,
    // Hold id-only/name-fragment events until every referenced tool name is authorized.
    held: Vec<u8>,
    line: Line,
    first_frame: bool,
    done: bool,
}

impl<E> Scanner<E> {
    fn stop(&mut self) {
        self.inner = None;
        self.done = true;
        self.frame.clear();
        self.held.clear();
        self.chunk = Bytes::new();
    }
}

fn invalid() -> ProtocolStreamError {
    ProtocolStreamError::classified(
        "invalid_opencode_stream: undeclared tool call or invalid anonymous SSE frame",
        crate::protocol::opencode::response_error(),
    )
}

impl<E: From<ProtocolStreamError>> Stream for Scanner<E> {
    type Item = Result<Bytes, E>;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        let s = &mut *self;
        for _ in 0..32 {
            if s.chunk.is_empty() {
                if s.done {
                    return Poll::Ready(None);
                }
                match futures::ready!(s.inner.as_mut().unwrap().as_mut().poll_next(cx)) {
                    Some(Ok(chunk)) => s.chunk = chunk,
                    Some(Err(e)) => {
                        s.stop();
                        return Poll::Ready(Some(Err(e)));
                    }
                    None => {
                        let partial = !s.frame.is_empty() || !s.held.is_empty();
                        s.stop();
                        return Poll::Ready(partial.then(|| Err(invalid().into())));
                    }
                }
                if s.chunk.is_empty() {
                    continue;
                }
            }
            if s.frame.len() == MAX_FRAME_BYTES {
                s.stop();
                return Poll::Ready(Some(Err(invalid().into())));
            }
            let n = s.chunk.len().min(MAX_FRAME_BYTES - s.frame.len());
            let boundary = s.chunk[..n].iter().position(|&b| s.line.boundary(b));
            let part = s.chunk.split_to(boundary.map_or(n, |i| i + 1));
            let needed = s.frame.len() + part.len();
            if needed > s.frame.capacity() {
                let capacity = needed.next_power_of_two();
                s.frame.reserve_exact(capacity - s.frame.len());
            }
            s.frame.extend_from_slice(&part);
            if boundary.is_some() {
                let result = finish(
                    std::mem::take(&mut s.frame),
                    s.wire,
                    &s.aliases,
                    &mut s.tools,
                    std::mem::replace(&mut s.first_frame, false),
                );
                return Poll::Ready(Some(match result {
                    Ok(bytes) => {
                        if s.held.len().saturating_add(bytes.len()) > MAX_FRAME_BYTES {
                            s.stop();
                            return Poll::Ready(Some(Err(invalid().into())));
                        }
                        if s.tools.pending() {
                            s.held.extend_from_slice(&bytes);
                            continue;
                        }
                        if s.held.is_empty() {
                            Ok(bytes)
                        } else {
                            s.held.extend_from_slice(&bytes);
                            Ok(std::mem::take(&mut s.held).into())
                        }
                    }
                    Err(()) => {
                        s.stop();
                        Err(invalid().into())
                    }
                }));
            }
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
