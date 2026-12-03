//! Pure-Rust in-memory image resizer and JPEG target-byte selector for Gemini Canvas edits.
//!
//! Replaces launching a headless Chromium process per image upload (`gemini-canvas-image-edit-encode.mjs`)
//! while preserving candidate long-edge dimensions, JPEG quality grid, alpha-over-black compositing,
//! and closest-byte selection semantics.

use super::MAX_SOURCE_BYTES;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, Rgb, RgbImage};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use std::time::Duration;
use tokio::sync::Semaphore;

const MAX_DECODED_PIXELS: u64 = 64_000_000;

const CANDIDATE_SIZES: [u32; 23] = [
    1152, 1170, 1180, 1190, 1197, 1200, 1210, 1214, 1215, 1216, 1217, 1218, 1219, 1220, 1221, 1222,
    1223, 1224, 1240, 1260, 1280, 1320, 1400,
];

const COARSE_INDICES: [usize; 5] = [0, 5, 13, 19, 22];

const CANDIDATE_QUALITIES: [(u8, f64); 5] =
    [(84, 0.84), (85, 0.85), (86, 0.86), (90, 0.90), (92, 0.92)];

static NATIVE_ENCODE_SLOTS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

struct SelectedCandidate {
    width: u32,
    height: u32,
    long_edge: u32,
    quality_fraction: f64,
    bytes: Vec<u8>,
    diff: usize,
}

impl SelectedCandidate {
    fn is_better_than(&self, current: &Self) -> bool {
        self.diff < current.diff
            || (self.diff == current.diff && self.bytes.len() > current.bytes.len())
    }
}

fn to_canvas_rgb8(decoded: DynamicImage) -> RgbImage {
    match decoded {
        DynamicImage::ImageRgb8(rgb) => rgb,
        other => {
            let rgba = other.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut rgb = RgbImage::new(w, h);
            for (x, y, px) in rgba.enumerate_pixels() {
                let a = u16::from(px[3]);
                let blend = |ch: u8| -> u8 { ((u16::from(ch) * a + 127) / 255) as u8 };
                rgb.put_pixel(x, y, Rgb([blend(px[0]), blend(px[1]), blend(px[2])]));
            }
            rgb
        }
    }
}

fn target_dimensions(source_width: u32, source_height: u32, long_edge: u32) -> (u32, u32) {
    let aspect = f64::from(source_width) / f64::from(source_height);
    if aspect >= 1.0 {
        let height = ((f64::from(long_edge) / aspect).round() as u32).max(1);
        (long_edge, height)
    } else {
        let width = ((f64::from(long_edge) * aspect).round() as u32).max(1);
        (width, long_edge)
    }
}

fn evaluate_long_edge(
    source_rgb: &RgbImage,
    long_edge: u32,
    target_bytes: usize,
) -> Option<SelectedCandidate> {
    let (width, height) = target_dimensions(source_rgb.width(), source_rgb.height(), long_edge);
    let resized = image::imageops::resize(source_rgb, width, height, FilterType::Triangle);
    let raw = resized.as_raw();
    let mut best_for_size: Option<SelectedCandidate> = None;

    for (quality_u8, quality_fraction) in CANDIDATE_QUALITIES {
        let mut buf = Vec::with_capacity(target_bytes.min(262_144));
        let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality_u8);
        if encoder
            .encode(raw, width, height, ColorType::Rgb8.into())
            .is_err()
            || buf.is_empty()
        {
            continue;
        }
        let diff = buf.len().abs_diff(target_bytes);
        let candidate = SelectedCandidate {
            width,
            height,
            long_edge,
            quality_fraction,
            bytes: buf,
            diff,
        };
        if best_for_size
            .as_ref()
            .is_none_or(|cur| candidate.is_better_than(cur))
        {
            best_for_size = Some(candidate);
        }
    }

    best_for_size
}

fn encode_closest_jpeg_sync(source_bytes: &[u8], target_bytes: usize) -> Option<(Vec<u8>, Value)> {
    if source_bytes.is_empty() || source_bytes.len() > MAX_SOURCE_BYTES {
        return None;
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(source_bytes))
        .with_guessed_format()
        .ok()?;
    let (source_width, source_height) = reader.into_dimensions().ok()?;
    if source_width == 0
        || source_height == 0
        || u64::from(source_width).saturating_mul(u64::from(source_height)) > MAX_DECODED_PIXELS
    {
        return None;
    }

    let decoded = image::load_from_memory(source_bytes).ok()?;
    let source_rgb = to_canvas_rgb8(decoded);

    let mut visited = [false; CANDIDATE_SIZES.len()];
    let mut best_idx = 0usize;
    let mut best: Option<SelectedCandidate> = None;

    for idx in COARSE_INDICES {
        visited[idx] = true;
        if let Some(cand) = evaluate_long_edge(&source_rgb, CANDIDATE_SIZES[idx], target_bytes) {
            if best.as_ref().is_none_or(|cur| cand.is_better_than(cur)) {
                best_idx = idx;
                best = Some(cand);
            }
        }
    }

    let fine_start = best_idx.saturating_sub(4);
    let fine_end = (best_idx + 4).min(CANDIDATE_SIZES.len() - 1);
    for idx in fine_start..=fine_end {
        if visited[idx] {
            continue;
        }
        visited[idx] = true;
        if let Some(cand) = evaluate_long_edge(&source_rgb, CANDIDATE_SIZES[idx], target_bytes) {
            if best.as_ref().is_none_or(|cur| cand.is_better_than(cur)) {
                best = Some(cand);
            }
        }
    }

    let chosen = best?;
    let sha256 = hex::encode(Sha256::digest(&chosen.bytes));
    let byte_len = chosen.bytes.len();
    let report = json!({
        "ok": true,
        "engine": "rust-native",
        "outputSha256": sha256,
        "sourceWidth": source_width,
        "sourceHeight": source_height,
        "targetBytes": target_bytes,
        "selected": {
            "width": chosen.width,
            "height": chosen.height,
            "longEdge": chosen.long_edge,
            "quality": chosen.quality_fraction,
            "byteLength": byte_len,
            "diff": chosen.diff,
        },
    });
    let meta = json!({
        "engine": "rust-native",
        "stdout": report.to_string(),
        "stderr": "",
        "used": true,
    });
    Some((chosen.bytes, meta))
}

pub(super) async fn encode_closest_jpeg(
    source_bytes: &[u8],
    target_bytes: usize,
) -> Option<(Vec<u8>, Value)> {
    if source_bytes.is_empty() || source_bytes.len() > MAX_SOURCE_BYTES {
        return None;
    }
    let permit = tokio::time::timeout(Duration::from_secs(45), NATIVE_ENCODE_SLOTS.acquire())
        .await
        .ok()?
        .ok()?;
    let owned = source_bytes.to_vec();
    tokio::task::spawn_blocking(move || {
        // Cancellation drops the join waiter, not an already-running blocking task.
        let _permit = permit;
        encode_closest_jpeg_sync(&owned, target_bytes)
    })
    .await
    .ok()
    .flatten()
}
