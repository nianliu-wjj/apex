//! AutomationPeer + standard UIA/ARIA/NSAccessibility control patterns, automatic accessible name
//! ownership, debounced live-region announcements, and external document engine UTF-16 text stream.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

/// Selection pattern exposing single or multi-item selection state for lists, trees, and grids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionPattern {
    multi_select: bool,
    selected: HashSet<usize>,
}

impl SelectionPattern {
    /// Creates a selection pattern (`multi_select = false` enforces single active item).
    #[must_use]
    pub fn new(multi_select: bool) -> Self {
        Self {
            multi_select,
            selected: HashSet::new(),
        }
    }

    /// Marks `index` selected, clearing prior items when `multi_select` is `false`.
    pub fn select(&mut self, index: usize) {
        if !self.multi_select {
            self.selected.clear();
        }
        self.selected.insert(index);
    }

    /// Removes `index` from the selection.
    pub fn deselect(&mut self, index: usize) {
        self.selected.remove(&index);
    }

    /// Returns whether `index` is selected.
    #[must_use]
    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }
}

/// RangeValue pattern exposing bounded numeric values for sliders, progress bars, and spinboxes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeValuePattern {
    min: f64,
    max: f64,
    value: f64,
}

impl RangeValuePattern {
    /// Creates a range value pattern clamped into `[min, max]`.
    #[must_use]
    pub fn new(min: f64, max: f64, value: f64) -> Self {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        Self {
            min: lo,
            max: hi,
            value: value.clamp(lo, hi),
        }
    }

    /// Updates value clamped to `[min, max]`.
    pub fn set_value(&mut self, value: f64) {
        if value.is_finite() {
            self.value = value.clamp(self.min, self.max);
        }
    }

    /// Current value.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.value
    }
}

/// Toggle pattern exposing binary check/switch state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TogglePattern {
    checked: bool,
}

impl TogglePattern {
    /// Creates a toggle pattern with initial `checked` state.
    #[must_use]
    pub const fn new(checked: bool) -> Self {
        Self { checked }
    }

    /// Flips checked state.
    pub fn toggle(&mut self) {
        self.checked = !self.checked;
    }

    /// Whether the toggle is currently active.
    #[must_use]
    pub const fn is_checked(self) -> bool {
        self.checked
    }
}

/// Scroll pattern exposing clamped 2D viewport offsets and content extent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollPattern {
    offset_x: f64,
    offset_y: f64,
    max_x: f64,
    max_y: f64,
}

impl ScrollPattern {
    /// Creates a scroll pattern with initial offsets and content limits.
    #[must_use]
    pub fn new(offset_x: f64, offset_y: f64, max_x: f64, max_y: f64) -> Self {
        let mx = max_x.max(0.0);
        let my = max_y.max(0.0);
        Self {
            offset_x: offset_x.clamp(0.0, mx),
            offset_y: offset_y.clamp(0.0, my),
            max_x: mx,
            max_y: my,
        }
    }

    /// Scrolls to `(x, y)` clamped within `[0..=max_x, 0..=max_y]`.
    pub fn scroll_to(&mut self, x: f64, y: f64) {
        if x.is_finite() {
            self.offset_x = x.clamp(0.0, self.max_x);
        }
        if y.is_finite() {
            self.offset_y = y.clamp(0.0, self.max_y);
        }
    }

    /// Current horizontal offset.
    #[must_use]
    pub const fn offset_x(self) -> f64 {
        self.offset_x
    }

    /// Current vertical offset.
    #[must_use]
    pub const fn offset_y(self) -> f64 {
        self.offset_y
    }
}

/// Cross-platform per-control accessibility peer bundling stable AutomationId, Name, ControlType,
/// and testable UIA/ARIA/NSAccessibility control patterns.
#[derive(Debug, Clone)]
pub struct AutomationPeer {
    automation_id: String,
    name: String,
    control_type: String,
    selection: Option<SelectionPattern>,
    range: Option<RangeValuePattern>,
    toggle: Option<TogglePattern>,
    scroll: Option<ScrollPattern>,
}

impl AutomationPeer {
    /// Creates an automation peer with stable `automation_id`, readable `name`, and `control_type`.
    #[must_use]
    pub fn new(
        automation_id: impl Into<String>,
        name: impl Into<String>,
        control_type: impl Into<String>,
    ) -> Self {
        Self {
            automation_id: automation_id.into(),
            name: name.into(),
            control_type: control_type.into(),
            selection: None,
            range: None,
            toggle: None,
            scroll: None,
        }
    }

    /// Attaches a [`SelectionPattern`].
    #[must_use]
    pub fn with_selection(mut self, pattern: SelectionPattern) -> Self {
        self.selection = Some(pattern);
        self
    }

    /// Attaches a [`RangeValuePattern`].
    #[must_use]
    pub const fn with_range(mut self, pattern: RangeValuePattern) -> Self {
        self.range = Some(pattern);
        self
    }

    /// Attaches a [`TogglePattern`].
    #[must_use]
    pub const fn with_toggle(mut self, pattern: TogglePattern) -> Self {
        self.toggle = Some(pattern);
        self
    }

    /// Attaches a [`ScrollPattern`].
    #[must_use]
    pub const fn with_scroll(mut self, pattern: ScrollPattern) -> Self {
        self.scroll = Some(pattern);
        self
    }

    /// Stable control automation identifier.
    #[must_use]
    pub fn automation_id(&self) -> &str {
        &self.automation_id
    }

    /// Accessible display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Canonical control type role string.
    #[must_use]
    pub fn control_type(&self) -> &str {
        &self.control_type
    }

    /// Immutable reference to selection pattern if supported.
    #[must_use]
    pub const fn selection(&self) -> Option<&SelectionPattern> {
        self.selection.as_ref()
    }

    /// Mutable reference to selection pattern if supported.
    pub fn selection_mut(&mut self) -> Option<&mut SelectionPattern> {
        self.selection.as_mut()
    }

    /// Immutable reference to range pattern if supported.
    #[must_use]
    pub const fn range(&self) -> Option<&RangeValuePattern> {
        self.range.as_ref()
    }

    /// Mutable reference to range pattern if supported.
    pub fn range_mut(&mut self) -> Option<&mut RangeValuePattern> {
        self.range.as_mut()
    }

    /// Immutable reference to toggle pattern if supported.
    #[must_use]
    pub const fn toggle(&self) -> Option<&TogglePattern> {
        self.toggle.as_ref()
    }

    /// Mutable reference to toggle pattern if supported.
    pub fn toggle_mut(&mut self) -> Option<&mut TogglePattern> {
        self.toggle.as_mut()
    }

    /// Immutable reference to scroll pattern if supported.
    #[must_use]
    pub const fn scroll(&self) -> Option<&ScrollPattern> {
        self.scroll.as_ref()
    }

    /// Mutable reference to scroll pattern if supported.
    pub fn scroll_mut(&mut self) -> Option<&mut ScrollPattern> {
        self.scroll.as_mut()
    }
}

/// Tracks automatic vs explicit accessible-name ownership so auto-generated labels never clobber
/// caller-supplied `aria-label` values.
#[derive(Debug, Default, Clone)]
pub struct AccessibleNameOwner {
    current: String,
    last_auto: Option<String>,
}

impl AccessibleNameOwner {
    /// Creates an empty accessible name tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the automatically derived accessible name only if empty or still equal to the
    /// previous automatically generated value.
    pub fn set_auto_name(&mut self, generated: impl Into<String>) {
        let generated = generated.into();
        let owns_current =
            self.current.is_empty() || self.last_auto.as_deref() == Some(self.current.as_str());
        if owns_current {
            self.current.clone_from(&generated);
            self.last_auto = Some(generated);
        }
    }

    /// Assigns an explicit caller-provided name that auto-updates will never overwrite.
    pub fn set_explicit_name(&mut self, name: impl Into<String>) {
        self.current = name.into();
    }

    /// Effective accessible name.
    #[must_use]
    pub fn effective_name(&self) -> &str {
        &self.current
    }
}

/// Politeness urgency for ARIA/UIA/VoiceOver live-region announcements.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Politeness {
    /// Suppress announcement.
    Off,
    /// Queue after current speech finishes.
    #[default]
    Polite,
    /// Interrupt current speech immediately.
    Assertive,
}

/// Single queued screen-reader live-region announcement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveAnnouncement {
    message: String,
    politeness: Politeness,
}

impl LiveAnnouncement {
    /// Announcement message text.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Announcement politeness level.
    #[must_use]
    pub const fn politeness(&self) -> Politeness {
        self.politeness
    }
}

/// Live-region announcement queue with configurable deduplication window preventing event storms.
#[derive(Debug)]
pub struct LiveRegionQueue {
    dedup_window: Duration,
    last_sent: Option<(String, Politeness, Duration)>,
    pending: Vec<LiveAnnouncement>,
}

impl LiveRegionQueue {
    /// Creates a live-region queue dropping duplicate `(message, politeness)` pairs within `dedup_window`.
    #[must_use]
    pub const fn new(dedup_window: Duration) -> Self {
        Self {
            dedup_window,
            last_sent: None,
            pending: Vec::new(),
        }
    }

    /// Enqueues an announcement at monotonic `now`, returning `false` if suppressed or deduplicated.
    pub fn announce(
        &mut self,
        message: impl Into<String>,
        politeness: Politeness,
        now: Duration,
    ) -> bool {
        if politeness == Politeness::Off {
            return false;
        }
        let message = message.into();
        if message.trim().is_empty() {
            return false;
        }
        if let Some((prev_msg, prev_pol, prev_at)) = &self.last_sent
            && prev_msg == &message
            && *prev_pol == politeness
            && now.saturating_sub(*prev_at) < self.dedup_window
        {
            return false;
        }
        self.last_sent = Some((message.clone(), politeness, now));
        self.pending.push(LiveAnnouncement {
            message,
            politeness,
        });
        true
    }

    /// Drains all accepted announcements ready for platform accessibility delivery.
    pub fn drain(&mut self) -> Vec<LiveAnnouncement> {
        std::mem::take(&mut self.pending)
    }
}

/// Lazy screen-reader text bridge for external document/PDF/office engines: supplies full paragraph
/// text and UTF-8 <-> UTF-16 caret/selection offsets only while an assistive reader is attached.
#[derive(Debug, Default)]
pub struct ExternalEngineTextStream {
    reader_attached: bool,
    paragraphs: BTreeMap<usize, String>,
}

impl ExternalEngineTextStream {
    /// Creates a detached external-engine text stream (zero read overhead while no reader is active).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks whether an assistive screen reader is actively attached.
    pub fn set_reader_attached(&mut self, attached: bool) {
        self.reader_attached = attached;
    }

    /// Updates paragraph `index` text from the external engine.
    pub fn set_paragraph(&mut self, index: usize, text: impl Into<String>) {
        self.paragraphs.insert(index, text.into());
    }

    /// Returns paragraph `index` text only if a screen reader is attached.
    #[must_use]
    pub fn paragraph_for_reader(&self, index: usize) -> Option<&str> {
        if !self.reader_attached {
            return None;
        }
        self.paragraphs.get(&index).map(String::as_str)
    }

    /// Maps a UTF-8 byte offset within paragraph `index` to its UTF-16 code-unit offset required by
    /// Windows UIA and macOS NSAccessibility text ranges.
    #[must_use]
    pub fn utf8_to_utf16(&self, index: usize, utf8_byte: usize) -> Option<usize> {
        let text = self.paragraph_for_reader(index)?;
        if utf8_byte > text.len() || !text.is_char_boundary(utf8_byte) {
            return None;
        }
        Some(text[..utf8_byte].encode_utf16().count())
    }
}
