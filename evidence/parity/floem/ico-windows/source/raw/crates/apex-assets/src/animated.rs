//! Multi-frame animated image decoding (GIF / animated WebP) with deterministic playback sampling.

use std::io::Cursor;
use std::time::Duration;

use apex_core::PhysicalSize;
use apex_scene::{Bitmap, BitmapFormat};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder, ImageFormat, Limits};

use crate::decode::{DecodeError, MAX_AXIS, MAX_ENCODED_BYTES, decode_bitmap};

/// 最大允许解码的动画帧数，防止畸形动图引发内存爆炸。
const MAX_ANIMATION_FRAMES: usize = 256;
/// 单个动画资源解压后的最大像素字节总预算（128 MiB）。
const MAX_ANIMATION_BYTES: usize = 128 * 1024 * 1024;
/// 帧延迟为 0ms 时回退至浏览器通用的 100ms 间隔。
const ZERO_DELAY_FALLBACK: Duration = Duration::from_millis(100);

/// One decoded animation frame paired with its display duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimationFrame {
    bitmap: Bitmap,
    delay: Duration,
}

impl AnimationFrame {
    /// Creates an animation frame from a decoded [`Bitmap`] and frame display duration.
    #[must_use]
    pub const fn new(bitmap: Bitmap, delay: Duration) -> Self {
        Self { bitmap, delay }
    }

    /// Returns the decoded sRGB bitmap for this frame.
    #[must_use]
    pub const fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }

    /// Returns how long this frame remains visible before advancing.
    #[must_use]
    pub const fn delay(&self) -> Duration {
        self.delay
    }
}

/// Static or multi-frame animated image sequence with deterministic timeline sampling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimatedBitmap {
    frames: Vec<AnimationFrame>,
    total_duration: Duration,
    loop_count: Option<u32>,
}

impl AnimatedBitmap {
    /// Builds an [`AnimatedBitmap`] from validated frames and an optional loop count (`None` = infinite).
    #[must_use]
    pub fn from_frames(frames: Vec<AnimationFrame>, loop_count: Option<u32>) -> Self {
        let total_duration = frames
            .iter()
            .fold(Duration::ZERO, |acc, frame| acc.saturating_add(frame.delay));
        Self {
            frames,
            total_duration,
            loop_count,
        }
    }

    /// Wraps a single static [`Bitmap`] as a non-animated one-frame sequence.
    #[must_use]
    pub fn static_frame(bitmap: Bitmap) -> Self {
        Self::from_frames(vec![AnimationFrame::new(bitmap, Duration::ZERO)], Some(1))
    }

    /// All decoded frames in presentation order.
    #[must_use]
    pub fn frames(&self) -> &[AnimationFrame] {
        &self.frames
    }

    /// Number of decoded frames.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Returns `true` if this asset contains more than one animation frame.
    #[must_use]
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Total duration of one full playback cycle.
    #[must_use]
    pub const fn total_duration(&self) -> Duration {
        self.total_duration
    }

    /// Optional repeat limit (`None` indicates infinite looping).
    #[must_use]
    pub const fn loop_count(&self) -> Option<u32> {
        self.loop_count
    }

    /// Samples the frame active at `elapsed` without mutating internal playback state.
    #[must_use]
    pub fn frame_at(&self, elapsed: Duration) -> Option<&AnimationFrame> {
        if self.frames.is_empty() {
            return None;
        }
        if self.frames.len() == 1 || self.total_duration.is_zero() {
            return self.frames.first();
        }
        let cycle_ns = self.total_duration.as_nanos();
        let elapsed_ns = elapsed.as_nanos();
        // 有限循环播放超过总时长后停留在最后一帧。
        if let Some(loops) = self.loop_count {
            let max_ns = cycle_ns.saturating_mul(u128::from(loops));
            if elapsed_ns >= max_ns {
                return self.frames.last();
            }
        }
        let mut cursor = elapsed_ns % cycle_ns;
        for frame in &self.frames {
            let step = frame.delay.as_nanos();
            if cursor < step {
                return Some(frame);
            }
            cursor = cursor.saturating_sub(step);
        }
        self.frames.last()
    }
}

/// Decodes a static or animated PNG, JPEG, WebP, GIF, or ICO image within strict size and frame budgets.
///
/// Multi-frame GIF and animated WebP inputs yield every composited frame and its delay; static
/// inputs yield a single-frame [`AnimatedBitmap`].
///
/// # Errors
/// Returns [`DecodeError`] when bytes are malformed, unsupported, or exceed encoded, axis, frame,
/// or decoded pixel memory budgets.
pub fn decode_animated(bytes: &[u8]) -> Result<AnimatedBitmap, DecodeError> {
    if bytes.len() > MAX_ENCODED_BYTES {
        return Err(DecodeError::EncodedLength(bytes.len()));
    }
    let format = image::guess_format(bytes).map_err(|_| DecodeError::Format)?;
    match format {
        ImageFormat::Gif => decode_gif_frames(bytes),
        ImageFormat::WebP => decode_webp_frames(bytes),
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Ico => {
            Ok(AnimatedBitmap::static_frame(decode_bitmap(bytes)?))
        }
        _ => Err(DecodeError::Format),
    }
}

fn decode_gif_frames(bytes: &[u8]) -> Result<AnimatedBitmap, DecodeError> {
    let mut decoder = GifDecoder::new(Cursor::new(bytes))?;
    apply_limits(&mut decoder)?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height)?;
    collect_frames(decoder.into_frames())
}

fn decode_webp_frames(bytes: &[u8]) -> Result<AnimatedBitmap, DecodeError> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes))?;
    apply_limits(&mut decoder)?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height)?;
    if decoder.has_animation() {
        collect_frames(decoder.into_frames())
    } else {
        Ok(AnimatedBitmap::static_frame(decode_bitmap(bytes)?))
    }
}

fn apply_limits(decoder: &mut impl ImageDecoder) -> Result<(), DecodeError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_AXIS);
    limits.max_image_height = Some(MAX_AXIS);
    limits.max_alloc = Some(MAX_ANIMATION_BYTES as u64);
    decoder.set_limits(limits)?;
    Ok(())
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), DecodeError> {
    if width == 0 || height == 0 || width > MAX_AXIS || height > MAX_AXIS {
        return Err(DecodeError::AnimationBudget);
    }
    Ok(())
}

fn collect_frames(frames: image::Frames<'_>) -> Result<AnimatedBitmap, DecodeError> {
    let mut decoded = Vec::new();
    let mut total_bytes: usize = 0;
    for next in frames {
        if decoded.len() >= MAX_ANIMATION_FRAMES {
            return Err(DecodeError::AnimationBudget);
        }
        let frame = next?;
        let delay_raw = Duration::from(frame.delay());
        let delay = if delay_raw.is_zero() {
            ZERO_DELAY_FALLBACK
        } else {
            delay_raw
        };
        let buffer = frame.into_buffer();
        let (width, height) = buffer.dimensions();
        validate_dimensions(width, height)?;
        let raw = buffer.into_raw();
        total_bytes = total_bytes.saturating_add(raw.len());
        if total_bytes > MAX_ANIMATION_BYTES {
            return Err(DecodeError::AnimationBudget);
        }
        let bitmap = Bitmap::new(
            PhysicalSize::new(width, height),
            BitmapFormat::Rgba8Srgb,
            raw,
        )?;
        decoded.push(AnimationFrame::new(bitmap, delay));
    }
    if decoded.is_empty() {
        return Err(DecodeError::Format);
    }
    let loop_count = if decoded.len() > 1 { None } else { Some(1) };
    Ok(AnimatedBitmap::from_frames(decoded, loop_count))
}

#[cfg(test)]
#[path = "animated_tests.rs"]
mod tests;
