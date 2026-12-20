//! Reusable interaction primitives (`PressableState`, `RovingFocus`, `FocusRingSpec`) and
//! WCAG 2.1 color contrast ratio validators (`docs/IMPLEMENTATION.md` §16.4, §16.9, §19.9).

use std::time::{Duration, Instant};

use apex::core::Color;

use crate::components::{ColorToken, Theme};

/// Outcome resolved when a [`PressableState`] pointer interaction completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressOutcome {
    /// Pointer pressed and released inside bounds before the long-press threshold.
    Clicked,
    /// Pointer held inside bounds past the configured long-press threshold.
    LongPressed,
    /// Press was cancelled (for example, pointer moved outside bounds before release).
    Cancelled,
}

/// Reusable press/long-press/leave-cancel interaction primitive shared across buttons, cards,
/// list items, and custom controls.
#[derive(Debug, Clone)]
pub struct PressableState {
    long_press_delay: Duration,
    pressed_at: Option<Instant>,
    hovered: bool,
    long_fired: bool,
}

impl Default for PressableState {
    fn default() -> Self {
        Self::new(Duration::from_millis(500))
    }
}

impl PressableState {
    /// Creates a pressable state with `long_press_delay` (typically 500 ms).
    #[must_use]
    pub const fn new(long_press_delay: Duration) -> Self {
        Self {
            long_press_delay,
            pressed_at: None,
            hovered: false,
            long_fired: false,
        }
    }

    /// Starts an active press at `now`.
    pub fn on_pointer_down(&mut self, now: Instant) {
        self.hovered = true;
        self.pressed_at = Some(now);
        self.long_fired = false;
    }

    /// Marks the pointer entering bounds.
    pub fn on_pointer_enter(&mut self) {
        self.hovered = true;
    }

    /// Cancels any active press when the pointer moves outside bounds, preventing accidental clicks.
    pub fn on_pointer_leave(&mut self) {
        self.hovered = false;
        self.pressed_at = None;
        self.long_fired = false;
    }

    /// Polls whether the active press crossed `long_press_delay` at `now` (fires at most once per press).
    pub fn check_long_press(&mut self, now: Instant) -> bool {
        if self.long_fired {
            return false;
        }
        if let Some(started) = self.pressed_at
            && now.saturating_duration_since(started) >= self.long_press_delay
        {
            self.long_fired = true;
            return true;
        }
        false
    }

    /// Finishes the interaction on pointer release and returns the resolved [`PressOutcome`].
    pub fn on_pointer_up(&mut self, now: Instant) -> PressOutcome {
        let Some(started) = self.pressed_at.take() else {
            return PressOutcome::Cancelled;
        };
        let was_long =
            self.long_fired || now.saturating_duration_since(started) >= self.long_press_delay;
        self.long_fired = false;
        if was_long {
            PressOutcome::LongPressed
        } else {
            PressOutcome::Clicked
        }
    }

    /// True while pointer press is active inside bounds.
    #[must_use]
    pub const fn is_pressed(&self) -> bool {
        self.pressed_at.is_some()
    }

    /// True while pointer hovers bounds.
    #[must_use]
    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }
}

/// Primary arrow-key navigation axis for [`RovingFocus`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RovingOrientation {
    /// Left/Right arrows move focus (tabs, toolbars, radio rows).
    Horizontal,
    /// Up/Down arrows move focus (menus, lists, sidebars).
    Vertical,
}

/// Single Tab-stop roving focus coordinator (`docs/IMPLEMENTATION.md` §16.9):
/// only the active index exposes `tab_stop = true`, while arrows / Home / End navigate items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RovingFocus {
    count: usize,
    active: usize,
    orientation: RovingOrientation,
    loop_around: bool,
}

impl RovingFocus {
    /// Creates a roving focus group over `count` items.
    #[must_use]
    pub const fn new(count: usize, orientation: RovingOrientation, loop_around: bool) -> Self {
        Self {
            count,
            active: 0,
            orientation,
            loop_around,
        }
    }

    /// Returns the currently focused item index.
    #[must_use]
    pub const fn active(self) -> usize {
        self.active
    }

    /// Returns the configured arrow axis orientation.
    #[must_use]
    pub const fn orientation(self) -> RovingOrientation {
        self.orientation
    }

    /// Returns `true` only for the single active Tab stop in this group.
    #[must_use]
    pub const fn is_tab_stop(self, index: usize) -> bool {
        self.count > 0 && index == self.active
    }

    /// Moves focus to the previous item (wrapping when `loop_around` is enabled).
    pub fn move_prev(&mut self) -> usize {
        if self.count == 0 {
            return 0;
        }
        if self.active > 0 {
            self.active -= 1;
        } else if self.loop_around {
            self.active = self.count - 1;
        }
        self.active
    }

    /// Moves focus to the next item (wrapping when `loop_around` is enabled).
    pub fn move_next(&mut self) -> usize {
        if self.count == 0 {
            return 0;
        }
        if self.active + 1 < self.count {
            self.active += 1;
        } else if self.loop_around {
            self.active = 0;
        }
        self.active
    }

    /// Jumps focus to the first item (`Home`).
    pub fn move_first(&mut self) -> usize {
        self.active = 0;
        self.active
    }

    /// Jumps focus to the last item (`End`).
    pub fn move_last(&mut self) -> usize {
        self.active = self.count.saturating_sub(1);
        self.active
    }
}

/// Visual focus-ring specification shared by all focusable controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusRingSpec {
    color: Color,
    width: f32,
    offset: f32,
    radius: f32,
    halo: Option<(Color, f32)>,
}

impl Default for FocusRingSpec {
    fn default() -> Self {
        Self {
            color: Theme::LIGHT.color(ColorToken::Focus),
            width: 2.0,
            offset: 2.0,
            radius: 6.0,
            halo: None,
        }
    }
}

impl FocusRingSpec {
    /// Creates a custom focus ring descriptor.
    #[must_use]
    pub fn new(color: Color, width: f32, offset: f32, radius: f32) -> Self {
        Self {
            color,
            width: if width.is_finite() {
                width.max(1.0)
            } else {
                1.0
            },
            offset: if offset.is_finite() {
                offset.max(0.0)
            } else {
                0.0
            },
            radius: if radius.is_finite() {
                radius.max(0.0)
            } else {
                0.0
            },
            halo: None,
        }
    }

    /// Adds a contrasting stroke immediately outside the ring, without changing its inset or width.
    /// A non-positive or non-finite width omits the halo.
    #[must_use]
    pub fn with_halo(mut self, color: Color, width: f32) -> Self {
        self.halo = (width.is_finite() && width > 0.0).then_some((color, width));
        self
    }

    /// Optional outer stroke as `(color, logical width)`.
    #[must_use]
    pub const fn halo(self) -> Option<(Color, f32)> {
        self.halo
    }

    /// Focus ring stroke color.
    #[must_use]
    pub const fn color(self) -> Color {
        self.color
    }

    /// Focus ring thickness in logical pixels.
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Distance from the control border box to the outer edge of the ring. At zero, the ring is inset.
    #[must_use]
    pub const fn offset(self) -> f32 {
        self.offset
    }

    /// Corner radius in logical pixels.
    #[must_use]
    pub const fn radius(self) -> f32 {
        self.radius
    }
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between foreground `fg` and background `bg`.
#[must_use]
pub fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Checks whether `(fg, bg)` satisfies WCAG 2.1 AA (`>= 4.5:1` normal text, `>= 3.0:1` large text).
#[must_use]
pub fn meets_wcag_aa(fg: Color, bg: Color, large_text: bool) -> bool {
    let threshold = if large_text { 3.0 } else { 4.5 };
    contrast_ratio(fg, bg) >= threshold
}

/// Checks whether `(fg, bg)` satisfies WCAG 2.1 AAA (`>= 7.0:1` normal text, `>= 4.5:1` large text).
#[must_use]
pub fn meets_wcag_aaa(fg: Color, bg: Color, large_text: bool) -> bool {
    let threshold = if large_text { 4.5 } else { 7.0 };
    contrast_ratio(fg, bg) >= threshold
}

fn relative_luminance(color: Color) -> f32 {
    let [r, g, b] = color.linear_rgb();
    (0.2126 * r + 0.7152 * g + 0.0722 * b) as f32
}
