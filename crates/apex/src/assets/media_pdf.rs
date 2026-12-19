//! V3 PDF & media viewer models: bounded page-raster LRU cache, text-layer hit selection & search,
//! and deterministic video/audio playback controls (play/pause/seek/volume/fullscreen).

use std::collections::{HashMap, VecDeque};

use apex::core::{Point, Rect};

/// Selectable text span positioned on one rendered PDF page.
#[derive(Debug, Clone)]
pub struct PdfPageTextSpan {
    bounds: Rect,
    text: String,
}

impl PdfPageTextSpan {
    /// Creates a page text span.
    #[must_use]
    pub fn new(bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            bounds,
            text: text.into(),
        }
    }
}

/// Bounded PDF viewer state model supporting 100+ page documents with LRU page raster caching,
/// zoom scaling, full-text search, and coordinate text-layer hit testing.
#[derive(Debug, Clone)]
pub struct PdfViewModel {
    page_count: usize,
    max_cached_pages: usize,
    zoom: f32,
    active_page: usize,
    page_cache: HashMap<usize, usize>,
    cache_order: VecDeque<usize>,
    text_layers: HashMap<usize, Vec<PdfPageTextSpan>>,
}

impl PdfViewModel {
    /// Creates a PDF viewer model for `page_count` pages capping cached rasters at `max_cached_pages`.
    #[must_use]
    pub fn new(page_count: usize, max_cached_pages: usize) -> Self {
        Self {
            page_count,
            max_cached_pages: max_cached_pages.max(1),
            zoom: 1.0,
            active_page: 0,
            page_cache: HashMap::new(),
            cache_order: VecDeque::new(),
            text_layers: HashMap::new(),
        }
    }

    /// Updates zoom scale clamped to `0.25..=8.0`.
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(0.25, 8.0);
        }
    }

    /// Registers extracted text spans for `page`.
    pub fn register_page_text(&mut self, page: usize, spans: Vec<PdfPageTextSpan>) {
        if page < self.page_count {
            self.text_layers.insert(page, spans);
        }
    }

    /// Records a rasterized page in the bounded LRU cache, evicting oldest pages past `max_cached_pages`.
    pub fn cache_rendered_page(&mut self, page: usize, bytes: usize) {
        if page >= self.page_count {
            return;
        }
        if self.page_cache.contains_key(&page) {
            self.cache_order.retain(|&p| p != page);
        } else if self.page_cache.len() >= self.max_cached_pages
            && let Some(evicted) = self.cache_order.pop_front()
        {
            self.page_cache.remove(&evicted);
        }
        self.page_cache.insert(page, bytes);
        self.cache_order.push_back(page);
    }

    /// Number of pages currently resident in the bounded page cache.
    #[must_use]
    pub fn cached_page_count(&self) -> usize {
        self.page_cache.len()
    }

    /// Hit-tests `point` against `page`'s extracted text layer.
    #[must_use]
    pub fn text_at(&self, page: usize, point: Point) -> Option<&str> {
        self.text_layers
            .get(&page)?
            .iter()
            .find(|s| s.bounds.contains(point))
            .map(|s| s.text.as_str())
    }

    /// Searches all indexed page text layers for `needle` and returns sorted matching page indices.
    #[must_use]
    pub fn search_text(&self, needle: &str) -> Vec<usize> {
        if needle.is_empty() {
            return Vec::new();
        }
        let mut pages: Vec<usize> = self
            .text_layers
            .iter()
            .filter(|(_, spans)| spans.iter().any(|s| s.text.contains(needle)))
            .map(|(&p, _)| p)
            .collect();
        pages.sort_unstable();
        pages
    }

    /// Navigates to `page` if in bounds.
    pub fn set_active_page(&mut self, page: usize) {
        if page < self.page_count {
            self.active_page = page;
        }
    }
}

/// Playback transport state of [`MediaViewModel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPlaybackState {
    /// Paused or idle.
    Paused,
    /// Actively playing frames.
    Playing,
    /// Reached end of media duration.
    Ended,
}

/// Video/audio media viewer controller managing play/pause, clamped seek, volume, and fullscreen.
#[derive(Debug, Clone, Copy)]
pub struct MediaViewModel {
    duration_ms: u64,
    position_ms: u64,
    volume: f32,
    fullscreen: bool,
    state: MediaPlaybackState,
}

impl MediaViewModel {
    /// Creates a paused media controller with `duration_ms`.
    #[must_use]
    pub const fn new(duration_ms: u64) -> Self {
        Self {
            duration_ms,
            position_ms: 0,
            volume: 1.0,
            fullscreen: false,
            state: MediaPlaybackState::Paused,
        }
    }

    /// Starts or resumes playback.
    pub fn play(&mut self) {
        self.state = MediaPlaybackState::Playing;
    }

    /// Pauses playback.
    pub fn pause(&mut self) {
        self.state = MediaPlaybackState::Paused;
    }

    /// Seeks clamped into `0..=duration_ms`.
    pub fn seek_ms(&mut self, position_ms: u64) {
        self.position_ms = position_ms.min(self.duration_ms);
        if self.position_ms >= self.duration_ms && self.duration_ms > 0 {
            self.state = MediaPlaybackState::Ended;
        }
    }

    /// Sets volume clamped into `0.0..=1.0`.
    pub fn set_volume(&mut self, volume: f32) {
        if volume.is_finite() {
            self.volume = volume.clamp(0.0, 1.0);
        }
    }

    /// Toggles fullscreen presentation state.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Current playback state.
    #[must_use]
    pub const fn state(self) -> MediaPlaybackState {
        self.state
    }

    /// Current playback position in milliseconds.
    #[must_use]
    pub const fn position_ms(self) -> u64 {
        self.position_ms
    }

    /// Whether fullscreen is active.
    #[must_use]
    pub const fn is_fullscreen(self) -> bool {
        self.fullscreen
    }
}
