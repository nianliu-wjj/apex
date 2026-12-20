//! Reusable interaction directives (GAP-ANALYSIS-V2 §18.18):
//! [`ClickOutsideDirective`], [`RepeatClickDirective`], [`TrapFocusDirective`],
//! and [`MousewheelDirective`].

use std::time::Duration;

use apex::core::{NodeId, Point, Rect};

/// Evaluates whether pointer presses land outside a target region (and optional exclusion anchors),
/// driving popovers, dropdowns, and context menus deterministically.
#[derive(Debug, Clone)]
pub struct ClickOutsideDirective {
    active: bool,
    target: Rect,
    exclusions: Vec<Rect>,
}

impl ClickOutsideDirective {
    /// Creates an active outside-click detector covering `target`.
    #[must_use]
    pub const fn new(target: Rect) -> Self {
        Self {
            active: true,
            target,
            exclusions: Vec::new(),
        }
    }

    /// Registers an additional anchor rectangle (such as the trigger button) treated as "inside".
    #[must_use]
    pub fn exclude(mut self, rect: Rect) -> Self {
        self.exclusions.push(rect);
        self
    }

    /// Enables or pauses outside-click detection.
    pub const fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Returns `true` when `active` and `point` lies outside both `target` and all exclusion rects.
    #[must_use]
    pub fn should_dismiss(&self, point: Point) -> bool {
        if !self.active {
            return false;
        }
        if self.target.contains(point) {
            return false;
        }
        !self.exclusions.iter().any(|rect| rect.contains(point))
    }
}

/// Press-and-hold auto-repeat directive (e.g. spinbutton steppers, scrollbar arrows).
/// Fires once on press, waits `initial_delay`, then repeats every `repeat_interval` until release.
#[derive(Debug, Clone)]
pub struct RepeatClickDirective {
    initial_delay: Duration,
    repeat_interval: Duration,
    pressed: bool,
    elapsed_since_press: Duration,
    initial_fired: bool,
    repeat_accum: Duration,
}

impl Default for RepeatClickDirective {
    fn default() -> Self {
        Self::new(Duration::from_millis(400), Duration::from_millis(80))
    }
}

impl RepeatClickDirective {
    /// Creates a repeat-click state machine with configurable initial delay and repeat period.
    #[must_use]
    pub fn new(initial_delay: Duration, repeat_interval: Duration) -> Self {
        Self {
            initial_delay,
            repeat_interval: repeat_interval.max(Duration::from_millis(1)),
            pressed: false,
            elapsed_since_press: Duration::ZERO,
            initial_fired: false,
            repeat_accum: Duration::ZERO,
        }
    }

    /// Begins a pointer press and immediately emits `1` trigger count.
    #[must_use]
    pub fn pointer_down(&mut self) -> u32 {
        self.pressed = true;
        self.elapsed_since_press = Duration::ZERO;
        self.initial_fired = false;
        self.repeat_accum = Duration::ZERO;
        1
    }

    /// Advances elapsed hold time by `dt` and returns how many repeat clicks fire in this step.
    #[must_use]
    pub fn tick(&mut self, dt: Duration) -> u32 {
        if !self.pressed || dt.is_zero() {
            return 0;
        }
        self.elapsed_since_press = self.elapsed_since_press.saturating_add(dt);
        if !self.initial_fired {
            if self.elapsed_since_press < self.initial_delay {
                return 0;
            }
            let overflow = self.elapsed_since_press.saturating_sub(self.initial_delay);
            self.initial_fired = true;
            let extra = (overflow.as_nanos() / self.repeat_interval.as_nanos()) as u32;
            self.repeat_accum = Duration::from_nanos(
                (overflow.as_nanos() % self.repeat_interval.as_nanos()) as u64,
            );
            return 1_u32.saturating_add(extra);
        }
        self.repeat_accum = self.repeat_accum.saturating_add(dt);
        let period = self.repeat_interval.as_nanos();
        let fires = (self.repeat_accum.as_nanos() / period) as u32;
        self.repeat_accum = Duration::from_nanos((self.repeat_accum.as_nanos() % period) as u64);
        fires
    }

    /// Ends the hold sequence and resets timers cleanly.
    pub fn pointer_up(&mut self) {
        self.pressed = false;
        self.elapsed_since_press = Duration::ZERO;
        self.initial_fired = false;
        self.repeat_accum = Duration::ZERO;
    }

    /// Whether a press is currently held.
    #[must_use]
    pub const fn is_pressed(&self) -> bool {
        self.pressed
    }
}

/// Modal keyboard focus-trap ring supporting cyclic `Tab` / `Shift+Tab` traversal and restoring
/// the opener's focus node on deactivation.
#[derive(Debug, Clone)]
pub struct TrapFocusDirective {
    active: bool,
    ring: Vec<NodeId>,
    current_index: Option<usize>,
    restore_target: Option<NodeId>,
}

impl Default for TrapFocusDirective {
    fn default() -> Self {
        Self::new()
    }
}

impl TrapFocusDirective {
    /// Creates an inactive focus trap.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active: false,
            ring: Vec::new(),
            current_index: None,
            restore_target: None,
        }
    }

    /// Activates the trap over focusable `ring`, recording `previous_focus` for restoration.
    /// Returns the initial focus node inside the trap (if any).
    pub fn activate(
        &mut self,
        ring: Vec<NodeId>,
        previous_focus: Option<NodeId>,
    ) -> Option<NodeId> {
        self.active = true;
        self.restore_target = previous_focus;
        self.ring = ring;
        if self.ring.is_empty() {
            self.current_index = None;
            None
        } else {
            self.current_index = Some(0);
            Some(self.ring[0])
        }
    }

    /// Moves focus forward (`shift == false`) or backward (`shift == true`), wrapping around the ring.
    pub fn step_tab(&mut self, shift: bool) -> Option<NodeId> {
        if !self.active || self.ring.is_empty() {
            return None;
        }
        let len = self.ring.len();
        let next = match self.current_index {
            None => 0,
            Some(idx) if shift => (idx + len - 1) % len,
            Some(idx) => (idx + 1) % len,
        };
        self.current_index = Some(next);
        Some(self.ring[next])
    }

    /// Deactivates the trap and returns the previously focused node that should regain focus.
    pub fn deactivate(&mut self) -> Option<NodeId> {
        self.active = false;
        self.current_index = None;
        self.ring.clear();
        self.restore_target.take()
    }

    /// Whether the focus trap is currently active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// Normalized scroll delta produced by [`MousewheelDirective`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedWheel {
    dx: f32,
    dy: f32,
}

impl NormalizedWheel {
    /// Horizontal delta in logical pixels.
    #[must_use]
    pub const fn dx(self) -> f32 {
        self.dx
    }

    /// Vertical delta in logical pixels.
    #[must_use]
    pub const fn dy(self) -> f32 {
        self.dy
    }
}

/// Cross-platform mousewheel normalization directive supporting line-to-pixel conversion,
/// Shift-axis swap, natural-scroll inversion, and max-step clamping.
#[derive(Debug, Clone, Copy)]
pub struct MousewheelDirective {
    line_height_px: f32,
    invert: bool,
    shift_swaps_axes: bool,
    max_step_px: f32,
}

impl Default for MousewheelDirective {
    fn default() -> Self {
        Self::new()
    }
}

impl MousewheelDirective {
    /// Creates a wheel normalizer with 40px/line default step and Shift horizontal axis swap.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            line_height_px: 40.0,
            invert: false,
            shift_swaps_axes: true,
            max_step_px: 480.0,
        }
    }

    /// Configures pixel scaling for discrete line-based scroll ticks.
    #[must_use]
    pub fn with_line_height(mut self, px: f32) -> Self {
        if px.is_finite() && px > 0.0 {
            self.line_height_px = px;
        }
        self
    }

    /// Inverts scroll direction (for natural scrolling preference).
    #[must_use]
    pub const fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    /// Normalizes raw `(dx, dy)` deltas (`is_line_delta == true` scales by `line_height_px`).
    #[must_use]
    pub fn normalize(
        &self,
        raw_dx: f32,
        raw_dy: f32,
        is_line_delta: bool,
        shift_held: bool,
    ) -> NormalizedWheel {
        let mut dx = if raw_dx.is_finite() { raw_dx } else { 0.0 };
        let mut dy = if raw_dy.is_finite() { raw_dy } else { 0.0 };
        if is_line_delta {
            dx *= self.line_height_px;
            dy *= self.line_height_px;
        }
        if shift_held && self.shift_swaps_axes && dx.abs() <= f32::EPSILON {
            dx = dy;
            dy = 0.0;
        }
        if self.invert {
            dx = -dx;
            dy = -dy;
        }
        NormalizedWheel {
            dx: dx.clamp(-self.max_step_px, self.max_step_px),
            dy: dy.clamp(-self.max_step_px, self.max_step_px),
        }
    }
}
