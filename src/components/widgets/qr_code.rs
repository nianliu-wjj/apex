//! Standard QR encoding and one immutable native image per rendered configuration.

use std::sync::{Arc, Mutex, PoisonError};

use apex::core::{Color, PhysicalSize};
use apex::scene::{Bitmap, BitmapError, BitmapFormat};
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};
use thiserror::Error;

use super::Surface;
use crate::components::{ColorToken, Element, Theme, UiConfig};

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

/// Raster and vector rendering options for a QR code, supporting exact `size`/`padding`,
/// foreground/background RGBA alpha, and optional center logo slot carving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QrCodeRenderOptions {
    module_size: u32,
    quiet_zone: u32,
    dark: Color,
    light: Color,
    dark_alpha: u8,
    light_alpha: u8,
    padding_px: Option<u32>,
    target_size_px: Option<u32>,
    icon_size_pct: u8,
}

impl Default for QrCodeRenderOptions {
    fn default() -> Self {
        Self {
            module_size: 4,
            quiet_zone: 4,
            dark: Theme::CONTRAST.color(ColorToken::Canvas),
            light: Theme::CONTRAST.color(ColorToken::Text),
            dark_alpha: 255,
            light_alpha: 255,
            padding_px: None,
            target_size_px: None,
            icon_size_pct: 0,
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

    /// Returns foreground (dark module) alpha (`0..=255`).
    #[must_use]
    pub const fn dark_alpha(&self) -> u8 {
        self.dark_alpha
    }

    /// Returns background (light module) alpha (`0..=255`).
    #[must_use]
    pub const fn light_alpha(&self) -> u8 {
        self.light_alpha
    }

    /// Returns explicit pixel padding override, when set (Naive UI `padding` parity).
    #[must_use]
    pub const fn padding_px(&self) -> Option<u32> {
        self.padding_px
    }

    /// Returns explicit target viewport extent in pixels, when set (Naive UI `size` parity).
    #[must_use]
    pub const fn target_size_px(&self) -> Option<u32> {
        self.target_size_px
    }

    /// Returns center logo/icon reserve percentage (`0` = disabled, `8..=28` = active).
    #[must_use]
    pub const fn icon_size_pct(&self) -> u8 {
        self.icon_size_pct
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

    /// Sets foreground and background RGBA alpha channels (`0..=255`).
    #[must_use]
    pub const fn with_alpha(mut self, dark_alpha: u8, light_alpha: u8) -> Self {
        self.dark_alpha = dark_alpha;
        self.light_alpha = light_alpha;
        self
    }

    /// Sets exact pixel padding around the QR matrix (overrides `quiet_zone * module_size` in SVG output).
    #[must_use]
    pub const fn with_padding_px(mut self, padding_px: u32) -> Self {
        self.padding_px = Some(padding_px);
        self
    }

    /// Sets exact target output width/height in pixels for Naive UI `size` parity.
    #[must_use]
    pub const fn with_target_size_px(mut self, size_px: u32) -> Self {
        self.target_size_px = Some(size_px);
        self
    }

    /// Reserves a centered logo/icon safe zone (`pct` clamped to `8..=28`; `0` disables).
    #[must_use]
    pub const fn with_icon_size_pct(mut self, pct: u8) -> Self {
        self.icon_size_pct = if pct == 0 {
            0
        } else if pct < 8 {
            8
        } else if pct > 28 {
            28
        } else {
            pct
        };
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
        let padding = options
            .padding_px
            .unwrap_or_else(|| options.quiet_zone.saturating_mul(options.module_size));
        let natural_matrix = (self.size as u32)
            .checked_mul(options.module_size)
            .filter(|m| *m > 0)
            .ok_or(QrCodeError::ImageExtent)?;
        let natural_extent = padding
            .checked_mul(2)
            .and_then(|p| p.checked_add(natural_matrix))
            .ok_or(QrCodeError::ImageExtent)?;
        let extent = options
            .target_size_px
            .unwrap_or(natural_extent)
            .max(padding.saturating_mul(2).saturating_add(1));
        if !(1..=4096).contains(&extent) {
            return Err(QrCodeError::ImageExtent);
        }
        let inner_px = extent.saturating_sub(padding.saturating_mul(2));
        let dark = [
            *options.dark.red(),
            *options.dark.green(),
            *options.dark.blue(),
            options.dark_alpha,
        ];
        let light = [
            *options.light.red(),
            *options.light.green(),
            *options.light.blue(),
            options.light_alpha,
        ];
        let icon_span = if options.icon_size_pct > 0 {
            ((self.size as f64) * (f64::from(options.icon_size_pct) / 100.0)).round() as usize
        } else {
            0
        };
        let icon_start = self.size.saturating_sub(icon_span) / 2;
        let icon_end = icon_start.saturating_add(icon_span);

        let mut pixels = Vec::with_capacity((extent * extent * 4) as usize);
        // All encoding and pixel generation run outside the cache lock.
        for py in 0..extent {
            let in_y = py.checked_sub(padding).filter(|&v| v < inner_px);
            let y =
                in_y.map(|v| ((u64::from(v) * (self.size as u64)) / u64::from(inner_px)) as usize);
            for px in 0..extent {
                let in_x = px.checked_sub(padding).filter(|&v| v < inner_px);
                let x = in_x
                    .map(|v| ((u64::from(v) * (self.size as u64)) / u64::from(inner_px)) as usize);
                let is_dark = match (x, y) {
                    (Some(col), Some(row)) if col < self.size && row < self.size => {
                        let in_icon = icon_span > 0
                            && row >= icon_start
                            && row < icon_end
                            && col >= icon_start
                            && col < icon_end;
                        !in_icon && self.modules[row * self.size + col]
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

    /// 将当前 QR 矩阵导出为确定性矢量 `<svg>`（支持精确 `size`/`padding`、RGBA alpha 与中心 logo 槽位）。
    #[must_use]
    pub fn to_svg(&self, options: &QrCodeRenderOptions, icon_href: Option<&str>) -> String {
        let modules_u32 = self.size as u32;
        let padding = options
            .padding_px
            .unwrap_or_else(|| options.quiet_zone.saturating_mul(options.module_size));
        let natural_matrix = modules_u32.saturating_mul(options.module_size.max(1));
        let total = options
            .target_size_px
            .unwrap_or_else(|| natural_matrix.saturating_add(padding.saturating_mul(2)))
            .max(padding.saturating_mul(2).saturating_add(modules_u32.max(1)));
        let inner = total.saturating_sub(padding.saturating_mul(2)) as f64;
        let cell = inner / (self.size.max(1) as f64);

        let bg = format_svg_rgba(options.light, options.light_alpha);
        let fg = format_svg_rgba(options.dark, options.dark_alpha);

        // 若启用中心 icon 槽位，计算需挖空的模块坐标范围。
        let icon_span = if options.icon_size_pct > 0 {
            ((self.size as f64) * (f64::from(options.icon_size_pct) / 100.0)).round() as usize
        } else {
            0
        };
        let icon_start = self.size.saturating_sub(icon_span) / 2;
        let icon_end = icon_start.saturating_add(icon_span);

        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total}\" height=\"{total}\" viewBox=\"0 0 {total} {total}\">"
        );
        if options.light_alpha > 0 {
            out.push_str(&format!(
                "<rect width=\"{total}\" height=\"{total}\" fill=\"{bg}\"/>"
            ));
        }
        out.push_str(&format!("<g fill=\"{fg}\">"));
        for row in 0..self.size {
            for col in 0..self.size {
                if !self.modules[row * self.size + col] {
                    continue;
                }
                if icon_span > 0
                    && row >= icon_start
                    && row < icon_end
                    && col >= icon_start
                    && col < icon_end
                {
                    continue;
                }
                let x = f64::from(padding) + (col as f64) * cell;
                let y = f64::from(padding) + (row as f64) * cell;
                out.push_str(&format!(
                    "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{cell:.2}\" height=\"{cell:.2}\"/>"
                ));
            }
        }
        out.push_str("</g>");
        if icon_span > 0 {
            let ix = f64::from(padding) + (icon_start as f64) * cell;
            let iy = f64::from(padding) + (icon_start as f64) * cell;
            let iw = (icon_span as f64) * cell;
            if let Some(href) = icon_href.filter(|h| !h.is_empty()) {
                let safe_href = href.replace('"', "&quot;").replace('<', "&lt;");
                out.push_str(&format!(
                    "<image href=\"{safe_href}\" x=\"{ix:.2}\" y=\"{iy:.2}\" width=\"{iw:.2}\" height=\"{iw:.2}\"/>"
                ));
            } else {
                out.push_str(&format!(
                    "<rect data-role=\"qr-icon-slot\" x=\"{ix:.2}\" y=\"{iy:.2}\" width=\"{iw:.2}\" height=\"{iw:.2}\" fill=\"{bg}\"/>"
                ));
            }
        }
        out.push_str("</svg>");
        out
    }
}

fn format_svg_rgba(color: Color, alpha: u8) -> String {
    let rgb = color.rgb32();
    let r = ((rgb >> 16) & 0xff) as u8;
    let g = ((rgb >> 8) & 0xff) as u8;
    let b = (rgb & 0xff) as u8;
    if alpha == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        let a = f32::from(alpha) / 255.0;
        format!("rgba({r},{g},{b},{a:.3})")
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
