//! Bound each PNG before allocation. A mask uses OpenAI alpha on ingress,
//! but Google requires a black-and-white, non-transparent grayscale PNG.

use super::MIB;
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

pub(super) struct Raster {
    image: RgbaImage,
    has_opaque: bool,
    has_transparent: bool,
}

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
        let mut has_opaque = false;
        let mut has_transparent = false;
        for pixel in rgba.pixels_mut() {
            if pixel[3] == 0 {
                pixel.0 = [0; 4];
                has_transparent = true;
            } else {
                has_opaque = true;
            }
        }
        Some(Raster {
            image: rgba,
            has_opaque,
            has_transparent,
        })
    }
}

impl Raster {
    pub(super) fn mask(
        self,
        canvas: (u32, u32),
        remaining: &mut usize,
    ) -> Option<(String, [u8; 32])> {
        let (w, h) = canvas;
        if self.dimensions() != canvas || w.min(h) < 16 {
            return None;
        }
        let mut gray = Vec::with_capacity((w * h) as usize);
        let mut digest = Sha256::new()
            .chain_update(w.to_be_bytes())
            .chain_update(h.to_be_bytes());
        let mut hash_buf = [0u8; 4096];
        let mut hash_pos = 0usize;
        let mut has_white = false;
        for pixel in self.image.pixels() {
            let value = match pixel[3] {
                0 => {
                    has_white = true;
                    255u8
                }
                255 => 0,
                _ => return None,
            };
            gray.push(value);
            hash_buf[hash_pos..hash_pos + 4].copy_from_slice(&[value, value, value, 255]);
            hash_pos += 4;
            if hash_pos == hash_buf.len() {
                digest.update(&hash_buf);
                hash_pos = 0;
            }
        }
        if hash_pos > 0 {
            digest.update(&hash_buf[..hash_pos]);
        }
        if !has_white {
            return None;
        }
        let data = encode(&gray, w, h, ExtendedColorType::L8, remaining)?;
        Some((data, digest.finalize().into()))
    }

    pub(super) fn dimensions(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    pub(super) fn digest(&self) -> [u8; 32] {
        Sha256::new()
            .chain_update(self.image.width().to_be_bytes())
            .chain_update(self.image.height().to_be_bytes())
            .chain_update(self.image.as_raw())
            .finalize()
            .into()
    }

    pub(super) fn valid_output(&self, transparent: bool) -> bool {
        self.has_opaque && (!transparent || self.has_transparent)
    }

    pub(super) fn encode_png(self, remaining: &mut usize) -> Option<String> {
        let (w, h) = self.dimensions();
        encode(&self.image, w, h, ExtendedColorType::Rgba8, remaining)
    }
}

fn encode(
    pixels: &[u8],
    w: u32,
    h: u32,
    color: ExtendedColorType,
    remaining: &mut usize,
) -> Option<String> {
    struct BoundedPng {
        bytes: Vec<u8>,
        limit: usize,
    }
    impl std::io::Write for BoundedPng {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if buf.len() > self.limit.saturating_sub(self.bytes.len()) {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
            self.bytes.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut out = BoundedPng {
        bytes: Vec::with_capacity(64 * 1024),
        limit: PNG_LIMIT.min(*remaining),
    };
    PngEncoder::new(&mut out)
        .write_image(pixels, w, h, color)
        .ok()?;
    *remaining = remaining.checked_sub(out.bytes.len())?;
    out.bytes
        .ends_with(IEND)
        .then(|| STANDARD.encode(&out.bytes))
}
