//! Image pipeline: the UI only ever receives a tiny JPEG thumbnail. The full-resolution
//! image is stored as encrypted PNG bytes and is decoded again only when it is pasted
//! or saved (inside Rust, never through the WebView).

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use std::io::Cursor;

pub const THUMB_MAX: u32 = 320;
/// Images larger than this (raw RGBA bytes, ~8K screens) are ignored to protect RAM.
pub const MAX_RAW_BYTES: usize = 96 * 1024 * 1024;

pub struct ProcessedImage {
    pub png: Vec<u8>,
    pub thumb_data_uri: String,
}

/// Some Windows DIB sources report alpha = 0 for every pixel (fully transparent).
/// If *all* alpha values are zero the image is treated as opaque.
pub fn fix_zero_alpha(rgba: &mut [u8]) {
    if rgba.chunks_exact(4).all(|p| p[3] == 0) {
        for p in rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
}

/// Composites an RGBA image onto a white background and returns RGB pixels.
fn flatten_on_white(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = image::RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as u32;
        let inv = 255 - a;
        out.put_pixel(
            x,
            y,
            image::Rgb([
                ((px[0] as u32 * a + 255 * inv) / 255) as u8,
                ((px[1] as u32 * a + 255 * inv) / 255) as u8,
                ((px[2] as u32 * a + 255 * inv) / 255) as u8,
            ]),
        );
    }
    out
}

pub fn process_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Result<ProcessedImage, String> {
    fix_zero_alpha(&mut rgba);
    let buffer = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, rgba)
        .ok_or_else(|| "Invalid image buffer".to_string())?;

    let mut png: Vec<u8> = Vec::new();
    buffer
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("PNG encode error: {}", e))?;

    // JPEG has no alpha channel. `to_rgb8()` would drop it and leave the raw RGB
    // values of transparent pixels, which for most PNG logos are 0,0,0 - a
    // transparent logo showed up on a black square. Flattening onto white first
    // matches how the image looks in Explorer and in the apps it is pasted into.
    let thumb_rgba = DynamicImage::ImageRgba8(buffer).thumbnail(THUMB_MAX, THUMB_MAX);
    let thumb = flatten_on_white(&thumb_rgba);
    let mut jpg: Vec<u8> = Vec::new();
    DynamicImage::ImageRgb8(thumb)
        .write_to(&mut Cursor::new(&mut jpg), ImageFormat::Jpeg)
        .map_err(|e| format!("Thumbnail encode error: {}", e))?;

    Ok(ProcessedImage {
        png,
        thumb_data_uri: format!("data:image/jpeg;base64,{}", BASE64.encode(&jpg)),
    })
}

/// Reads only the header: true when the decoded pixels stay within
/// [`MAX_RAW_BYTES`].
pub fn fits_in_memory(png: &[u8]) -> bool {
    image::ImageReader::new(Cursor::new(png))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some_and(|(w, h)| u64::from(w) * u64::from(h) <= MAX_RAW_BYTES as u64 / 4)
}

/// Decodes stored PNG bytes back to raw RGBA pixels: (width, height, rgba).
pub fn decode_png(png: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::load_from_memory(png).map_err(|e| format!("PNG decode error: {}", e))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(w: u32, h: u32, alpha: u8) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for i in 0..(w * h) {
            v.extend_from_slice(&[(i % 251) as u8, (i % 13) as u8, 77, alpha]);
        }
        v
    }

    #[test]
    fn png_roundtrip_keeps_pixels_and_thumbnail_is_small() {
        let raw = sample(640, 480, 255);
        let p = process_rgba(640, 480, raw.clone()).unwrap();
        let (w, h, back) = decode_png(&p.png).unwrap();
        assert_eq!((w, h), (640, 480));
        assert_eq!(back, raw);
        assert!(p.thumb_data_uri.starts_with("data:image/jpeg;base64,"));
        assert!(p.thumb_data_uri.len() < 200_000);
    }

    #[test]
    fn all_zero_alpha_becomes_opaque() {
        let mut raw = sample(4, 4, 0);
        fix_zero_alpha(&mut raw);
        assert!(raw.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn partial_alpha_is_left_alone() {
        let mut raw = sample(2, 2, 0);
        raw[3] = 10;
        let before = raw.clone();
        fix_zero_alpha(&mut raw);
        assert_eq!(raw, before);
    }
}
