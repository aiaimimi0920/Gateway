//! Bounded incremental Server-Sent Events (SSE) frame decoder for streaming provider adapters.

/// Parsed SSE event frame with optional `event:` type and joined `data:` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEventFrame {
    pub event: Option<String>,
    pub data: String,
}

/// Incremental SSE byte buffer enforcing a strict per-frame byte ceiling to prevent OOM.
#[derive(Debug)]
pub struct BoundedSseDecoder {
    buffer: Vec<u8>,
    max_buffer_bytes: usize,
    stream_start: bool,
}

impl BoundedSseDecoder {
    pub fn new(max_buffer_bytes: usize) -> Self {
        Self {
            buffer: Vec::new(),
            max_buffer_bytes: max_buffer_bytes.max(1024),
            stream_start: true,
        }
    }

    /// Push a chunk of upstream bytes and drain all complete SSE frames.
    pub fn push_chunk(&mut self, chunk: &[u8]) -> Result<Vec<SseEventFrame>, String> {
        let mut frames = Vec::new();
        let mut offset = 0;
        while offset < chunk.len() {
            let room = self.max_buffer_bytes.saturating_sub(self.buffer.len());
            let take = (chunk.len() - offset).min(room.max(1));
            if self.buffer.len().saturating_add(take) > self.max_buffer_bytes {
                self.buffer.clear();
                self.stream_start = false;
                return Err(format!(
                    "SSE frame exceeded maximum buffer of {} bytes",
                    self.max_buffer_bytes
                ));
            }
            // Only a delimiter straddling this append can start in old bytes.
            // The longest supported delimiter is CRLF CRLF (four bytes).
            let mut search = self.buffer.len().saturating_sub(3);
            self.buffer.extend_from_slice(&chunk[offset..offset + take]);
            offset += take;

            let mut consumed = 0;
            while let Some((rel_end, delimiter_len)) = find_frame_boundary(&self.buffer[search..]) {
                let frame_end = search + rel_end;
                let parsed = parse_raw_frame(
                    &self.buffer[consumed..frame_end],
                    std::mem::take(&mut self.stream_start),
                );
                consumed = frame_end + delimiter_len;
                search = consumed;
                match parsed {
                    Ok(Some(frame)) => frames.push(frame),
                    Ok(None) => {}
                    Err(err) => {
                        self.buffer.clear();
                        return Err(err);
                    }
                }
            }
            if consumed > 0 {
                self.buffer.drain(..consumed);
            }
        }
        Ok(frames)
    }

    /// Flush trailing frame data at EOF when the upstream omits a final blank line.
    pub fn finish(&mut self) -> Result<Option<SseEventFrame>, String> {
        if self.buffer.is_empty() {
            return Ok(None);
        }
        let raw = std::mem::take(&mut self.buffer);
        parse_raw_frame(&raw, std::mem::take(&mut self.stream_start))
    }
}

fn find_frame_boundary(buf: &[u8]) -> Option<(usize, usize)> {
    let mut idx = 0;
    while idx + 1 < buf.len() {
        if buf[idx] == b'\n' {
            if buf[idx + 1] == b'\n' {
                return Some((idx, 2));
            }
            if idx + 2 < buf.len() && buf[idx + 1] == b'\r' && buf[idx + 2] == b'\n' {
                return Some((idx, 3));
            }
        } else if buf[idx] == b'\r' && buf[idx + 1] == b'\n' && idx + 2 < buf.len() {
            if buf[idx + 2] == b'\n' {
                return Some((idx, 3));
            }
            if idx + 3 < buf.len() && buf[idx + 2] == b'\r' && buf[idx + 3] == b'\n' {
                return Some((idx, 4));
            }
        }
        idx += 1;
    }
    None
}

fn parse_raw_frame(raw: &[u8], stream_start: bool) -> Result<Option<SseEventFrame>, String> {
    // Charge the raw signature to the existing wire limit before interpreting it.
    let raw = if stream_start {
        raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw)
    } else {
        raw
    };
    let text = std::str::from_utf8(raw).map_err(|_| "invalid UTF-8 in SSE frame".to_string())?;
    let mut event_name: Option<String> = None;
    let mut data_lines: Vec<&str> = Vec::new();
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "event" => event_name = Some(value.to_string()),
            "data" => data_lines.push(value),
            _ => {}
        }
    }
    if event_name.is_none() && data_lines.is_empty() {
        return Ok(None);
    }
    Ok(Some(SseEventFrame {
        event: event_name,
        data: data_lines.join("\n"),
    }))
}
