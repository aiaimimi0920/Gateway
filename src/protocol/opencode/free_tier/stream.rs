//! Preserve raw SSE bytes until a complete, bounded frame is safe to rewrite.
use std::{pin::Pin, task::Poll};

use bytes::Bytes;
use futures::Stream;

use super::aliases::{self, ToolRenames, Wire};

type BoxByteStream<E> = Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>;
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

pub(crate) fn restore<E: Send + 'static>(
    inner: BoxByteStream<E>,
    wire: Wire,
    aliases: ToolRenames,
) -> BoxByteStream<E> {
    if aliases.is_empty() {
        return inner;
    }
    Box::pin(Scanner {
        inner,
        wire,
        aliases,
        chunk: Bytes::new(),
        frame: Vec::new(),
        line: Line::Empty,
        passthrough: false,
        done: false,
        error: None,
    })
}

// Enough state to recognize a blank LF/CRLF line, even in passthrough mode.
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

fn finish(frame: Vec<u8>, wire: Wire, aliases: &ToolRenames) -> Bytes {
    if !aliases::may_carry_tool_name(&frame) {
        return frame.into();
    }
    let mut data = Vec::new();
    for line in frame.split_inclusive(|&b| b == b'\n') {
        if let Some(range) = data_range(line) {
            data.extend_from_slice(&line[range]);
            data.push(b'\n');
        }
    }
    let Ok(mut json) = serde_json::from_slice(&data) else {
        return frame.into();
    };
    if !aliases::restore_json(wire, aliases, &mut json) {
        return frame.into();
    }
    let Ok(encoded) = serde_json::to_vec(&json) else {
        return frame.into();
    };
    // Replace the first nonempty data value, keeping all other fields and line
    // endings in place. Subsequent empty data values are legal JSON whitespace.
    let mut encoded = Some(encoded);
    let mut out = Vec::new();
    for line in frame.split_inclusive(|&b| b == b'\n') {
        if let Some(range) = data_range(line).filter(|r| !r.is_empty()) {
            out.extend_from_slice(&line[..range.start]);
            if let Some(bytes) = encoded.take() {
                out.extend_from_slice(&bytes);
            }
            out.extend_from_slice(&line[range.end..]);
        } else {
            out.extend_from_slice(line);
        }
    }
    out.into()
}

struct Scanner<E> {
    inner: BoxByteStream<E>,
    wire: Wire,
    aliases: ToolRenames,
    chunk: Bytes,
    frame: Vec<u8>,
    line: Line,
    passthrough: bool,
    done: bool,
    error: Option<Box<E>>,
}

impl<E> Stream for Scanner<E> {
    type Item = Result<Bytes, E>;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        let s = &mut *self;
        loop {
            if s.chunk.is_empty() {
                if s.done {
                    return Poll::Ready(s.error.take().map(|error| Err(*error)));
                }
                match futures::ready!(s.inner.as_mut().poll_next(cx)) {
                    Some(Ok(chunk)) => s.chunk = chunk,
                    Some(Err(e)) => {
                        s.done = true;
                        if !s.frame.is_empty() {
                            s.error = Some(Box::new(e));
                            return Poll::Ready(Some(Ok(std::mem::take(&mut s.frame).into())));
                        }
                        return Poll::Ready(Some(Err(e)));
                    }
                    None => {
                        s.done = true;
                        return Poll::Ready(
                            (!s.frame.is_empty()).then(|| Ok(std::mem::take(&mut s.frame).into())),
                        );
                    }
                }
                if s.chunk.is_empty() {
                    continue;
                }
            }
            if !s.passthrough && s.frame.len() == MAX_FRAME_BYTES {
                s.passthrough = true;
                return Poll::Ready(Some(Ok(std::mem::take(&mut s.frame).into())));
            }
            let n = if s.passthrough {
                s.chunk.len()
            } else {
                s.chunk.len().min(MAX_FRAME_BYTES - s.frame.len())
            };
            let boundary = s.chunk[..n].iter().position(|&b| s.line.boundary(b));
            let part = s.chunk.split_to(boundary.map_or(n, |i| i + 1));
            if s.passthrough {
                s.passthrough = boundary.is_none();
                return Poll::Ready(Some(Ok(part)));
            }
            let needed = s.frame.len() + part.len();
            if needed > s.frame.capacity() {
                let capacity = needed.next_power_of_two();
                s.frame.reserve_exact(capacity - s.frame.len());
            }
            s.frame.extend_from_slice(&part);
            if boundary.is_some() {
                return Poll::Ready(Some(Ok(finish(
                    std::mem::take(&mut s.frame),
                    s.wire,
                    &s.aliases,
                ))));
            }
        }
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
