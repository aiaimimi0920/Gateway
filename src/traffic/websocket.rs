//! Passive RFC 6455 data-frame payload counter, between TLS and tungstenite.
//! Never read ahead or retain payload bytes. Negotiation, validation, message
//! limits and inflation remain entirely in the existing protocol library.
use super::Attempt;
use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

#[derive(Default)]
struct Frames {
    header: [u8; 14],
    used: usize,
    remaining: u64,
    control: bool,
}

impl Frames {
    fn account(&mut self, mut data: &[u8]) -> (u64, bool) {
        let mut bytes = 0;
        let mut compressed = false;
        while !data.is_empty() {
            if self.remaining > 0 {
                let count = self.remaining.min(data.len() as u64);
                self.remaining -= count;
                data = &data[count as usize..];
                if !self.control {
                    bytes += count;
                }
                continue;
            }
            if self.used < 2 {
                let n = (2 - self.used).min(data.len());
                self.header[self.used..self.used + n].copy_from_slice(&data[..n]);
                self.used += n;
                data = &data[n..];
                if self.used < 2 {
                    break;
                }
            }
            let size = self.header[1] & 127;
            let extended = match size {
                126 => 2,
                127 => 8,
                _ => 0,
            };
            let header_len = 2 + extended + if self.header[1] & 128 != 0 { 4 } else { 0 };
            let n = (header_len - self.used).min(data.len());
            self.header[self.used..self.used + n].copy_from_slice(&data[..n]);
            self.used += n;
            data = &data[n..];
            if self.used < header_len {
                break;
            }
            self.control = self.header[0] & 8 != 0;
            compressed |= !self.control && self.header[0] & 64 != 0;
            self.remaining = if extended == 0 {
                u64::from(size)
            } else {
                self.header[2..2 + extended]
                    .iter()
                    .fold(0, |len, &b| (len << 8) | u64::from(b))
            };
            self.used = 0;
        }
        (bytes, compressed)
    }
}

pub(crate) struct Wire<T> {
    inner: T,
    incoming: Frames,
    outgoing: Frames,
    turn: Option<Attempt>,
}

impl<T> Wire<T> {
    pub(crate) fn new(inner: T) -> Self {
        Self {
            inner,
            incoming: Frames::default(),
            outgoing: Frames::default(),
            turn: None,
        }
    }

    // No HTTP handshake or idle socket can keep a finished audit alive.
    pub(crate) fn attach(&mut self, attempt: Option<Attempt>) {
        self.turn = attempt;
    }
}

impl Attempt {
    pub(crate) fn ws_sent(&self, len: usize, incremental: bool, automatic: bool) {
        self.update(|a| {
            a.request_decoded_bytes += len as u64;
            a.incremental |= incremental;
            a.automatic |= automatic;
        });
    }

    pub(crate) fn ws_received(&self, len: usize) {
        self.update(|a| a.response_observed_bytes += len as u64);
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Wire<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let start = buf.filled().len();
        let result = Pin::new(&mut self.inner).poll_read(cx, buf);
        let this = &mut *self;
        if let (Poll::Ready(Ok(())), Some(a)) = (&result, &this.turn) {
            let (len, compressed) = this.incoming.account(&buf.filled()[start..]);
            a.update(|hop| {
                hop.response_wire_bytes += len;
                if compressed {
                    hop.response_encoding = "permessage-deflate".into();
                }
            });
        }
        result
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Wire<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.inner).poll_write(cx, buf);
        let this = &mut *self;
        if let (Poll::Ready(Ok(n)), Some(a)) = (&result, &this.turn) {
            let (len, compressed) = this.outgoing.account(&buf[..*n]);
            a.update(|hop| {
                hop.request_wire_bytes += len;
                if compressed {
                    hop.request_encoding = "permessage-deflate".into();
                }
            });
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_frames_split_mask_and_extended_lengths_exclude_control() {
        for size in [0, 1, 125, 126, 65535, 65536] {
            let mut frames = vec![0x41];
            match size {
                0..=125 => frames.push(0x80 | size as u8),
                126..=65535 => {
                    frames.push(254);
                    frames.extend((size as u16).to_be_bytes());
                }
                _ => {
                    frames.push(255);
                    frames.extend((size as u64).to_be_bytes());
                }
            }
            frames.extend([1, 2, 3, 4]);
            frames.resize(frames.len() + size, 42);
            frames.extend([0x89, 1, 33, 0x80, 2, 97, 98, 0x8a, 0]);
            for step in [1, 3, 13, 4096, frames.len()] {
                let mut counter = Frames::default();
                let mut count = 0;
                let mut compressed = false;
                for chunk in frames.chunks(step) {
                    let (n, deflated) = counter.account(chunk);
                    count += n;
                    compressed |= deflated;
                }
                assert_eq!(count, size as u64 + 2);
                assert!(compressed);
            }
        }
    }
}
