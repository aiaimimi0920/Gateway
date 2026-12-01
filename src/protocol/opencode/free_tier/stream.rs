//! OpenCode 匿名免费层的 SSE 工具名还原。
//!
//! 只重写 `data:` 帧里协议规定位置的工具名，其余字节（`event:`、注释、空帧、
//! `[DONE]`、行尾风格）原样转发。单帧超过上限时整帧透传，避免畸形上游撑爆
//! 网关内存；上游 EOF 时把暂存帧按原样输出，绝不静默丢数据。

use std::pin::Pin;

use bytes::Bytes;
use futures::Stream;
use serde_json::Value;

use super::aliases::{self, ToolRenames, Wire};

type BoxByteStream<E> = Pin<Box<dyn Stream<Item = Result<Bytes, E>> + Send>>;

/// 单帧上限 16 MiB（对齐 opencode2api 的 streamLimit）。
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

/// 给 SSE 字节流加一层工具名还原。映射为空时原样返回，零额外开销。
pub(crate) fn restore<E>(
    inner: BoxByteStream<E>,
    wire: Wire,
    renames: ToolRenames,
) -> BoxByteStream<E>
where
    E: Send + 'static,
{
    if renames.is_empty() {
        return inner;
    }
    Box::pin(Scanner {
        inner: Some(inner),
        wire,
        aliases: renames,
        pending: Vec::new(),
        frame: Frame::default(),
    })
}

/// 正在累计的一帧：原始 data 行、已解出的负载，以及超限标记。
#[derive(Default)]
struct Frame {
    raw: Vec<u8>,
    payload: Vec<u8>,
    over_limit: bool,
}

impl Frame {
    /// 记录一条 data 行；行尾风格（LF / CRLF）按上游原样保留，保证未改写帧逐字节一致。
    fn push_data(&mut self, payload: &[u8], carriage_return: bool) {
        self.raw.extend_from_slice(b"data: ");
        self.raw.extend_from_slice(payload);
        if carriage_return {
            self.raw.push(b'\r');
        }
        self.raw.push(b'\n');
        if !self.over_limit {
            self.payload.extend_from_slice(payload);
            self.over_limit = self.payload.len() > MAX_FRAME_BYTES;
        }
    }

    fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// 帧结束：命中表且解析成功时写出重编码的 data 行，否则按原字节透传。
    fn emit(&self, wire: Wire, aliases: &ToolRenames, output: &mut Vec<u8>) {
        if !self.over_limit && !self.is_empty() {
            if let Some(encoded) = self.rewrite_frame(wire, aliases) {
                output.extend_from_slice(b"data: ");
                output.extend_from_slice(&encoded);
                output.push(b'\n');
                return;
            }
        }
        output.extend_from_slice(&self.raw);
    }

    /// 首个 data 负载即完整 JSON；解析失败说明这不是可安全改写的帧。
    fn rewrite_frame(&self, wire: Wire, aliases: &ToolRenames) -> Option<Vec<u8>> {
        let payload = self.payload.as_slice();
        if payload.is_empty() || !aliases::may_carry_tool_name(payload) {
            return None;
        }
        let mut value: Value = serde_json::from_slice(payload).ok()?;
        let changed = aliases::restore_json(wire, aliases, &mut value);
        if !changed {
            return None;
        }
        serde_json::to_vec(&value).ok()
    }
}

struct Scanner<E> {
    inner: Option<BoxByteStream<E>>,
    wire: Wire,
    aliases: ToolRenames,
    /// 跨 chunk 的半行（含换行符之前的原始字节）。字段名不得与任何方法重名。
    pending: Vec<u8>,
    /// 当前帧的 data 行。
    frame: Frame,
}

impl<E> Scanner<E> {
    /// 处理一整行（含结尾换行）：空行结束当前帧；data 行累计；其它行原样回放。
    fn on_line(&mut self, raw_line: &[u8], output: &mut Vec<u8>) {
        if raw_line == b"\n" || raw_line == b"\r\n" {
            // SSE 帧分隔：先输出已累计的 data 行，分隔行按上游原样回放（LF 或 CRLF）。
            self.frame.emit(self.wire, &self.aliases, output);
            self.frame = Frame::default();
            output.extend_from_slice(raw_line);
            return;
        }
        // `poll_next` 交错输出时，帧内分隔行不能早于改写后的 data 行，
        // 否则会把换行符漏到帧外或与下一帧粘在一起。
        // `raw_line` 是 `poll_next` 从 `pending` 截下的整行，这里只做无拷贝切片。
        let has_cr = raw_line.ends_with(b"\r\n");
        let content = if has_cr {
            &raw_line[..raw_line.len() - 2]
        } else {
            &raw_line[..raw_line.len().saturating_sub(1)]
        };
        match content.strip_prefix(b"data:") {
            Some(rest) => self
                .frame
                .push_data(rest.strip_prefix(b" ").unwrap_or(rest), has_cr),
            None => {
                output.extend_from_slice(raw_line);
            }
        }
    }
}

impl<E: Send + 'static> Stream for Scanner<E> {
    type Item = Result<Bytes, E>;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        use std::task::Poll;
        let this = self.get_mut();
        loop {
            if this.inner.is_none() {
                // 上游 EOF：未成帧的残留按原样输出，绝不静默丢字节。
                if this.pending.is_empty() && this.frame.is_empty() {
                    return Poll::Ready(None);
                }
                let mut tail = std::mem::take(&mut this.pending);
                tail.extend_from_slice(&std::mem::take(&mut this.frame.raw));
                return Poll::Ready(Some(Ok(Bytes::from(tail))));
            }
            let polled = match this.inner.as_mut() {
                Some(inner) => Pin::new(&mut *inner).poll_next(cx),
                None => continue,
            };
            match polled {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Some(Err(error))) => {
                    this.inner = None;
                    return Poll::Ready(Some(Err(error)));
                }
                Poll::Ready(Some(Ok(chunk))) => {
                    let mut output = Vec::with_capacity(chunk.len());
                    for byte in chunk.iter() {
                        this.pending.push(*byte);
                        if *byte == b'\n' {
                            let mut line = std::mem::take(&mut this.pending);
                            this.on_line(&line, &mut output);
                            line.clear();
                        }
                    }
                    if output.is_empty() {
                        continue;
                    }
                    return Poll::Ready(Some(Ok(Bytes::from(output))));
                }
                Poll::Ready(None) => this.inner = None,
            }
        }
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
