//! Bounded incremental Server-Sent Events (SSE) frame decoder for streaming provider adapters.

const MAX_RETAINED_BUFFER_BYTES: usize = 64 * 1024;
const MIN_BUFFER_GROWTH_BYTES: usize = 1024;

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
            let required = self.buffer.len().saturating_add(take);
            if required > self.max_buffer_bytes {
                self.buffer = Vec::new();
                self.stream_start = false;
                return Err(format!(
                    "SSE frame exceeded maximum buffer of {} bytes",
                    self.max_buffer_bytes
                ));
            }
            if required > self.buffer.capacity() {
                let target = self
                    .buffer
                    .capacity()
                    .saturating_mul(2)
                    .max(MIN_BUFFER_GROWTH_BYTES)
                    .max(required)
                    .min(self.max_buffer_bytes);
                self.buffer
                    .try_reserve_exact(target.saturating_sub(self.buffer.len()))
                    .map_err(|err| format!("failed to reserve SSE frame buffer: {err}"))?;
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
                        self.buffer = Vec::new();
                        return Err(err);
                    }
                }
            }
            if consumed > 0 {
                self.buffer.drain(..consumed);
                if self.buffer.is_empty() && self.buffer.capacity() > MAX_RETAINED_BUFFER_BYTES {
                    self.buffer = Vec::new();
                }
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

    #[cfg(test)]
    pub(crate) fn buffer_capacity(&self) -> usize {
        self.buffer.capacity()
    }
}

fn find_frame_boundary(buf: &[u8]) -> Option<(usize, usize)> {
    let mut idx = 0;
    while let Some(rel) = buf[idx..].iter().position(|&b| b == b'\n') {
        let pos = idx + rel;
        let cr_before = pos > 0 && buf[pos - 1] == b'\r';
        if pos + 1 < buf.len() {
            if buf[pos + 1] == b'\n' {
                let frame_end = pos - usize::from(cr_before);
                return Some((frame_end, 2 + usize::from(cr_before)));
            }
            if pos + 2 < buf.len() && buf[pos + 1] == b'\r' && buf[pos + 2] == b'\n' {
                let frame_end = pos - usize::from(cr_before);
                return Some((frame_end, 3 + usize::from(cr_before)));
            }
        }
        idx = pos + 1;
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
    let mut data: Option<String> = None;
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
            "data" => match &mut data {
                Some(existing) => {
                    existing.reserve(1 + value.len());
                    existing.push('\n');
                    existing.push_str(value);
                }
                None => data = Some(value.to_string()),
            },
            _ => {}
        }
    }
    if event_name.is_none() && data.is_none() {
        return Ok(None);
    }
    Ok(Some(SseEventFrame {
        event: event_name,
        data: data.unwrap_or_default(),
    }))
}
