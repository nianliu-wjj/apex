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
