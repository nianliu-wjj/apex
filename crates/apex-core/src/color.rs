/// An opaque sRGB color.
///
/// Zero-invariant POD exemption: each channel accepts its entire byte range.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// Encoded red channel.
    pub red: u8,
    /// Encoded green channel.
    pub green: u8,
    /// Encoded blue channel.
    pub blue: u8,
}

impl Color {
    /// Creates an opaque color from encoded sRGB channels.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Packs sRGB as `0x00RRGGBB` for native software presentation.
    #[must_use]
    pub const fn rgb32(self) -> u32 {
        ((self.red as u32) << 16) | ((self.green as u32) << 8) | self.blue as u32
    }

    /// Returns RGB channels as normalized values in linear light.
    #[must_use]
    pub fn linear_rgb(self) -> [f64; 3] {
        [self.red, self.green, self.blue].map(|channel| {
            let encoded = f64::from(channel) / 255.0;
            if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            }
        })
    }
}

/// A straight-alpha sRGB color.
///
/// Zero-invariant POD exemption: both the color and alpha accept their entire range.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Encoded opaque color channels before alpha is applied.
    pub color: Color,
    /// Opacity, from zero (transparent) to 255 (opaque).
    pub alpha: u8,
}

impl From<Color> for Rgba {
    fn from(color: Color) -> Self {
        Self { color, alpha: 255 }
    }
}

impl Rgba {
    /// Returns linear-light `[r, g, b, a]` with premultiplied alpha.
    #[must_use]
    pub fn linear_premultiplied(self) -> [f32; 4] {
        let [r, g, b] = self.color.linear_rgb();
        let a = f32::from(self.alpha) / 255.0;
        [r as f32 * a, g as f32 * a, b as f32 * a, a]
    }
}
