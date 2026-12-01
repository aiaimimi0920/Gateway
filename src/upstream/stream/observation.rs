//! Bounded line admission that leaves each observer's SSE interpretation intact.

const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;
const MAX_FRAME_LINES: usize = 65_536;
const MAX_RETAINED_LINE_BYTES: usize = 64 * 1024;
const MIN_GROWTH_BYTES: usize = 1024;

#[derive(Clone, Copy)]
pub(crate) enum BoundaryRule {
    Empty,
    TrimCarriageReturns,
}

pub(crate) enum ObservationLine<'a> {
    Text(&'a str),
    Reset,
}

#[derive(Debug)]
pub(crate) struct ObservationLines {
    line: Vec<u8>,
    frame_bytes: usize,
    frame_lines: usize,
    line_length: usize,
    carriage_returns_only: bool,
    discarding: bool,
    max_bytes: usize,
    max_lines: usize,
    first_line: bool,
}

impl Default for ObservationLines {
    fn default() -> Self {
        Self::new(MAX_FRAME_BYTES, MAX_FRAME_LINES)
    }
}

impl ObservationLines {
    pub(crate) fn new(max_bytes: usize, max_lines: usize) -> Self {
        Self {
            line: Vec::new(),
            frame_bytes: 0,
            frame_lines: 0,
            line_length: 0,
            carriage_returns_only: true,
            discarding: false,
            max_bytes,
            max_lines,
            first_line: true,
        }
    }

    pub(crate) fn release_storage(&mut self) {
        self.line = Vec::new();
    }

    pub(crate) fn feed(
        &mut self,
        mut chunk: &[u8],
        boundary_rule: BoundaryRule,
        mut observe: impl FnMut(ObservationLine<'_>),
    ) {
        while !chunk.is_empty() {
            let length = chunk
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(chunk.len(), |position| position + 1);
            let (segment, remaining) = chunk.split_at(length);
            chunk = remaining;
            let terminated = segment.last() == Some(&b'\n');
            let content = if terminated {
                &segment[..segment.len() - 1]
            } else {
                segment
            };
            // These bounded flags find delimiters even while oversized lines are discarded.
            self.line_length = self.line_length.saturating_add(content.len()).min(2);
            self.carriage_returns_only =
                self.carriage_returns_only && content.iter().all(|byte| *byte == b'\r');
            if !self.discarding && self.line.is_empty() && terminated {
                if let (Some(bytes), Some(lines)) = (
                    self.frame_bytes
                        .checked_add(segment.len())
                        .filter(|bytes| *bytes <= self.max_bytes),
                    self.frame_lines
                        .checked_add(1)
                        .filter(|lines| *lines <= self.max_lines),
                ) {
                    let trimmed = content.strip_suffix(b"\r").unwrap_or(content);
                    // Observe the initial UTF-8 signature without changing forwarded Bytes.
                    // Admission still includes all BOM bytes, including fragmented arrivals.
                    let line_bytes = if self.first_line {
                        trimmed.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(trimmed)
                    } else {
                        trimmed
                    };
                    let mut boundary = self.carriage_returns_only
                        && (matches!(boundary_rule, BoundaryRule::TrimCarriageReturns)
                            || self.line_length <= 1);
                    boundary |= line_bytes.is_empty();
                    if let Ok(text) = std::str::from_utf8(line_bytes) {
                        observe(ObservationLine::Text(text));
                    }
                    self.first_line = false;
                    self.line_length = 0;
                    self.carriage_returns_only = true;
                    if boundary {
                        self.frame_bytes = 0;
                        self.frame_lines = 0;
                    } else {
                        self.frame_bytes = bytes;
                        self.frame_lines = lines;
                    }
                    continue;
                }
            }
            if !self.discarding && !self.admit(content, segment.len(), terminated) {
                self.line = Vec::new();
                self.frame_bytes = 0;
                self.frame_lines = 0;
                self.discarding = true;
                observe(ObservationLine::Reset);
            }
            if !terminated {
                continue;
            }
            let mut boundary = self.carriage_returns_only
                && (matches!(boundary_rule, BoundaryRule::TrimCarriageReturns)
                    || self.line_length <= 1);
            if !self.discarding {
                if self.line.last() == Some(&b'\r') {
                    self.line.pop();
                }
                // Observe the initial UTF-8 signature without changing forwarded Bytes.
                // Admission still includes all BOM bytes, including fragmented arrivals.
                let content = if self.first_line {
                    self.line
                        .strip_prefix(&[0xef, 0xbb, 0xbf])
                        .unwrap_or(&self.line)
                } else {
                    &self.line
                };
                boundary |= content.is_empty();
                if let Ok(line) = std::str::from_utf8(content) {
                    observe(ObservationLine::Text(line));
                }
            }
            self.first_line = false;
            self.line.clear();
            if self.line.capacity() > MAX_RETAINED_LINE_BYTES {
                self.line = Vec::new();
            }
            self.line_length = 0;
            self.carriage_returns_only = true;
            if boundary {
                self.frame_bytes = 0;
                self.frame_lines = 0;
                self.discarding = false;
            }
        }
    }

    fn admit(&mut self, content: &[u8], raw_bytes: usize, terminated: bool) -> bool {
        let Some(bytes) = self
            .frame_bytes
            .checked_add(raw_bytes)
            .filter(|bytes| *bytes <= self.max_bytes)
        else {
            return false;
        };
        let Some(lines) = self
            .frame_lines
            .checked_add(usize::from(terminated))
            .filter(|lines| *lines <= self.max_lines)
        else {
            return false;
        };
        let Some(required) = self.line.len().checked_add(content.len()) else {
            return false;
        };
        // The raw frame check also bounds this partial line before geometric allocation.
        if required > self.line.capacity() {
            let target = self
                .line
                .capacity()
                .saturating_mul(2)
                .max(required)
                .max(MIN_GROWTH_BYTES)
                .min(self.max_bytes);
            if self
                .line
                .try_reserve_exact(target.saturating_sub(self.line.len()))
                .is_err()
            {
                return false;
            }
        }
        self.line.extend_from_slice(content);
        self.frame_bytes = bytes;
        self.frame_lines = lines;
        true
    }
}

/// Reusable SSE frame accumulator matching [`crate::protocol::sse_parse::parse_sse_line`]
/// without per-frame heap allocations on steady-state stream taps.
#[derive(Debug, Default)]
pub(crate) struct SseFrameBuffer {
    event: String,
    has_event: bool,
    data: String,
    has_data: bool,
}

impl SseFrameBuffer {
    pub(crate) fn feed_line(
        &mut self,
        raw_line: &str,
        mut on_frame: impl FnMut(Option<&str>, &str),
    ) {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            if !self.has_data && !self.has_event {
                return;
            }
            on_frame(self.has_event.then_some(self.event.as_str()), &self.data);
            self.clear_frame();
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, rest)) => (field, rest.strip_prefix(' ').unwrap_or(rest)),
            None => (line, ""),
        };
        match field {
            "data" => {
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            "event" => {
                self.event.clear();
                self.event.push_str(value);
                self.has_event = true;
            }
            _ => {}
        }
    }

    pub(crate) fn reset(&mut self) {
        self.clear_frame();
    }

    fn clear_frame(&mut self) {
        self.has_event = false;
        self.event.clear();
        if self.event.capacity() > MAX_RETAINED_LINE_BYTES {
            self.event = String::new();
        }
        self.has_data = false;
        self.data.clear();
        if self.data.capacity() > MAX_RETAINED_LINE_BYTES {
            self.data = String::new();
        }
    }
}

#[cfg(test)]
mod tests;
