//! Standard QR encoding and one immutable native image per rendered configuration.

use std::sync::{Arc, Mutex, PoisonError};

use apex_core::{Color, PhysicalSize};
use apex_scene::{Bitmap, BitmapError, BitmapFormat};
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};
use thiserror::Error;

use super::Surface;
use crate::{ColorToken, Element, Theme, UiConfig};

/// Minimum error correction requested for a QR symbol; spare capacity may increase it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrCodeCorrection {
    /// Recovers approximately 7% of damaged codewords.
    Low,
    /// Recovers approximately 15% of damaged codewords.
    Medium,
    /// Recovers approximately 25% of damaged codewords.
    Quartile,
    /// Recovers approximately 30% of damaged codewords.
    High,
}

impl QrCodeCorrection {
    const fn native(self) -> QrCodeEcc {
        match self {
            Self::Low => QrCodeEcc::Low,
            Self::Medium => QrCodeEcc::Medium,
            Self::Quartile => QrCodeEcc::Quartile,
            Self::High => QrCodeEcc::High,
        }
    }
}

/// A payload, symbol size or image configuration cannot be encoded or rendered.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum QrCodeError {
    /// Fixed module counts must be 21 + 4k, with k in 0..=39.
    #[error("Invalid QR module count: {0}; expected 21 + 4k in 21..=177.")]
    ModuleCount(usize),
    /// The payload exceeds the requested symbol range or the standard maximum.
    #[error("QR payload does not fit the requested symbol range.")]
    PayloadTooLong,
    /// An internal advanced encoding range or mask is outside the QR standard.
    #[error("Invalid QR encoding range or mask.")]
    EncodingOptions,
    /// Integer image dimensions must fit the native bitmap extent, 1..=4096.
    #[error("QR image extent must fit within 1..=4096 pixels per axis.")]
    ImageExtent,
    /// The native bitmap rejected its extent or dense pixel data.
    #[error(transparent)]
    Bitmap(#[from] BitmapError),
}

/// Integer raster dimensions and opaque sRGB colors for a native QR image.
/// Naive CSS color parsing, alpha composition and exact size/padding mapping are separate gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QrCodeRenderOptions {
    module_size: u32,
    quiet_zone: u32,
    dark: Color,
    light: Color,
}

impl Default for QrCodeRenderOptions {
    fn default() -> Self {
        Self {
            module_size: 4,
            quiet_zone: 4,
            dark: Theme::CONTRAST.color(ColorToken::Canvas),
            light: Theme::CONTRAST.color(ColorToken::Text),
        }
    }
}

impl QrCodeRenderOptions {
    /// Returns the integer pixels assigned to each module.
    #[must_use]
    pub const fn module_size(&self) -> u32 {
        self.module_size
    }

    /// Returns the number of empty modules on each image edge.
    #[must_use]
    pub const fn quiet_zone(&self) -> u32 {
        self.quiet_zone
    }

    /// Returns the dark module color.
    #[must_use]
    pub const fn dark(&self) -> Color {
        self.dark
    }

    /// Returns the light module and quiet-zone color.
    #[must_use]
    pub const fn light(&self) -> Color {
        self.light
    }

    /// Sets integer pixels per module; zero or excessive final extents fail when rendered.
    #[must_use]
    pub const fn with_module_size(mut self, pixels: u32) -> Self {
        self.module_size = pixels;
        self
    }

    /// Sets empty modules per edge. Smaller quiet zones are permitted but may reduce scanability.
    #[must_use]
    pub const fn with_quiet_zone(mut self, modules: u32) -> Self {
        self.quiet_zone = modules;
        self
    }

    /// Sets opaque colors without rejecting low contrast or reversed polarity.
    #[must_use]
    pub const fn with_colors(mut self, dark: Color, light: Color) -> Self {
        self.dark = dark;
        self.light = light;
        self
    }
}

type CachedFrame = Option<(QrCodeRenderOptions, Bitmap)>;

/// A standard QR symbol with a bounded, shared cache for one raster configuration.
#[derive(Debug, Clone)]
pub struct QrCodeModel {
    size: usize,
    modules: Vec<bool>,
    frame: Arc<Mutex<CachedFrame>>,
}

impl QrCodeModel {
    /// Encodes text at one fixed standard module count with at least Low error correction.
    /// # Errors
    /// Rejects invalid module counts and payloads that do not fit this symbol.
    pub fn encode(payload: &str, module_count: usize) -> Result<Self, QrCodeError> {
        if !(21..=177).contains(&module_count) || !(module_count - 21).is_multiple_of(4) {
            return Err(QrCodeError::ModuleCount(module_count));
        }
        let version = ((module_count - 17) / 4) as u8;
        Self::encode_advanced(
            &QrSegment::make_segments(payload),
            QrCodeCorrection::Low,
            version,
            version,
            -1,
            true,
        )
    }

    /// Encodes text into the smallest standard symbol supporting the requested correction.
    /// # Errors
    /// Returns an error when the payload exceeds the standard QR maximum capacity.
    pub fn encode_text(payload: &str, correction: QrCodeCorrection) -> Result<Self, QrCodeError> {
        Self::encode_advanced(
            &QrSegment::make_segments(payload),
            correction,
            1,
            40,
            -1,
            true,
        )
    }

    fn encode_advanced(
        segments: &[QrSegment],
        correction: QrCodeCorrection,
        min: u8,
        max: u8,
        mask: i8,
        boost: bool,
    ) -> Result<Self, QrCodeError> {
        if !(1..=40).contains(&min) || !(min..=40).contains(&max) || !(-1..=7).contains(&mask) {
            return Err(QrCodeError::EncodingOptions);
        }
        let mask = if mask < 0 {
            None
        } else {
            Some(Mask::new(mask as u8))
        };
        let qr = QrCode::encode_segments_advanced(
            segments,
            correction.native(),
            Version::new(min),
            Version::new(max),
            mask,
            boost,
        )
        .map_err(|_| QrCodeError::PayloadTooLong)?;
        Ok(Self::from_native(&qr))
    }

    fn from_native(qr: &QrCode) -> Self {
        let size = qr.size() as usize;
        let mut modules = Vec::with_capacity(size * size);
        for y in 0..size {
            for x in 0..size {
                modules.push(qr.get_module(x as i32, y as i32));
            }
        }
        Self {
            size,
            modules,
            frame: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns the number of modules per axis, without the quiet zone.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Returns the full row-major matrix, with true denoting dark modules.
    #[must_use]
    pub fn modules(&self) -> &[bool] {
        &self.modules
    }

    /// Renders or reuses one densely packed RGBA bitmap at integer module boundaries.
    /// # Errors
    /// Rejects zero module pixels, overflow and images exceeding the native 4096-pixel limit.
    pub fn bitmap(&self, options: &QrCodeRenderOptions) -> Result<Bitmap, QrCodeError> {
        if let Some((cached_options, frame)) = self
            .frame
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            && cached_options == options
        {
            return Ok(frame.clone());
        }
        let extent = options
            .quiet_zone
            .checked_mul(2)
            .and_then(|padding| padding.checked_add(self.size as u32))
            .and_then(|modules| modules.checked_mul(options.module_size))
            .filter(|pixels| (1..=4096).contains(pixels))
            .ok_or(QrCodeError::ImageExtent)?;
        let dark = [
            *options.dark.red(),
            *options.dark.green(),
            *options.dark.blue(),
            255,
        ];
        let light = [
            *options.light.red(),
            *options.light.green(),
            *options.light.blue(),
            255,
        ];
        let mut pixels = Vec::with_capacity((extent * extent * 4) as usize);
        // All encoding and pixel generation run outside the cache lock.
        for py in 0..extent {
            let my = py / options.module_size;
            for px in 0..extent {
                let mx = px / options.module_size;
                let x = mx.checked_sub(options.quiet_zone);
                let y = my.checked_sub(options.quiet_zone);
                let is_dark = match (x, y) {
                    (Some(x), Some(y)) if x < self.size as u32 && y < self.size as u32 => {
                        self.modules[y as usize * self.size + x as usize]
                    }
                    _ => false,
                };
                pixels.extend_from_slice(if is_dark { &dark } else { &light });
            }
        }
        let bitmap = Bitmap::new(
            PhysicalSize::new(extent, extent),
            BitmapFormat::Rgba8Srgb,
            pixels,
        )?;
        let mut cache = self.frame.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((cached_options, frame)) = cache.as_ref()
            && cached_options == options
        {
            return Ok(frame.clone());
        }
        *cache = Some((*options, bitmap.clone()));
        Ok(bitmap)
    }
}

/// Builds one native QR image with the default integer raster configuration.
/// # Errors
/// Returns an error if its bitmap cannot be allocated within native extent constraints.
pub fn qr_code_view(model: &QrCodeModel, config: &UiConfig) -> Result<Element, QrCodeError> {
    qr_code_view_with_options(model, &QrCodeRenderOptions::default(), config)
}

/// Builds one image with an accessible description and a caller-supplied raster configuration.
/// # Errors
/// Returns an error for zero or overflowing module pixels and excessive native image extents.
pub fn qr_code_view_with_options(
    model: &QrCodeModel,
    options: &QrCodeRenderOptions,
    config: &UiConfig,
) -> Result<Element, QrCodeError> {
    let bitmap = model.bitmap(options)?;
    let extent = *bitmap.size().width() as f32;
    let mut surface = Surface::default();
    surface.set_frame(Some(bitmap));
    Ok(surface
        .view(
            format!("QR code, {} by {} modules", model.size(), model.size()),
            [extent, extent],
        )
        .theme(config.theme())
        .flex_shrink(0.0))
}

#[cfg(test)]
mod tests;
