use std::io::Cursor;

use apex_core::PhysicalSize;
use apex_scene::{Bitmap, BitmapError, BitmapFormat};
use image::metadata::Cicp;
use image::{ImageFormat, ImageReader, Limits};
use thiserror::Error;

pub(crate) const MAX_ENCODED_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const MAX_AXIS: u32 = 4096;

/// A static or animated image could not be converted to a paintable bitmap.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DecodeError {
    /// The compressed input exceeds the encoded byte limit.
    #[error("Encoded image has {0} bytes; the limit is {MAX_ENCODED_BYTES}.")]
    EncodedLength(usize),
    /// The input is not a recognized PNG, JPEG, WebP, GIF or ICO image.
    #[error("Only PNG, JPEG, WebP, GIF and ICO images are accepted.")]
    Format,
    /// The decoded animation exceeds the frame count or total decoded byte budget.
    #[error("Decoded animation exceeds the frame or memory budget.")]
    AnimationBudget,
    /// The background decoder queue is full or the worker is unavailable.
    #[error("Background image decoder queue is full or unavailable.")]
    DecoderBusy,
    /// The codec rejected the data, size limits or color space.
    #[error("Could not decode the image.")]
    Decode(#[from] image::ImageError),
    /// The decoded pixels do not fit the scene's bitmap contract.
    #[error("Could not store the decoded image as a bitmap.")]
    Bitmap(#[from] BitmapError),
}

/// Decodes bytes as an sRGB bitmap with straight alpha, inferring the codec from the data.
///
/// Accepts PNG, JPEG, WebP, GIF and ICO. Animated inputs yield only a static poster image.
/// Recognized CICP color spaces are mapped to sRGB. EXIF orientation and ICC profiles
/// are not applied. Decode off the UI thread for images that are not preloaded.
///
/// # Errors
/// Returns an error for unsupported, malformed or oversized inputs (over 32 MiB encoded
/// or over 4096 pixels on either axis), or a color space the codec cannot convert.
pub fn decode_bitmap(bytes: &[u8]) -> Result<Bitmap, DecodeError> {
    if bytes.len() > MAX_ENCODED_BYTES {
        return Err(DecodeError::EncodedLength(bytes.len()));
    }
    let format = image::guess_format(bytes).map_err(|_| DecodeError::Format)?;
    if !matches!(
        format,
        ImageFormat::Png
            | ImageFormat::Jpeg
            | ImageFormat::WebP
            | ImageFormat::Gif
            | ImageFormat::Ico
    ) {
        return Err(DecodeError::Format);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_AXIS);
    limits.max_image_height = Some(MAX_AXIS);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    // shortcut: decode a static poster and use codec color metadata until animated assets and ICC land.
    let mut image = reader.decode()?;
    if image.color_space() != Cicp::SRGB {
        image.apply_color_space(Cicp::SRGB, Default::default())?;
    }
    let pixels = image.into_rgba8();
    let (width, height) = pixels.dimensions();
    Ok(Bitmap::new(
        PhysicalSize::new(width, height),
        BitmapFormat::Rgba8Srgb,
        pixels.into_raw(),
    )?)
}
