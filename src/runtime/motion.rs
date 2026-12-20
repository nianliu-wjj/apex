//! Global 3-tier motion policy, dual-threshold velocity-preserving closed-form springs,
//! per-animation FPS slot scheduling with composition ownership (`Replace`/`Blend`/`Mute`),
//! draggable inertia, and scroll-progress synchronization.

use std::collections::HashMap;
use std::time::Duration;

use crate::runtime::AnimationError;

/// Global animation intensity preset.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    /// Full physics and duration animations.
    #[default]
    Full,
    /// Clamps transitions to at most 50ms and disables continuous decorative animations.
    Reduced,
    /// Disables all transitions and animations immediately (`0ms`).
    Disabled,
}

/// Application-wide motion policy governing transition durations, focus gating, and continuous FPS caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionPolicy {
    mode: MotionMode,
    window_focused: bool,
    max_continuous_fps: u32,
}

impl Default for MotionPolicy {
    fn default() -> Self {
        Self::new(MotionMode::Full)
    }
}

impl MotionPolicy {
    /// Creates a policy with `mode`, focused window state, and a default 60fps continuous cap.
    #[must_use]
    pub const fn new(mode: MotionMode) -> Self {
        Self {
            mode,
            window_focused: true,
            max_continuous_fps: 60,
        }
    }

    /// Updates whether the host window is currently focused (unfocused windows suspend continuous motion).
    #[must_use]
    pub const fn with_window_focused(mut self, focused: bool) -> Self {
        self.window_focused = focused;
        self
    }

    /// Caps continuous animation tick rate (clamped to `1..=240`).
    #[must_use]
    pub fn with_max_continuous_fps(mut self, fps: u32) -> Self {
        self.max_continuous_fps = fps.clamp(1, 240);
        self
    }

    /// Resolves effective transition duration in milliseconds under the active [`MotionMode`].
    #[must_use]
    pub const fn effective_duration_ms(self, requested_ms: u32) -> u32 {
        match self.mode {
            MotionMode::Full => requested_ms,
            MotionMode::Reduced => {
                if requested_ms > 50 {
                    50
                } else {
                    requested_ms
                }
            }
            MotionMode::Disabled => 0,
        }
    }

    /// Resolves effective transition duration under the active [`MotionMode`]:
    /// `Full` preserves `base`, `Reduced` caps at 50ms, and `Disabled` returns `Duration::ZERO`.
    #[must_use]
    pub fn duration(self, base: Duration) -> Duration {
        match self.mode {
            MotionMode::Full => base,
            MotionMode::Reduced => base.min(Duration::from_millis(50)),
            MotionMode::Disabled => Duration::ZERO,
        }
    }

    /// Returns whether continuous animations (particles, spinners, glides) are permitted to advance.
    #[must_use]
    pub const fn allows_continuous_animation(self) -> bool {
        matches!(self.mode, MotionMode::Full) && self.window_focused
    }

    /// Active [`MotionMode`].
    #[must_use]
    pub const fn mode(self) -> MotionMode {
        self.mode
    }

    /// Configured maximum FPS for continuous animations.
    #[must_use]
    pub const fn max_continuous_fps(self) -> u32 {
        self.max_continuous_fps
    }
}

/// Closed-form damped harmonic spring maintaining analytical position and instantaneous velocity,
/// supporting dual-threshold settlement and velocity-preserving mid-flight retargeting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringState {
    position: f64,
    velocity: f64,
    target: f64,
    stiffness: f64,
    damping: f64,
    pos_epsilon: f64,
    vel_epsilon: f64,
    settled: bool,
}

impl SpringState {
    /// Creates an active spring from `initial` toward `target` with positive `stiffness` and `damping`.
    ///
    /// # Errors
    /// Returns [`AnimationError::Spring`] if parameters are non-finite or non-positive.
    pub fn new(
        initial: f64,
        target: f64,
        stiffness: f64,
        damping: f64,
    ) -> Result<Self, AnimationError> {
        if !initial.is_finite()
            || !target.is_finite()
            || !stiffness.is_finite()
            || !damping.is_finite()
            || stiffness <= 0.0
            || damping <= 0.0
        {
            return Err(AnimationError::Spring);
        }
        let pos_epsilon = 0.001;
        let vel_epsilon = 0.001;
        let settled = (target - initial).abs() <= pos_epsilon;
        Ok(Self {
            position: if settled { target } else { initial },
            velocity: 0.0,
            target,
            stiffness,
            damping,
            pos_epsilon,
            vel_epsilon,
            settled,
        })
    }

    /// Redirects the spring toward `new_target` while preserving its exact current position and
    /// instantaneous velocity without discontinuity or velocity reset.
    pub fn retarget(&mut self, new_target: f64) {
        if !new_target.is_finite() {
            return;
        }
        self.target = new_target;
        self.settled = (self.target - self.position).abs() <= self.pos_epsilon
            && self.velocity.abs() <= self.vel_epsilon;
        if self.settled {
            self.position = new_target;
            self.velocity = 0.0;
        }
    }

    /// Advances the spring analytically by `dt_secs` using the exact under/critical/overdamped
    /// closed-form solution for both displacement and velocity.
    pub fn advance(&mut self, dt_secs: f64) {
        if self.settled || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let dt = dt_secs.min(0.1);
        let x0 = self.position - self.target;
        let v0 = self.velocity;
        let w0 = self.stiffness.sqrt();
        let zeta = self.damping / (2.0 * w0);

        // 三分支解析闭式解：同时精确求解位移 x(t) 与一阶导速度 v(t)，避免欧拉积分发散。
        let (x, v) = if (zeta - 1.0).abs() < 1e-6 {
            let decay = (-w0 * dt).exp();
            let c1 = x0;
            let c2 = v0 + w0 * x0;
            let x = (c1 + c2 * dt) * decay;
            let v = (c2 - w0 * (c1 + c2 * dt)) * decay;
            (x, v)
        } else if zeta < 1.0 {
            let wd = w0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * w0 * dt).exp();
            let c1 = x0;
            let c2 = (v0 + zeta * w0 * x0) / wd;
            let (s, c) = (wd * dt).sin_cos();
            let x = decay * (c1 * c + c2 * s);
            let v = decay * ((-zeta * w0 * c1 + wd * c2) * c + (-zeta * w0 * c2 - wd * c1) * s);
            (x, v)
        } else {
            let root = (zeta * zeta - 1.0).sqrt();
            let r1 = -w0 * (zeta - root);
            let r2 = -w0 * (zeta + root);
            let c1 = (v0 - r2 * x0) / (r1 - r2);
            let c2 = x0 - c1;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            let x = c1 * e1 + c2 * e2;
            let v = c1 * r1 * e1 + c2 * r2 * e2;
            (x, v)
        };

        self.position = self.target + x;
        self.velocity = v;
        if (self.target - self.position).abs() <= self.pos_epsilon
            && self.velocity.abs() <= self.vel_epsilon
        {
            self.position = self.target;
            self.velocity = 0.0;
            self.settled = true;
        }
    }

    /// Current spring position.
    #[must_use]
    pub const fn position(self) -> f64 {
        self.position
    }

    /// Current instantaneous velocity (units per second).
    #[must_use]
    pub const fn velocity(self) -> f64 {
        self.velocity
    }

    /// Whether both displacement and velocity have converged within their settlement thresholds.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        self.settled
    }
}

/// Property-write ownership semantics when multiple animations target the same property.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CompositionMode {
    /// Latest active track takes over and replaces earlier writers.
    #[default]
    Replace,
    /// Blends evenly with earlier active writers on the same property.
    Blend,
    /// Mutes the track without deleting it so it can be unmuted or sought cleanly.
    Mute,
}

/// Opaque track handle returned by [`AnimationScheduler::register_track`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimTrackId(u64);

#[derive(Debug, Clone)]
struct ScheduledTrack {
    id: AnimTrackId,
    property: String,
    from: f64,
    to: f64,
    duration_ms: u64,
    elapsed_ms: u64,
    fps_cap: u32,
    slot_accum_ms: u64,
    mode: CompositionMode,
    active: bool,
}

impl ScheduledTrack {
    fn sample(&self) -> f64 {
        if self.duration_ms == 0 {
            return self.to;
        }
        let t = (self.elapsed_ms as f64 / self.duration_ms as f64).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * t
    }
}

/// Unified animation frame-slot scheduler enforcing per-animation FPS caps, monotonic time progression,
/// property ownership arbitration (`Replace`/`Blend`/`Mute`), `seek`/`stretch`/`revert`, and
/// demand-driven next-frame registration for zero idle frames.
#[derive(Debug, Default)]
pub struct AnimationScheduler {
    policy: MotionPolicy,
    tracks: Vec<ScheduledTrack>,
    next_id: u64,
    next_requested_delay: Option<Duration>,
    reverted_values: HashMap<String, f64>,
}

impl AnimationScheduler {
    /// Creates an animation scheduler governed by `policy`.
    #[must_use]
    pub fn new(policy: MotionPolicy) -> Self {
        Self {
            policy,
            tracks: Vec::new(),
            next_id: 1,
            next_requested_delay: None,
            reverted_values: HashMap::new(),
        }
    }

    /// Registers a property animation track with explicit FPS cap and [`CompositionMode`].
    pub fn register_track(
        &mut self,
        property: impl Into<String>,
        from: f64,
        to: f64,
        duration_ms: u32,
        fps_cap: u32,
        mode: CompositionMode,
    ) -> AnimTrackId {
        let property = property.into();
        let eff_duration = u64::from(self.policy.effective_duration_ms(duration_ms));
        let id = AnimTrackId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        self.reverted_values.entry(property.clone()).or_insert(from);
        self.tracks.push(ScheduledTrack {
            id,
            property,
            from,
            to,
            duration_ms: eff_duration,
            elapsed_ms: 0,
            fps_cap: fps_cap.clamp(1, 240),
            slot_accum_ms: 0,
            mode,
            active: true,
        });
        id
    }

    /// Registers a component's desired next-frame wake delay, keeping the earliest deadline so idle
    /// scenes submit zero frames while animated widgets wake precisely on demand.
    pub fn request_frame_in(&mut self, delay: Duration) {
        self.next_requested_delay = Some(match self.next_requested_delay {
            Some(existing) => existing.min(delay),
            None => delay,
        });
    }

    /// Returns the earliest requested next-frame delay (`None` when completely idle).
    #[must_use]
    pub const fn next_frame_delay(&self) -> Option<Duration> {
        self.next_requested_delay
    }

    /// Advances all active tracks by monotonic `delta_ms`, applying per-track FPS frame slots and
    /// preventing backward jumps on late frames.
    pub fn tick(&mut self, delta_ms: u64) {
        self.next_requested_delay = None;
        for track in &mut self.tracks {
            if !track.active || track.mode == CompositionMode::Mute {
                continue;
            }
            let slot_ms = (1000 / u64::from(track.fps_cap)).max(1);
            track.slot_accum_ms = track.slot_accum_ms.saturating_add(delta_ms);
            if track.slot_accum_ms >= slot_ms {
                let step = (track.slot_accum_ms / slot_ms) * slot_ms;
                track.slot_accum_ms %= slot_ms;
                track.elapsed_ms = track.elapsed_ms.saturating_add(step).min(track.duration_ms);
            }
            if track.elapsed_ms < track.duration_ms {
                let next = Duration::from_millis(slot_ms);
                self.next_requested_delay = Some(match self.next_requested_delay {
                    Some(cur) => cur.min(next),
                    None => next,
                });
            }
        }
    }

    /// Jumps `id` directly to `elapsed_ms`.
    pub fn seek(&mut self, id: AnimTrackId, elapsed_ms: u64) {
        if let Some(track) = self.tracks.iter_mut().find(|t| t.id == id) {
            track.elapsed_ms = elapsed_ms.min(track.duration_ms);
        }
    }

    /// Scales a track's duration proportionally to `new_duration_ms`, preserving progress ratio.
    pub fn stretch(&mut self, id: AnimTrackId, new_duration_ms: u64) {
        if let Some(track) = self.tracks.iter_mut().find(|t| t.id == id) {
            let ratio = if track.duration_ms == 0 {
                1.0
            } else {
                track.elapsed_ms as f64 / track.duration_ms as f64
            };
            track.duration_ms = new_duration_ms;
            track.elapsed_ms = (ratio * new_duration_ms as f64).round() as u64;
        }
    }

    /// Removes `id` so property resolution cleanly reverts to surviving tracks or original baseline.
    pub fn revert(&mut self, id: AnimTrackId) {
        self.tracks.retain(|t| t.id != id);
    }

    /// Resolves the composed value of `property` across all active tracks in registration order.
    #[must_use]
    pub fn resolve_property(&self, property: &str) -> Option<f64> {
        let mut resolved: Option<f64> = None;
        for track in &self.tracks {
            if track.property != property || !track.active || track.mode == CompositionMode::Mute {
                continue;
            }
            let sample = track.sample();
            resolved = match (resolved, track.mode) {
                (None, _) | (Some(_), CompositionMode::Replace) => Some(sample),
                (Some(prev), CompositionMode::Blend) => Some((prev + sample) * 0.5),
                (prev, CompositionMode::Mute) => prev,
            };
        }
        resolved.or_else(|| self.reverted_values.get(property).copied())
    }
}

/// Interactive drag inertia with container clamping and optional snap-grid settling.
#[derive(Debug, Clone, Copy)]
pub struct DraggableInertia {
    position: f64,
    velocity: f64,
    min: f64,
    max: f64,
    snap_step: Option<f64>,
    settled: bool,
}

impl DraggableInertia {
    /// Creates a bounded inertia controller in `min..=max`.
    #[must_use]
    pub fn new(initial: f64, min: f64, max: f64) -> Self {
        Self {
            position: initial.clamp(min, max),
            velocity: 0.0,
            min,
            max,
            snap_step: None,
            settled: true,
        }
    }

    /// Enables post-release grid snapping at multiples of `step`.
    #[must_use]
    pub fn with_snap_step(mut self, step: f64) -> Self {
        self.snap_step = (step.is_finite() && step > 0.0).then_some(step);
        self
    }

    /// Releases the dragged element with initial `velocity` (units/sec).
    pub fn release(&mut self, velocity: f64) {
        self.velocity = if velocity.is_finite() { velocity } else { 0.0 };
        self.settled = false;
    }

    /// Advances inertial deceleration and snaps smoothly to bounds/grid.
    pub fn step(&mut self, dt_secs: f64) {
        if self.settled || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let dt = dt_secs.min(0.05);
        self.position = (self.position + self.velocity * dt).clamp(self.min, self.max);
        self.velocity *= (-8.0 * dt).exp();
        if self.velocity.abs() < 2.0 {
            if let Some(step) = self.snap_step {
                let target = ((self.position / step).round() * step).clamp(self.min, self.max);
                self.position += (target - self.position) * (1.0 - (-18.0 * dt).exp());
                if (target - self.position).abs() < 0.05 {
                    self.position = target;
                    self.velocity = 0.0;
                    self.settled = true;
                }
            } else {
                self.velocity = 0.0;
                self.settled = true;
            }
        }
    }

    /// Current clamped position.
    #[must_use]
    pub const fn position(self) -> f64 {
        self.position
    }

    /// Whether motion and snapping have settled.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        self.settled
    }
}

/// Bidirectional scroll-position to normalized `[0.0, 1.0]` animation progress mapper.
#[derive(Debug, Clone, Copy)]
pub struct ScrollSyncAnimation {
    start_offset: f64,
    end_offset: f64,
}

impl ScrollSyncAnimation {
    /// Creates a scroll-linked progress range `[start_offset, end_offset]`.
    #[must_use]
    pub const fn new(start_offset: f64, end_offset: f64) -> Self {
        Self {
            start_offset,
            end_offset,
        }
    }

    /// Computes normalized progress `0.0..=1.0` at scroll coordinate `offset`.
    #[must_use]
    pub fn progress_at(self, offset: f64) -> f64 {
        let span = self.end_offset - self.start_offset;
        if !span.is_finite() || span.abs() <= f64::EPSILON {
            return 0.0;
        }
        ((offset - self.start_offset) / span).clamp(0.0, 1.0)
    }
}
