//! High-refresh [`FramePacer`] (60/120/144/165/180 Hz fixed-deadline catch-up), [`RedrawGate`],
//! [`LayoutCache`] signature reuse, and host-rendered [`RenderSurface`] (`docs/IMPLEMENTATION.md` §4.3, §5.2, §16.9).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use apex::core::{PhysicalSize, Rect};
use apex::scene::{Bitmap, BitmapError, BitmapFormat};

/// Fixed-deadline frame pacer supporting 60/120/144/165/180 Hz animation targets without
/// cumulative drift, automatically capping to monitor refresh rate when vsync is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePacer {
    target_fps: u32,
    interval: Duration,
}

impl FramePacer {
    /// Creates a pacer targeting `target_fps` (clamped to `1..=1000` Hz).
    #[must_use]
    pub fn new(target_fps: u32) -> Self {
        let fps = target_fps.clamp(1, 1000);
        let interval = Duration::from_nanos(1_000_000_000 / u64::from(fps));
        Self {
            target_fps: fps,
            interval,
        }
    }

    /// Returns a pacer capped to `monitor_hz` when `vsync` is enabled, or uncapped when disabled.
    #[must_use]
    pub fn with_vsync_cap(self, vsync: bool, monitor_hz: Option<u32>) -> Self {
        if vsync
            && let Some(hz) = monitor_hz.filter(|&hz| hz > 0)
            && hz < self.target_fps
        {
            return Self::new(hz);
        }
        self
    }

    /// Configured target frames per second.
    #[must_use]
    pub const fn target_fps(self) -> u32 {
        self.target_fps
    }

    /// Fixed target interval between consecutive frames.
    #[must_use]
    pub const fn interval(self) -> Duration {
        self.interval
    }

    /// Shortens the pacing interval by `guard` while keeping the nominal target FPS.
    ///
    /// Presentation-deadline pacing uses a small guard band so that observed frame intervals
    /// stay within the nominal refresh budget despite sub-millisecond timer and callback jitter.
    #[must_use]
    pub fn with_guard(self, guard: Duration) -> Self {
        let interval = self
            .interval
            .saturating_sub(guard)
            .max(Duration::from_nanos(1));
        Self { interval, ..self }
    }

    /// Computes the next fixed frame deadline without cumulative drift; when behind schedule,
    /// jumps forward by an integer multiple of `interval` instead of burst-catching up.
    #[must_use]
    pub fn schedule(self, previous: Option<Instant>, now: Instant) -> Instant {
        let Some(previous) = previous else {
            return now + self.interval;
        };
        let mut next = previous + self.interval;
        if next <= now {
            let behind = now.saturating_duration_since(next);
            let interval_ns = self.interval.as_nanos().max(1);
            let steps = (behind.as_nanos() / interval_ns) + 1;
            let step_ns = interval_ns.saturating_mul(steps).min(u128::from(u64::MAX)) as u64;
            next += Duration::from_nanos(step_ns);
        }
        next
    }
}

/// Coalesces repeated redraw requests within a single event-loop turn into at most one submission.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RedrawGate {
    pending: bool,
}

impl RedrawGate {
    /// Marks a redraw requested; returns `true` only on the clean -> dirty transition.
    pub fn request(&mut self) -> bool {
        !std::mem::replace(&mut self.pending, true)
    }

    /// Consumes and clears any pending redraw request.
    pub fn take(&mut self) -> bool {
        std::mem::replace(&mut self.pending, false)
    }

    /// Returns whether a redraw is currently pending.
    #[must_use]
    pub const fn is_pending(self) -> bool {
        self.pending
    }
}

/// Structural layout descriptor hashed by [`LayoutCache`] (excludes paint-only properties like color).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutSignatureEntry {
    width: Option<f32>,
    height: Option<f32>,
    padding: f32,
    gap: f32,
    child_count: usize,
}

impl LayoutSignatureEntry {
    /// Creates a layout signature record for one node.
    #[must_use]
    pub const fn new(
        width: Option<f32>,
        height: Option<f32>,
        padding: f32,
        gap: f32,
        child_count: usize,
    ) -> Self {
        Self {
            width,
            height,
            padding,
            gap,
            child_count,
        }
    }
}

/// Signature-based layout rectangle cache skipping Taffy solves when only paint attributes change.
#[derive(Debug, Default, Clone)]
pub struct LayoutCache {
    signature: Option<u64>,
    rects: Vec<Rect>,
    hits: u64,
    misses: u64,
}

impl LayoutCache {
    /// Computes a deterministic structural layout hash over `viewport` and `entries`.
    #[must_use]
    pub fn compute_signature(viewport: PhysicalSize, entries: &[LayoutSignatureEntry]) -> u64 {
        let mut hasher = DefaultHasher::new();
        viewport.width().hash(&mut hasher);
        viewport.height().hash(&mut hasher);
        entries.len().hash(&mut hasher);
        for entry in entries {
            entry.width.map(f32::to_bits).hash(&mut hasher);
            entry.height.map(f32::to_bits).hash(&mut hasher);
            entry.padding.to_bits().hash(&mut hasher);
            entry.gap.to_bits().hash(&mut hasher);
            entry.child_count.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Returns true if the cached layout matches `(signature, node_count)`.
    #[must_use]
    pub fn matches(&self, signature: u64, node_count: usize) -> bool {
        self.signature == Some(signature) && self.rects.len() == node_count
    }

    /// Attempts to reuse cached layout rectangles, updating hit/miss telemetry counters.
    pub fn try_reuse(&mut self, signature: u64, node_count: usize) -> Option<&[Rect]> {
        if self.matches(signature, node_count) {
            self.hits = self.hits.saturating_add(1);
            Some(&self.rects)
        } else {
            self.misses = self.misses.saturating_add(1);
            None
        }
    }

    /// Stores freshly solved layout rectangles for `signature`.
    pub fn store(&mut self, signature: u64, rects: Vec<Rect>) {
        self.signature = Some(signature);
        self.rects = rects;
    }

    /// Cumulative layout cache hits.
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// Cumulative layout cache misses.
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }
}

/// Host-rendered pixel surface cached by `(PhysicalSize, revision)` for charts, custom canvases,
/// and external video/PDF frames (`docs/IMPLEMENTATION.md` §16.9).
#[derive(Debug, Default, Clone)]
pub struct RenderSurface {
    last_size: Option<PhysicalSize>,
    last_revision: u64,
    bitmap: Option<Bitmap>,
    cache_hits: u64,
}

impl RenderSurface {
    /// Returns the cached [`Bitmap`] when `(size, revision)` match, otherwise invokes `render_rgba`
    /// once to rasterize a fresh RGBA8 bitmap and releases the previous buffer.
    ///
    /// # Errors
    /// Returns [`BitmapError`] if `render_rgba` returns an invalid byte length or zero size.
    pub fn sync(
        &mut self,
        size: PhysicalSize,
        revision: u64,
        render_rgba: impl FnOnce(PhysicalSize) -> Vec<u8>,
    ) -> Result<&Bitmap, BitmapError> {
        if self.last_size == Some(size) && self.last_revision == revision && self.bitmap.is_some() {
            self.cache_hits = self.cache_hits.saturating_add(1);
            if let Some(ref bitmap) = self.bitmap {
                return Ok(bitmap);
            }
        }
        let bytes = render_rgba(size);
        let bitmap = Bitmap::new(size, BitmapFormat::Rgba8Srgb, bytes)?;
        self.last_size = Some(size);
        self.last_revision = revision;
        Ok(self.bitmap.insert(bitmap))
    }

    /// Number of redraws skipped because `(size, revision)` matched the cached bitmap.
    #[must_use]
    pub const fn cache_hits(&self) -> u64 {
        self.cache_hits
    }
}
