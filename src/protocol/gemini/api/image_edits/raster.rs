//! Bound each PNG before allocation. A mask uses OpenAI alpha on ingress,
//! but Google requires a black-and-white, non-transparent grayscale PNG.

use super::{Grid, MIB};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::codecs::png::{PngDecoder, PngEncoder};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, Limits, RgbaImage};
use sha2::{Digest, Sha256};
use std::io::Cursor;

const PNG_LIMIT: usize = 12 * MIB;
const IEND: &[u8] = b"\0\0\0\0IEND\xaeB\x60\x82";

pub(super) struct Budget {
    encoded: usize,
    decoded: usize,
}

pub(super) struct Raster(RgbaImage);

impl Budget {
    pub(super) fn new(encoded: usize) -> Self {
        Self {
            encoded,
            decoded: 256 * MIB,
        }
    }

    pub(super) fn decode(&mut self, data: &str) -> Option<Raster> {
        let limit = self.encoded.min(PNG_LIMIT);
        if data.len() > limit.div_ceil(3) * 4 {
            return None;
        }
        let bytes = STANDARD.decode(data).ok()?;
        if bytes.len() > limit || !bytes.ends_with(IEND) {
            return None;
        }
        self.encoded -= bytes.len();
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 * MIB as u64);
        let decoder = PngDecoder::with_limits(Cursor::new(bytes), limits).ok()?;
        if decoder.is_apng().ok()?
            || decoder.color_type().bytes_per_pixel() > decoder.color_type().channel_count()
        {
            return None;
        }
        let (w, h) = decoder.dimensions();
        self.decoded = self.decoded.checked_sub(w as usize * h as usize * 4)?;
        let mut rgba = DynamicImage::from_decoder(decoder).ok()?.into_rgba8();
        for pixel in rgba.pixels_mut() {
            if pixel[3] == 0 {
                pixel.0 = [0; 4];
            }
        }
        Some(Raster(rgba))
    }

    pub(super) fn mask(&mut self, data: &str, grid: Grid) -> Option<String> {
        let (w, h) = grid.wire;
        let mask = self.decode(data)?;
        if mask.dimensions() != grid.source {
            return None;
        }
        // Padding is protected black. Use the same translation as the base.
        let mut gray = vec![0; (w * h) as usize];
        let (left, top) = grid.origin;
        for (x, y, pixel) in mask.0.enumerate_pixels() {
            gray[((y + top) * w + left + x) as usize] = match pixel[3] {
                0 => 255,
                255 => 0,
                _ => return None,
            };
        }
        if !gray.contains(&255) {
            return None;
        }
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(&gray, w, h, ExtendedColorType::L8)
            .ok()?;
        Some(STANDARD.encode(bytes))
    }
}

impl Raster {
    pub(super) fn pad(self, grid: Grid) -> Self {
        let (w, h) = grid.wire;
        let (x, y) = grid.origin;
        let mut target = RgbaImage::from_pixel(w, h, image::Rgba([255; 4]));
        image::imageops::replace(&mut target, &self.0, i64::from(x), i64::from(y));
        Self(target)
    }

    pub(super) fn unpad(self, grid: Grid) -> Option<Self> {
        if self.dimensions() != grid.wire {
            return None;
        }
        if !grid.padded() {
            return Some(self);
        }
        let (w, h) = grid.source;
        let (x, y) = grid.origin;
        Some(Self(
            image::imageops::crop_imm(&self.0, x, y, w, h).to_image(),
        ))
    }

    pub(super) fn dimensions(&self) -> (u32, u32) {
        self.0.dimensions()
    }

    pub(super) fn digest(&self) -> [u8; 32] {
        Sha256::new()
            .chain_update(self.0.width().to_be_bytes())
            .chain_update(self.0.height().to_be_bytes())
            .chain_update(self.0.as_raw())
            .finalize()
            .into()
    }

    /// Full-canvas straight-alpha PNGs in native z-order. Reuse the bottom
    /// foreground as the accumulator; at most two decoded surfaces are live.
    pub(super) fn overlay(&mut self, top: Self) {
        debug_assert_eq!(self.dimensions(), top.dimensions());
        for (dst, src) in self.0.pixels_mut().zip(top.0.pixels()) {
            let alpha = u32::from(src[3]);
            if alpha == 0 {
                continue;
            }
            if alpha == 255 || dst[3] == 0 {
                *dst = *src;
                continue;
            }
            let front = alpha * 255;
            let back = u32::from(dst[3]) * (255 - alpha);
            let weight = front + back;
            for channel in 0..3 {
                let sum = front * u32::from(src[channel]) + back * u32::from(dst[channel]);
                dst[channel] = ((sum + weight / 2) / weight) as u8;
            }
            dst[3] = ((weight + 127) / 255) as u8;
        }
    }

    pub(super) fn encode_png(self) -> Option<String> {
        let (w, h) = self.dimensions();
        // A pair contains at most two 12 MiB PNGs, below the 32 MiB output cap.
        // A fixed slice also bounds writes if the composite compresses poorly.
        let mut bytes = vec![0; PNG_LIMIT];
        let mut cursor = Cursor::new(bytes.as_mut_slice());
        PngEncoder::new(&mut cursor)
            .write_image(&self.0, w, h, ExtendedColorType::Rgba8)
            .ok()?;
        let used = cursor.position() as usize;
        let png = &bytes[..used];
        png.ends_with(IEND).then(|| STANDARD.encode(png))
    }

    pub(super) fn valid_for(&self, role: &str) -> bool {
        let (mut clear, mut visible, mut opaque) = (false, false, true);
        for p in self.0.pixels() {
            clear |= p[3] == 0;
            visible |= p[3] != 0;
            opaque &= p[3] == 255;
        }
        match role {
            "background" => opaque,
            "object" | "foreground" => visible && clear,
            _ => visible,
        }
    }
}
