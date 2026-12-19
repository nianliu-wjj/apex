//! Notch interaction state machine, analytical spring stepping, passthrough decision, and poll cadence.

use crate::platform::PollCadence;
use apex_base::core::Point;

use crate::macos::geometry::{NotchContour, NotchGeometry};

/// High-level interaction state of the floating Notch surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotchState {
    /// Collapsed around the physical camera housing (or compact capsule).
    #[default]
    Closed,
    /// Pointer hovering over the top hotzone; ears slightly expanded.
    Hovered,
    /// Full panel expanded below the menu bar.
    Open,
}

/// Output frame computed synchronously on every tick so contour, backdrop mask, and UI stay in lockstep.
#[derive(Debug, Clone, PartialEq)]
pub struct NotchFrame {
    state: NotchState,
    hover_progress: f32,
    open_progress: f32,
    contour: NotchContour,
    mouse_passthrough: bool,
    animating: bool,
    poll_cadence: PollCadence,
}

impl NotchFrame {
    /// Current logical state.
    #[must_use]
    pub const fn state(&self) -> NotchState {
        self.state
    }

    /// Hover transition progress.
    #[must_use]
    pub const fn hover_progress(&self) -> f32 {
        self.hover_progress
    }

    /// Open panel spring progress (may slightly overshoot `1.0` under damped spring dynamics).
    #[must_use]
    pub const fn open_progress(&self) -> f32 {
        self.open_progress
    }

    /// Synchronized canvas-local Bezier shell contour.
    #[must_use]
    pub const fn contour(&self) -> &NotchContour {
        &self.contour
    }

    /// Whether OS mouse passthrough should be enabled (true when cursor is outside the contour).
    #[must_use]
    pub const fn mouse_passthrough(&self) -> bool {
        self.mouse_passthrough
    }

    /// Whether another animation frame must be scheduled.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        self.animating
    }

    /// Recommended low-power polling interval for the next wake.
    #[must_use]
    pub const fn poll_cadence(&self) -> PollCadence {
        self.poll_cadence
    }
}

#[derive(Debug, Clone, Copy)]
struct SpringScalar {
    value: f32,
    velocity: f32,
    target: f32,
    stiffness: f32,
    damping: f32,
}

impl SpringScalar {
    const fn new(stiffness: f32, damping: f32) -> Self {
        Self {
            value: 0.0,
            velocity: 0.0,
            target: 0.0,
            stiffness,
            damping,
        }
    }

    fn set_target(&mut self, target: f32, reduced_motion: bool) {
        self.target = target;
        if reduced_motion {
            self.value = target;
            self.velocity = 0.0;
        }
    }

    fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let dt = dt_secs.clamp(0.0, 0.05);
        let disp = self.value - self.target;
        let accel = -self.stiffness * disp - self.damping * self.velocity;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;
        if (self.value - self.target).abs() < 0.001 && self.velocity.abs() < 0.005 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Drives Notch hover/open transitions, spring motion, hit-test passthrough, and adaptive polling.
#[derive(Debug, Clone)]
pub struct NotchController {
    geometry: NotchGeometry,
    state: NotchState,
    hover_spring: SpringScalar,
    open_spring: SpringScalar,
    reduced_motion: bool,
    locked: bool,
}

impl NotchController {
    /// Creates a closed controller bound to `geometry`.
    #[must_use]
    pub fn new(geometry: NotchGeometry) -> Self {
        Self {
            geometry,
            state: NotchState::Closed,
            hover_spring: SpringScalar::new(360.0, 32.0),
            open_spring: SpringScalar::new(280.0, 26.0),
            reduced_motion: false,
            locked: false,
        }
    }

    /// Configures reduced-motion accessibility behavior (instant snap, zero animation frames).
    pub fn set_reduced_motion(&mut self, enabled: bool) {
        self.reduced_motion = enabled;
        if enabled {
            self.sync_targets();
        }
    }

    /// Pauses polling when the desktop session locks while preserving user state.
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    /// Updates the target interaction state (`Closed`, `Hovered`, `Open`).
    pub fn set_state(&mut self, state: NotchState) {
        if self.state != state {
            self.state = state;
            self.sync_targets();
            #[cfg(feature = "logging")]
            apex_base::log::debug!(
                target: "apex.macos.notch",
                state = ?self.state,
                reduced_motion = self.reduced_motion,
                "notch state changed"
            );
        }
    }

    /// Replaces screen geometry after a display or DPI change without discarding state.
    pub fn set_geometry(&mut self, geometry: NotchGeometry) {
        self.geometry = geometry;
    }

    /// Advances the spring simulation by `dt_secs` and computes the synchronized [`NotchFrame`]
    /// for global cursor position `cursor_screen` (in top-down screen logical coordinates).
    pub fn tick(&mut self, dt_secs: f32, cursor_screen: Option<Point>) -> NotchFrame {
        let animating = if self.locked {
            false
        } else {
            let a = self.hover_spring.step(dt_secs, self.reduced_motion);
            let b = self.open_spring.step(dt_secs, self.reduced_motion);
            a || b
        };

        let contour = self
            .geometry
            .contour_at(self.hover_spring.value, self.open_spring.value);

        let [cl, ct, ..] = self.geometry.canvas().edges();
        let cursor_local =
            cursor_screen.map(|p| Point::new(*p.x() - f64::from(cl), *p.y() - f64::from(ct)));
        let inside_shell = cursor_local.is_some_and(|p| contour.contains(p));
        let in_top_hotzone = cursor_screen.is_some_and(|p| *p.y() <= 120.0);

        let poll_cadence = if self.locked {
            PollCadence::Idle
        } else if animating || in_top_hotzone {
            PollCadence::Active
        } else if self.state == NotchState::Open {
            PollCadence::Warm
        } else {
            PollCadence::Idle
        };

        NotchFrame {
            state: self.state,
            hover_progress: self.hover_spring.value,
            open_progress: self.open_spring.value,
            contour,
            mouse_passthrough: !inside_shell,
            animating,
            poll_cadence,
        }
    }

    fn sync_targets(&mut self) {
        match self.state {
            NotchState::Closed => {
                self.hover_spring.set_target(0.0, self.reduced_motion);
                self.open_spring.set_target(0.0, self.reduced_motion);
            }
            NotchState::Hovered => {
                self.hover_spring.set_target(1.0, self.reduced_motion);
                self.open_spring.set_target(0.0, self.reduced_motion);
            }
            NotchState::Open => {
                self.hover_spring.set_target(1.0, self.reduced_motion);
                self.open_spring.set_target(1.0, self.reduced_motion);
            }
        }
    }
}
