//! Deterministic golden-image pixel comparison with per-channel tolerance and ignore masks.

use apex_core::{PhysicalSize, Rect};

/// Maximum mismatch statistics produced by [`compare_golden`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldenReport {
    total_pixels: usize,
    compared_pixels: usize,
    mismatch_pixels: usize,
    max_channel_delta: u8,
    first_mismatch: Option<(u32, u32)>,
}

impl GoldenReport {
    /// Returns true if zero unmasked pixels exceeded the configured tolerance.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.mismatch_pixels == 0
    }

    /// Total pixel count in the framebuffer.
    #[must_use]
    pub const fn total_pixels(&self) -> usize {
        self.total_pixels
    }

    /// Pixels evaluated (excluding masked rectangles).
    #[must_use]
    pub const fn compared_pixels(&self) -> usize {
        self.compared_pixels
    }

    /// Count of pixels whose R/G/B delta exceeded `tolerance`.
    #[must_use]
    pub const fn mismatch_pixels(&self) -> usize {
        self.mismatch_pixels
    }

    /// Largest single-channel difference observed across evaluated pixels.
    #[must_use]
    pub const fn max_channel_delta(&self) -> u8 {
        self.max_channel_delta
    }

    /// First `(x, y)` physical pixel coordinate where a mismatch occurred, if any.
    #[must_use]
    pub const fn first_mismatch(&self) -> Option<(u32, u32)> {
        self.first_mismatch
    }
}

/// Configuration for [`compare_golden`].
#[derive(Debug, Clone)]
pub struct GoldenDiff {
    tolerance: u8,
    masks: Vec<Rect>,
}

impl Default for GoldenDiff {
    fn default() -> Self {
        Self::new(3)
    }
}

impl GoldenDiff {
    /// Creates a golden diff rule accepting channel deltas `<= tolerance` (default `3/255`).
    #[must_use]
    pub const fn new(tolerance: u8) -> Self {
        Self {
            tolerance,
            masks: Vec::new(),
        }
    }

    /// Adds a physical-pixel rectangle excluded from pixel comparison (e.g., blinking caret).
    #[must_use]
    pub fn with_mask(mut self, mask: Rect) -> Self {
        self.masks.push(mask);
        self
    }

    /// Per-channel tolerance (`0..=255`).
    #[must_use]
    pub const fn tolerance(&self) -> u8 {
        self.tolerance
    }

    /// Ignored mask rectangles in physical pixels.
    #[must_use]
    pub fn masks(&self) -> &[Rect] {
        &self.masks
    }
}

/// Compares two row-major `0x00RRGGBB` pixel slices of dimensions `size` using `config`.
#[must_use]
pub fn compare_golden(
    size: PhysicalSize,
    actual: &[u32],
    expected: &[u32],
    config: &GoldenDiff,
) -> GoldenReport {
    let total = (*size.width() as usize).saturating_mul(*size.height() as usize);
    if actual.len() != total || expected.len() != total {
        return GoldenReport {
            total_pixels: total,
            compared_pixels: 0,
            mismatch_pixels: total.max(1),
            max_channel_delta: 255,
            first_mismatch: Some((0, 0)),
        };
    }

    let mut compared = 0usize;
    let mut mismatches = 0usize;
    let mut max_delta = 0u8;
    let mut first_mismatch = None;

    for y in 0..*size.height() {
        for x in 0..*size.width() {
            if is_masked(x as f32, y as f32, &config.masks) {
                continue;
            }
            compared += 1;
            let idx = (y as usize) * (*size.width() as usize) + (x as usize);
            let delta = max_rgb_delta(actual[idx], expected[idx]);
            if delta > max_delta {
                max_delta = delta;
            }
            if delta > config.tolerance {
                mismatches += 1;
                if first_mismatch.is_none() {
                    first_mismatch = Some((x, y));
                }
            }
        }
    }

    GoldenReport {
        total_pixels: total,
        compared_pixels: compared,
        mismatch_pixels: mismatches,
        max_channel_delta: max_delta,
        first_mismatch,
    }
}

fn is_masked(x: f32, y: f32, masks: &[Rect]) -> bool {
    masks.iter().any(|r| {
        let [l, t, right, b] = r.edges();
        x >= l && x < right && y >= t && y < b
    })
}

fn max_rgb_delta(a: u32, b: u32) -> u8 {
    let dr = ((a >> 16) & 0xff).abs_diff((b >> 16) & 0xff) as u8;
    let dg = ((a >> 8) & 0xff).abs_diff((b >> 8) & 0xff) as u8;
    let db = (a & 0xff).abs_diff(b & 0xff) as u8;
    dr.max(dg).max(db)
}
