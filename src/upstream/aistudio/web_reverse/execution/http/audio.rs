//! AI Studio emits little-endian PCM despite its audio/l16 label. No browser or disk media files.
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::parts::{media_bytes, OUTPUT_MEDIA_LIMIT};
use super::Fail;
use crate::upstream::producer_browser_worker_tree::ProcessTreeGuard;

#[cfg(test)]
mod tests;

const MP3_LIMIT: usize = 8 * 1024 * 1024;
const MP3_TIMEOUT: Duration = Duration::from_secs(15);
const ENCODE_FAILED: Fail = Fail("aistudio_http_audio_encode_failed");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AudioFormat {
    Wav,
    Pcm,
    Mp3,
}

/// The encoder is host configuration (trusted env or absolute PATH entries), never request input.
fn find_encoder(
    configured: Option<PathBuf>,
    search: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if let Some(file) = configured {
        return (file.is_absolute() && file.is_file()).then_some(file);
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    std::env::split_paths(&search?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Validate the requested format and resolve MP3's encoder before any network request.
pub(super) fn audio_format(
    format: Option<&str>,
) -> Result<Option<(AudioFormat, Option<PathBuf>)>, Fail> {
    let format = match format {
        None => return Ok(None),
        Some("wav") => AudioFormat::Wav,
        Some("pcm") => AudioFormat::Pcm,
        Some("mp3") => AudioFormat::Mp3,
        Some(_) => return Err(Fail("aistudio_http_audio_format_unsupported")),
    };
    if format != AudioFormat::Mp3 {
        return Ok(Some((format, None)));
    }
    let configured = std::env::var_os("AISTUDIO_FFMPEG_BIN").map(PathBuf::from);
    let encoder = find_encoder(configured, std::env::var_os("PATH"));
    let encoder = encoder.ok_or(Fail("aistudio_http_audio_encoder_missing"))?;
    Ok(Some((format, Some(encoder))))
}

fn mime_param(mime: &str, name: &str) -> Option<u32> {
    mime.split(';').skip(1).find_map(|param| {
        let value = param.trim_start().strip_prefix(name)?.strip_prefix('=')?;
        let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

fn wav(bytes: &[u8], rate: u32, channels: u16) -> Vec<u8> {
    let size = bytes.len() as u32;
    let mut out = Vec::with_capacity(44 + bytes.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

async fn exchange_pcm(
    mut stdin: impl AsyncWrite + Unpin,
    stdout: impl AsyncRead + Unpin,
    bytes: &[u8],
) -> Result<Vec<u8>, Fail> {
    // Drop stdin as soon as the last byte is written. A short write is a
    // failure even if the encoder returns a playable prefix and exits zero.
    let write = async move {
        stdin.write_all(bytes).await.map_err(|_| ENCODE_FAILED)?;
        stdin.flush().await.map_err(|_| ENCODE_FAILED)
    };
    let read = async move {
        let mut out = Vec::new();
        stdout
            .take(MP3_LIMIT as u64 + 1)
            .read_to_end(&mut out)
            .await
            .map_err(|_| ENCODE_FAILED)?;
        if out.is_empty() || out.len() > MP3_LIMIT {
            return Err(ENCODE_FAILED);
        }
        Ok(out)
    };
    // Either pipe can block on the other. Stop both immediately on error.
    let ((), out) = tokio::try_join!(write, read)?;
    Ok(out)
}

/// Pipe-only encoding: network protocols are disabled and no temporary media files are written.
async fn encode_mp3(
    bytes: Vec<u8>,
    rate: u32,
    channels: u16,
    encoder: &Path,
) -> Result<Vec<u8>, Fail> {
    let (rate, channels) = (rate.to_string(), channels.to_string());
    let mut command = tokio::process::Command::new(encoder);
    command
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-protocol_whitelist",
            "pipe",
        ])
        .args([
            "-f", "s16le", "-ar", &rate, "-ac", &channels, "-i", "pipe:0",
        ])
        .args([
            "-f",
            "mp3",
            "-codec:a",
            "libmp3lame",
            "-b:a",
            "128k",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    // Both guards stay in this future: caller cancellation also terminates
    // the direct child and its job/process group, without a detached task.
    let mut tree = ProcessTreeGuard::prepare(&mut command).map_err(|_| ENCODE_FAILED)?;
    let mut child = command.spawn().map_err(|_| ENCODE_FAILED)?;
    let work = async {
        tree.attach(&child).map_err(|_| ENCODE_FAILED)?;
        let stdin = child.stdin.take().ok_or(ENCODE_FAILED)?;
        let stdout = child.stdout.take().ok_or(ENCODE_FAILED)?;
        let wait = async {
            let status = child.wait().await.map_err(|_| ENCODE_FAILED)?;
            status.success().then_some(()).ok_or(ENCODE_FAILED)
        };
        let (out, ()) = tokio::try_join!(exchange_pcm(stdin, stdout, &bytes), wait)?;
        Ok::<_, Fail>(out)
    };
    if let Ok(Ok(out)) = tokio::time::timeout(MP3_TIMEOUT, work).await {
        return Ok(out);
    }
    tree.terminate();
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
    Err(ENCODE_FAILED)
}

pub(super) async fn format_audio(
    mut response: Value,
    format: Option<(AudioFormat, Option<PathBuf>)>,
) -> Result<Value, Fail> {
    let Some((format, encoder)) = format else {
        return Ok(response);
    };
    let invalid = || Fail("aistudio_http_audio_response_invalid");
    if response
        .pointer("/candidates/0/finishReason")
        .and_then(Value::as_str)
        != Some("STOP")
    {
        return Err(Fail("aistudio_http_audio_incomplete"));
    }
    let parts = response
        .pointer_mut("/candidates/0/content/parts")
        .and_then(Value::as_array_mut);
    let parts = parts
        .filter(|p| p.len() == 1 && p[0].get("inlineData").is_some())
        .ok_or_else(invalid)?;
    let media = &parts[0]["inlineData"];
    let bytes = media_bytes(&media["data"], OUTPUT_MEDIA_LIMIT)?;
    let mime = media["mimeType"]
        .as_str()
        .ok_or_else(invalid)?
        .to_ascii_lowercase();
    let base = mime.split(';').next().unwrap_or_default();
    if base != "audio/l16" && base != "audio/pcm" {
        let passthrough = format == AudioFormat::Wav && mime == "audio/wav"
            || format == AudioFormat::Mp3 && mime == "audio/mpeg";
        return if passthrough {
            Ok(response)
        } else {
            Err(invalid())
        };
    }
    let rate = mime_param(&mime, "rate").filter(|r| (8000..=96000).contains(r));
    let channels = mime_param(&mime, "channels").unwrap_or(1);
    let (Some(rate), true) = (rate, channels == 1 || channels == 2) else {
        return Err(invalid());
    };
    let channels = channels as u16;
    if bytes.len() % (usize::from(channels) * 2) != 0 {
        return Err(invalid());
    }
    let (output, mime_type) = match format {
        AudioFormat::Pcm => (bytes, format!("audio/pcm;rate={rate};channels={channels}")),
        AudioFormat::Wav => (wav(&bytes, rate, channels), "audio/wav".to_owned()),
        AudioFormat::Mp3 => {
            let encoder = encoder.ok_or(Fail("aistudio_http_audio_encoder_missing"))?;
            (
                encode_mp3(bytes, rate, channels, &encoder).await?,
                "audio/mpeg".to_owned(),
            )
        }
    };
    parts[0] = json!({"inlineData": {"mimeType": mime_type, "data": STANDARD.encode(output)}});
    Ok(response)
}
