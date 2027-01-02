use bytes::Bytes;

use crate::protocol::sse_parse::SseFrame;
use crate::protocol::stream_error::ProtocolStreamError;

pub(crate) const MAX_TRANSLATED_SSE_FRAME_BYTES: usize = 64 * 1024 * 1024;
const MAX_RETAINED_LINE_CAPACITY_BYTES: usize = 64 * 1024;
const MIN_BUFFER_GROWTH_BYTES: usize = 1024;

pub(crate) enum DecodeStep {
    Frame(SseFrame),
    NeedInput,
    Error(ProtocolStreamError),
}

pub(crate) struct BoundedSseDecoder {
    input: Bytes,
    input_offset: usize,
    line: Vec<u8>,
    event_name: Option<String>,
    data: String,
    has_data: bool,
    pending_frame_bytes: usize,
    max_frame_bytes: usize,
    first_line: bool,
    strict_utf8: bool,
    passthrough: Option<PassthroughFields>,
}

#[derive(Default)]
struct PassthroughFields {
    pending: String,
    decoded: Option<(String, bool)>,
}

impl BoundedSseDecoder {
    pub(crate) fn new(max_frame_bytes: usize) -> Self {
        Self {
            input: Bytes::new(),
            input_offset: 0,
            line: Vec::new(),
            event_name: None,
            data: String::new(),
            has_data: false,
            pending_frame_bytes: 0,
            max_frame_bytes,
            first_line: true,
            strict_utf8: false,
            passthrough: None,
        }
    }

    pub(crate) fn new_strict(max_frame_bytes: usize) -> Self {
        Self {
            strict_utf8: true,
            ..Self::new(max_frame_bytes)
        }
    }

    /// Preserve SSE framing fields when a caller only projects the event's data.
    pub(crate) fn with_passthrough_fields(mut self) -> Self {
        self.passthrough = Some(PassthroughFields::default());
        self
    }

    pub(crate) fn take_passthrough_fields(&mut self) -> Option<(String, bool)> {
        self.passthrough.as_mut()?.decoded.take()
    }

    /// Strict endpoint encoders must not silently discard a truncated final event.
    pub(crate) fn finish_strict(&self) -> Result<(), ProtocolStreamError> {
        if self.input_offset < self.input.len()
            || !self.line.is_empty()
            || self.has_data
            || self.event_name.is_some()
            || self
                .passthrough
                .as_ref()
                .is_some_and(|p| !p.pending.is_empty())
        {
            return Err(stream_decode_error(
                "translated SSE ended with an incomplete frame".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn push_chunk(&mut self, chunk: Bytes) {
        debug_assert!(self.input_offset >= self.input.len());
        self.input = chunk;
        self.input_offset = 0;
    }

    pub(crate) fn unread_bytes(&self) -> usize {
        self.input.len().saturating_sub(self.input_offset)
    }

    pub(crate) fn decode_next(&mut self) -> DecodeStep {
        let input = std::mem::take(&mut self.input);
        while self.input_offset < input.len() {
            let remaining = &input[self.input_offset..];
            if let Some(nl_pos) = remaining.iter().position(|byte| *byte == b'\n') {
                let segment_len = nl_pos + 1;
                if self.line.is_empty() {
                    let Some(next_len) = self
                        .pending_frame_bytes
                        .checked_add(segment_len)
                        .filter(|length| *length <= self.max_frame_bytes)
                    else {
                        self.clear();
                        return DecodeStep::Error(stream_decode_error(format!(
                            "translated SSE frame exceeded the {}-byte limit",
                            self.max_frame_bytes
                        )));
                    };
                    self.pending_frame_bytes = next_len;
                    let line_slice = remaining[..nl_pos]
                        .strip_suffix(b"\r")
                        .unwrap_or(&remaining[..nl_pos]);
                    // Only the stream-leading BOM is an encoding signature. Keep its raw bytes
                    // charged to admission, and never strip U+FEFF from later fields or content.
                    let content = if std::mem::replace(&mut self.first_line, false) {
                        line_slice
                            .strip_prefix(&[0xef, 0xbb, 0xbf])
                            .unwrap_or(line_slice)
                    } else {
                        line_slice
                    };
                    let frame_boundary = content.is_empty();
                    let parsed = match std::str::from_utf8(content) {
                        Ok(line) => self.parse_line(line),
                        Err(_) if self.strict_utf8 => Err(stream_decode_error(
                            "translated SSE line is not UTF-8".into(),
                        )),
                        Err(_) => Ok(None),
                    };
                    if frame_boundary {
                        self.pending_frame_bytes = 0;
                    }
                    self.input_offset += segment_len;
                    match parsed {
                        Ok(Some(frame)) => {
                            if self.input_offset < input.len() {
                                self.input = input;
                            } else {
                                self.input_offset = 0;
                            }
                            return DecodeStep::Frame(frame);
                        }
                        Ok(None) => continue,
                        Err(error) => {
                            self.clear();
                            return DecodeStep::Error(error);
                        }
                    }
                }
                let segment = &remaining[..segment_len];
                if let Err(error) = self.append_segment(segment) {
                    self.clear();
                    return DecodeStep::Error(error);
                }
                self.input_offset += segment_len;
                match self.finish_line() {
                    Ok(Some(frame)) => {
                        if self.input_offset < input.len() {
                            self.input = input;
                        } else {
                            self.input_offset = 0;
                        }
                        return DecodeStep::Frame(frame);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.clear();
                        return DecodeStep::Error(error);
                    }
                }
            } else {
                if let Err(error) = self.append_segment(remaining) {
                    self.clear();
                    return DecodeStep::Error(error);
                }
                self.input_offset = 0;
                return DecodeStep::NeedInput;
            }
        }
        self.input_offset = 0;

        DecodeStep::NeedInput
    }

    pub(crate) fn flush_pending_frame(&mut self) -> Option<SseFrame> {
        // Preserve the translators' historical EOF behavior: a final line
        // without a newline is ignored, while already parsed fields are flushed.
        self.input = Bytes::new();
        self.input_offset = 0;
        self.line = Vec::new();
        self.pending_frame_bytes = 0;
        self.finish_frame()
    }

    fn append_segment(&mut self, segment: &[u8]) -> Result<(), ProtocolStreamError> {
        let next_len = self
            .pending_frame_bytes
            .checked_add(segment.len())
            .filter(|length| *length <= self.max_frame_bytes)
            .ok_or_else(|| {
                stream_decode_error(format!(
                    "translated SSE frame exceeded the {}-byte limit",
                    self.max_frame_bytes
                ))
            })?;

        let required_line_bytes = self.line.len().checked_add(segment.len()).ok_or_else(|| {
            stream_decode_error("translated SSE line length overflow".to_string())
        })?;
        if required_line_bytes > self.line.capacity() {
            let target_capacity = bounded_growth_capacity(
                self.line.capacity(),
                required_line_bytes,
                self.max_frame_bytes,
            );
            self.line
                .try_reserve_exact(target_capacity.saturating_sub(self.line.len()))
                .map_err(|error| {
                    stream_decode_error(format!(
                        "failed to reserve translated SSE line buffer: {error}"
                    ))
                })?;
        }
        self.line.extend_from_slice(segment);
        self.pending_frame_bytes = next_len;
        Ok(())
    }

    fn finish_line(&mut self) -> Result<Option<SseFrame>, ProtocolStreamError> {
        let mut line = std::mem::take(&mut self.line);
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        // Only the stream-leading BOM is an encoding signature. Keep its raw bytes charged
        // to admission, and never strip U+FEFF from a later field or from user content.
        let content = if std::mem::replace(&mut self.first_line, false) {
            line.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&line)
        } else {
            &line
        };
        let frame_boundary = content.is_empty();
        let result = match std::str::from_utf8(content) {
            Ok(line) => self.parse_line(line),
            Err(_) if self.strict_utf8 => Err(stream_decode_error(
                "translated SSE line is not UTF-8".into(),
            )),
            Err(_) => Ok(None),
        };
        if line.capacity() <= MAX_RETAINED_LINE_CAPACITY_BYTES {
            line.clear();
            self.line = line;
        }
        if frame_boundary {
            self.pending_frame_bytes = 0;
        }
        result
    }

    fn parse_line(&mut self, line: &str) -> Result<Option<SseFrame>, ProtocolStreamError> {
        if line.is_empty() {
            return Ok(self.finish_frame());
        }
        if let Some(fields) = &mut self.passthrough {
            if line.split_once(':').map_or(line, |(field, _)| field) != "data" {
                // The existing raw frame budget includes these bytes.
                fields.pending.try_reserve(line.len() + 1).map_err(|_| {
                    stream_decode_error("failed to reserve translated SSE metadata".into())
                })?;
                fields.pending.push_str(line);
                fields.pending.push('\n');
            }
        }
        if line.starts_with(':') {
            return Ok(None);
        }

        let (field, value) = if let Some(colon_position) = line.find(':') {
            let value = &line[colon_position + 1..];
            (
                &line[..colon_position],
                value.strip_prefix(' ').unwrap_or(value),
            )
        } else {
            (line, "")
        };

        match field {
            "data" => {
                if !self.has_data && self.data.is_empty() {
                    if value.len() > self.data.capacity() {
                        self.data.try_reserve_exact(value.len()).map_err(|error| {
                            stream_decode_error(format!(
                                "failed to reserve translated SSE data buffer: {error}"
                            ))
                        })?;
                    }
                } else {
                    let separator_len = usize::from(self.has_data);
                    let additional_bytes = separator_len.saturating_add(value.len());
                    let required_data_bytes = self
                        .data
                        .len()
                        .checked_add(additional_bytes)
                        .ok_or_else(|| {
                            stream_decode_error("translated SSE data length overflow".to_string())
                        })?;
                    if required_data_bytes > self.data.capacity() {
                        let target_capacity = bounded_growth_capacity(
                            self.data.capacity(),
                            required_data_bytes,
                            self.max_frame_bytes,
                        );
                        self.data
                            .try_reserve_exact(target_capacity.saturating_sub(self.data.len()))
                            .map_err(|error| {
                                stream_decode_error(format!(
                                    "failed to reserve translated SSE data buffer: {error}"
                                ))
                            })?;
                    }
                }
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            "event" => {
                let mut event_name = String::new();
                event_name.try_reserve_exact(value.len()).map_err(|error| {
                    stream_decode_error(format!(
                        "failed to reserve translated SSE event buffer: {error}"
                    ))
                })?;
                event_name.push_str(value);
                self.event_name = Some(event_name);
            }
            "id" | "retry" => {}
            _ => {}
        }

        Ok(None)
    }

    fn finish_frame(&mut self) -> Option<SseFrame> {
        let passthrough = self.passthrough.as_mut().is_some_and(|fields| {
            let pending = std::mem::take(&mut fields.pending);
            let present = !pending.is_empty();
            fields.decoded = Some((pending, self.has_data));
            present
        });
        if !self.has_data && self.event_name.is_none() && !passthrough {
            return None;
        }
        self.has_data = false;
        Some(SseFrame {
            event_name: self.event_name.take(),
            data: std::mem::take(&mut self.data),
        })
    }

    pub(crate) fn clear(&mut self) {
        self.input = Bytes::new();
        self.input_offset = 0;
        self.line = Vec::new();
        self.event_name = None;
        self.data = String::new();
        self.has_data = false;
        self.pending_frame_bytes = 0;
        if let Some(fields) = &mut self.passthrough {
            *fields = PassthroughFields::default();
        }
    }
}

fn bounded_growth_capacity(
    current_capacity: usize,
    required_capacity: usize,
    max_capacity: usize,
) -> usize {
    current_capacity
        .saturating_mul(2)
        .max(MIN_BUFFER_GROWTH_BYTES)
        .max(required_capacity)
        .min(max_capacity)
}

fn stream_decode_error(message: String) -> ProtocolStreamError {
    ProtocolStreamError::invalid_data(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expect_frame(step: DecodeStep) -> SseFrame {
        match step {
            DecodeStep::Frame(frame) => frame,
            DecodeStep::NeedInput => panic!("expected frame, got input request"),
            DecodeStep::Error(error) => panic!("expected frame, got {error}"),
        }
    }

    fn expect_error(step: DecodeStep) -> String {
        match step {
            DecodeStep::Error(error) => error.to_string(),
            DecodeStep::Frame(frame) => panic!("expected error, got {frame:?}"),
            DecodeStep::NeedInput => panic!("expected error, got input request"),
        }
    }

    #[test]
    fn accepts_exact_limit_across_chunks() {
        let mut decoder = BoundedSseDecoder::new(8);
        decoder.push_chunk(Bytes::from_static(b"data:"));
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
        decoder.push_chunk(Bytes::from_static(b"x\n\n"));

        assert_eq!(expect_frame(decoder.decode_next()).data, "x");
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
    }

    #[test]
    fn lazily_decodes_multiple_frames_from_one_chunk() {
        let mut decoder = BoundedSseDecoder::new(8);
        decoder.push_chunk(Bytes::from_static(b"data:a\n\ndata:b\n\n"));

        assert_eq!(expect_frame(decoder.decode_next()).data, "a");
        assert_eq!(expect_frame(decoder.decode_next()).data, "b");
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
    }

    #[test]
    fn rejects_unterminated_frame_across_chunks() {
        let mut decoder = BoundedSseDecoder::new(8);
        decoder.push_chunk(Bytes::from_static(b"1234"));
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
        decoder.push_chunk(Bytes::from_static(b"56789"));

        assert!(expect_error(decoder.decode_next()).contains("8-byte limit"));
    }

    #[test]
    fn counts_lines_retained_until_frame_boundary() {
        let mut decoder = BoundedSseDecoder::new(15);
        decoder.push_chunk(Bytes::from_static(b"data:a\ndata:b\n"));
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
        decoder.push_chunk(Bytes::from_static(b"x\n"));

        assert!(expect_error(decoder.decode_next()).contains("15-byte limit"));
    }

    #[test]
    fn preserves_multiline_data_crlf_and_event_name() {
        let mut decoder = BoundedSseDecoder::new(64);
        decoder.push_chunk(Bytes::from_static(
            b"event: update\r\ndata: first\r\ndata:second\r\n\r\n",
        ));

        let frame = expect_frame(decoder.decode_next());
        assert_eq!(frame.event_name.as_deref(), Some("update"));
        assert_eq!(frame.data, "first\nsecond");
    }

    #[test]
    fn ignores_invalid_utf8_line_without_resetting_frame() {
        let mut decoder = BoundedSseDecoder::new(64);
        decoder.push_chunk(Bytes::from_static(b"data:a\n\xff\ndata:b\n\n"));

        assert_eq!(expect_frame(decoder.decode_next()).data, "a\nb");
    }

    #[test]
    fn eof_ignores_unterminated_line_but_flushes_parsed_fields() {
        let mut decoder = BoundedSseDecoder::new(64);
        decoder.push_chunk(Bytes::from_static(b"event: update\ndata:a\nunfinished"));
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));

        let frame = decoder
            .flush_pending_frame()
            .expect("parsed fields before the unfinished line should flush");
        assert_eq!(frame.event_name.as_deref(), Some("update"));
        assert_eq!(frame.data, "a");
    }

    #[test]
    fn strict_endpoints_reject_truncated_frames_and_invalid_utf8_without_changing_legacy_mode() {
        let mut decoder = BoundedSseDecoder::new_strict(64);
        decoder.push_chunk(Bytes::from_static(b"data:a\n"));
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
        assert!(decoder.finish_strict().is_err());
        decoder.push_chunk(Bytes::from_static(b"\n"));
        assert_eq!(expect_frame(decoder.decode_next()).data, "a");
        assert!(decoder.finish_strict().is_ok());
        decoder.push_chunk(Bytes::from_static(b"data:\xff\n\n"));
        assert!(expect_error(decoder.decode_next()).contains("UTF-8"));
        let mut legacy = BoundedSseDecoder::new(64);
        legacy.push_chunk(Bytes::from_static(b"data:\xff\ndata:ok\n\n"));
        assert_eq!(expect_frame(legacy.decode_next()).data, "ok");
    }

    #[test]
    fn yields_completed_frame_before_later_same_chunk_overflow() {
        let mut decoder = BoundedSseDecoder::new(8);
        decoder.push_chunk(Bytes::from_static(b"data:a\n\n123456789"));

        assert_eq!(expect_frame(decoder.decode_next()).data, "a");
        assert!(expect_error(decoder.decode_next()).contains("8-byte limit"));
    }

    #[test]
    fn bounded_growth_is_geometric_and_never_exceeds_limit() {
        assert_eq!(bounded_growth_capacity(0, 1, 4096), 1024);
        assert_eq!(bounded_growth_capacity(1024, 1025, 4096), 2048);
        assert_eq!(bounded_growth_capacity(2048, 4095, 4096), 4096);
        assert_eq!(bounded_growth_capacity(4096, 4096, 4096), 4096);
    }

    #[test]
    fn stream_bom_consumes_the_existing_raw_frame_budget() {
        let wire = b"\xef\xbb\xbfdata:x\n\n";
        let mut exact = BoundedSseDecoder::new(wire.len());
        exact.push_chunk(Bytes::from_static(wire));
        assert_eq!(expect_frame(exact.decode_next()).data, "x");
        let mut too_small = BoundedSseDecoder::new(wire.len() - 1);
        too_small.push_chunk(Bytes::from_static(wire));
        assert!(matches!(too_small.decode_next(), DecodeStep::Error(_)));
    }

    #[test]
    fn bom_only_first_line_is_a_frame_boundary_without_refunding_raw_bytes() {
        let mut decoder = BoundedSseDecoder::new(8);
        decoder.push_chunk(Bytes::from_static(b"\xef\xbb\xbf\r\ndata:x\n\n"));
        assert_eq!(expect_frame(decoder.decode_next()).data, "x");
        let mut too_small = BoundedSseDecoder::new(4);
        too_small.push_chunk(Bytes::from_static(b"\xef\xbb\xbf\r\n"));
        assert!(matches!(too_small.decode_next(), DecodeStep::Error(_)));
    }

    #[test]
    fn later_bom_is_not_an_encoding_signature_but_data_bom_is_preserved() {
        let mut decoder = BoundedSseDecoder::new(128);
        decoder.push_chunk(Bytes::from_static(
            b"\xef\xbb\xbfdata:\xef\xbb\xbfx\n\n\xef\xbb\xbfdata:ignored\n\ndata:y\n\n",
        ));
        assert_eq!(expect_frame(decoder.decode_next()).data, "\u{feff}x");
        assert_eq!(expect_frame(decoder.decode_next()).data, "y");
        assert!(matches!(decoder.decode_next(), DecodeStep::NeedInput));
    }
}
