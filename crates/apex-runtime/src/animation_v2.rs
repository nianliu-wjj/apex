//! Animation v2 & Gesture Recognizer (GAP-ANALYSIS-V2 §12.4, §18.6, §18.13, §18.18):
//! - Anime-compatible timeline position DSL (`"<"`, `"<<"`, `"+=100"`, `"label-=25"`),
//!   `restart`/`complete`/`revert`/`stretch`, and Promise-like [`CompletionHandle`];
//! - Additive/Takeover composition (`CompositionV2`), per-property [`Animatable`] channels,
//!   and media-query [`AnimationScope`] with clean revert;
//! - Automatic [`LayoutTransition`] (FLIP diff across `NodeId -> Rect` snapshots governed by [`MotionPolicy`]);
//! - Naive-style animation primitives: [`BaseWave`], [`CollapseTransition`], [`NumberAnimation`],
//!   and [`IconSwitchTransition`];
//! - [`split_text`] (lines/words/chars with stagger from/axis/seed), [`TextScramble`],
//!   [`SvgDrawable`], [`SvgMorph`], and [`MotionPath`];
//! - Multi-touch [`Gesture`] & [`GestureRecognizer`] (8 DIP pan threshold, pinch, rotate,
//!   long-press, and inertial release velocity).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

use apex_core::{NodeId, Point, Rect};

use crate::{AnimationError, Easing, MotionPolicy, SpringState, Timeline, Track};

/// Parsed timeline placement expression compatible with anime.js / GSAP position DSL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionSpec {
    /// Absolute offset from timeline zero.
    Absolute(Duration),
    /// Offset relative to the previous track's end time (`"+=100"` or `"-=50"`).
    RelativeEnd(i64),
    /// Offset relative to the previous track's start time (`"<"`, `"<+50"`, `"<-20"`).
    PreviousStart(i64),
    /// Offset relative to the first track's start time (`"<<"`, `"<<+50"`).
    FirstStart(i64),
    /// Offset relative to a named label (`"intro"`, `"intro+=100"`, `"intro-=25"`).
    Label {
        /// Label identifier.
        name: String,
        /// Signed millisecond delta from the label timestamp.
        delta_ms: i64,
    },
}

impl PositionSpec {
    /// Parses a timeline position DSL string into a [`PositionSpec`].
    ///
    /// # Errors
    /// Returns [`AnimationError::Label`] if the expression cannot be parsed.
    pub fn parse(expr: &str) -> Result<Self, AnimationError> {
        let s = expr.trim();
        if s.is_empty() {
            return Err(AnimationError::Label);
        }
        if let Some(rest) = s.strip_prefix("<<") {
            let delta = parse_optional_delta(rest)?;
            return Ok(Self::FirstStart(delta));
        }
        if let Some(rest) = s.strip_prefix('<') {
            let delta = parse_optional_delta(rest)?;
            return Ok(Self::PreviousStart(delta));
        }
        if let Some(rest) = s.strip_prefix("+=") {
            let ms: i64 = rest.trim().parse().map_err(|_| AnimationError::Label)?;
            return Ok(Self::RelativeEnd(ms));
        }
        if let Some(rest) = s.strip_prefix("-=") {
            let ms: i64 = rest.trim().parse().map_err(|_| AnimationError::Label)?;
            return Ok(Self::RelativeEnd(-ms));
        }
        if let Ok(abs_ms) = s.parse::<u64>() {
            return Ok(Self::Absolute(Duration::from_millis(abs_ms)));
        }
        if let Some((name, rest)) = s.split_once("+=") {
            let ms: i64 = rest.trim().parse().map_err(|_| AnimationError::Label)?;
            return Ok(Self::Label {
                name: name.trim().to_owned(),
                delta_ms: ms,
            });
        }
        if let Some((name, rest)) = s.split_once("-=") {
            let ms: i64 = rest.trim().parse().map_err(|_| AnimationError::Label)?;
            return Ok(Self::Label {
                name: name.trim().to_owned(),
                delta_ms: -ms,
            });
        }
        Ok(Self::Label {
            name: s.to_owned(),
            delta_ms: 0,
        })
    }
}

fn parse_optional_delta(rest: &str) -> Result<i64, AnimationError> {
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let normalized = trimmed
        .strip_prefix("+=")
        .or_else(|| trimmed.strip_prefix('+'))
        .map_or(trimmed, |v| v);
    if let Some(neg) = normalized.strip_prefix("-=") {
        let ms: i64 = neg.trim().parse().map_err(|_| AnimationError::Label)?;
        return Ok(-ms);
    }
    normalized
        .trim()
        .parse::<i64>()
        .map_err(|_| AnimationError::Label)
}

fn shift_duration(base: Duration, delta_ms: i64) -> Duration {
    if delta_ms >= 0 {
        base.saturating_add(Duration::from_millis(delta_ms as u64))
    } else {
        base.saturating_sub(Duration::from_millis(delta_ms.unsigned_abs()))
    }
}

type CompletionCallback = Box<dyn FnOnce()>;

/// Promise-like completion handle resolved once an animation or timeline completes.
#[derive(Clone, Default)]
pub struct CompletionHandle {
    resolved: Rc<Cell<bool>>,
    callbacks: Rc<RefCell<Vec<CompletionCallback>>>,
}

impl CompletionHandle {
    /// Creates an unresolved completion handle.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a callback invoked immediately if already resolved, or once upon completion.
    pub fn on_complete(&self, cb: impl FnOnce() + 'static) {
        if self.resolved.get() {
            cb();
        } else {
            self.callbacks.borrow_mut().push(Box::new(cb));
        }
    }

    /// Marks the handle resolved and fires all registered callbacks once.
    pub fn resolve(&self) {
        if self.resolved.replace(true) {
            return;
        }
        let pending = std::mem::take(&mut *self.callbacks.borrow_mut());
        for cb in pending {
            cb();
        }
    }

    /// Resets completion state (e.g., on `restart`).
    pub fn reset(&self) {
        self.resolved.set(false);
    }

    /// Whether completion has already occurred.
    #[must_use]
    pub fn is_resolved(&self) -> bool {
        self.resolved.get()
    }
}

#[derive(Debug, Clone)]
struct DslEntry {
    target: String,
    offset: Duration,
    duration: Duration,
    from: f32,
    to: f32,
    easing: Easing,
}

/// Interactive timeline supporting anime-style position DSL, `restart`, `complete`, `revert`,
/// `stretch`, and Promise-like completion notification.
#[derive(Clone)]
pub struct TimelineDsl {
    entries: Vec<DslEntry>,
    labels: BTreeMap<String, Duration>,
    baselines: BTreeMap<String, f32>,
    first_start: Option<Duration>,
    last_start: Duration,
    last_end: Duration,
    position: Duration,
    completion: CompletionHandle,
}

impl Default for TimelineDsl {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineDsl {
    /// Creates an empty timeline builder/controller.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            labels: BTreeMap::new(),
            baselines: BTreeMap::new(),
            first_start: None,
            last_start: Duration::ZERO,
            last_end: Duration::ZERO,
            position: Duration::ZERO,
            completion: CompletionHandle::new(),
        }
    }

    /// Defines a named label at `time`.
    pub fn label(&mut self, name: impl Into<String>, time: Duration) -> &mut Self {
        self.labels.insert(name.into(), time);
        self
    }

    /// Appends a track placed by position DSL `pos_expr` (e.g. `"0"`, `"<+50"`, `"+=100"`, `"intro-=20"`).
    ///
    /// # Errors
    /// Returns [`AnimationError::Label`] if `pos_expr` references an unknown label or invalid syntax.
    pub fn add(
        &mut self,
        target: impl Into<String>,
        pos_expr: &str,
        duration: Duration,
        from: f32,
        to: f32,
        easing: Easing,
    ) -> Result<usize, AnimationError> {
        let spec = PositionSpec::parse(pos_expr)?;
        let offset = match spec {
            PositionSpec::Absolute(d) => d,
            PositionSpec::RelativeEnd(delta) => shift_duration(self.last_end, delta),
            PositionSpec::PreviousStart(delta) => shift_duration(self.last_start, delta),
            PositionSpec::FirstStart(delta) => {
                shift_duration(self.first_start.unwrap_or(Duration::ZERO), delta)
            }
            PositionSpec::Label { name, delta_ms } => {
                let base = self
                    .labels
                    .get(&name)
                    .copied()
                    .ok_or(AnimationError::Label)?;
                shift_duration(base, delta_ms)
            }
        };
        let target = target.into();
        self.baselines.entry(target.clone()).or_insert(from);
        if self.first_start.is_none() {
            self.first_start = Some(offset);
        }
        self.last_start = offset;
        self.last_end = offset.saturating_add(duration);
        self.entries.push(DslEntry {
            target,
            offset,
            duration,
            from,
            to,
            easing,
        });
        Ok(self.entries.len() - 1)
    }

    /// Compiles all DSL entries into a deterministic [`Timeline`].
    ///
    /// # Errors
    /// Propagates [`AnimationError`] if any track has non-finite values or overflowing time.
    pub fn compile(&self) -> Result<Timeline, AnimationError> {
        let mut tracks = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            let frames = if entry.duration.is_zero() {
                vec![(Duration::ZERO, entry.to)]
            } else {
                vec![(Duration::ZERO, entry.from), (entry.duration, entry.to)]
            };
            tracks.push(Track::new(entry.offset, frames, entry.easing)?);
        }
        Ok(Timeline::new(tracks))
    }

    /// Total duration across all tracks.
    #[must_use]
    pub fn total_duration(&self) -> Duration {
        self.entries
            .iter()
            .map(|e| e.offset.saturating_add(e.duration))
            .max()
            .unwrap_or(Duration::ZERO)
    }

    /// Scales every track offset and duration proportionally to match `new_total`.
    pub fn stretch(&mut self, new_total: Duration) {
        let old_total = self.total_duration();
        if old_total.is_zero() {
            return;
        }
        let ratio = new_total.as_secs_f64() / old_total.as_secs_f64();
        for entry in &mut self.entries {
            entry.offset = Duration::from_secs_f64((entry.offset.as_secs_f64() * ratio).max(0.0));
            entry.duration =
                Duration::from_secs_f64((entry.duration.as_secs_f64() * ratio).max(0.0));
        }
        self.position = Duration::from_secs_f64((self.position.as_secs_f64() * ratio).max(0.0));
    }

    /// Advances playback by `dt` and resolves [`Self::completion`] when reaching the end.
    pub fn advance(&mut self, dt: Duration) {
        let total = self.total_duration();
        self.position = self.position.saturating_add(dt).min(total);
        if self.position >= total {
            self.completion.resolve();
        }
    }

    /// Rewinds to zero and resets completion state (`restart`).
    pub fn restart(&mut self) {
        self.position = Duration::ZERO;
        self.completion.reset();
    }

    /// Jumps immediately to the final frame and resolves completion (`complete`).
    pub fn complete(&mut self) {
        self.position = self.total_duration();
        self.completion.resolve();
    }

    /// Reverts playback and returns baseline property values with zero residual animation state (`revert`).
    pub fn revert(&mut self) -> BTreeMap<String, f32> {
        self.position = Duration::ZERO;
        self.entries.clear();
        self.completion.reset();
        self.baselines.clone()
    }

    /// Samples target property `name` at the current timeline position.
    #[must_use]
    pub fn sample_target(&self, name: &str) -> Option<f32> {
        let mut active_val = None;
        for entry in &self.entries {
            if entry.target != name {
                continue;
            }
            if self.position < entry.offset {
                if active_val.is_none() {
                    active_val = Some(entry.from);
                }
                continue;
            }
            let elapsed = self.position.saturating_sub(entry.offset);
            let value = if entry.duration.is_zero() || elapsed >= entry.duration {
                entry.to
            } else {
                let t = (elapsed.as_secs_f64() / entry.duration.as_secs_f64()).clamp(0.0, 1.0);
                let frac = entry.easing.sample(t, elapsed);
                (f64::from(entry.from) + (f64::from(entry.to) - f64::from(entry.from)) * frac)
                    as f32
            };
            active_val = Some(value);
        }
        active_val.or_else(|| self.baselines.get(name).copied())
    }

    /// Promise-like completion handle for this timeline.
    #[must_use]
    pub fn completion(&self) -> CompletionHandle {
        self.completion.clone()
    }
}

/// Property composition mode including additive blending (GAP-ANALYSIS-V2 §18.6 & §18.13).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CompositionV2 {
    /// Latest active writer takes over completely (`takeover`).
    #[default]
    Replace,
    /// Averages competing writers cleanly.
    Blend,
    /// Sums each writer's delta (`sample - base`) onto the base value (`additive`).
    Additive,
    /// Temporarily muted without removal.
    Muted,
}

/// Resolves a list of `(mode, value)` contributions over `base` deterministically.
#[must_use]
pub fn compose_property_values(base: f64, contributions: &[(CompositionV2, f64)]) -> f64 {
    let mut acc = base;
    let mut has_writer = false;
    for &(mode, val) in contributions {
        match mode {
            CompositionV2::Muted => {}
            CompositionV2::Replace => {
                acc = val;
                has_writer = true;
            }
            CompositionV2::Blend => {
                acc = if has_writer { (acc + val) * 0.5 } else { val };
                has_writer = true;
            }
            CompositionV2::Additive => {
                acc += val - base;
                has_writer = true;
            }
        }
    }
    acc
}

/// Per-property independent spring tween container (`anime.createAnimatable`).
#[derive(Debug, Default, Clone)]
pub struct Animatable {
    channels: HashMap<String, SpringState>,
    stiffness: f64,
    damping: f64,
}

impl Animatable {
    /// Creates an animatable property bundle with shared spring `stiffness` and `damping`.
    #[must_use]
    pub fn new(stiffness: f64, damping: f64) -> Self {
        Self {
            channels: HashMap::new(),
            stiffness: if stiffness.is_finite() && stiffness > 0.0 {
                stiffness
            } else {
                260.0
            },
            damping: if damping.is_finite() && damping > 0.0 {
                damping
            } else {
                26.0
            },
        }
    }

    /// Initializes or retargets property `name` while preserving velocity mid-flight.
    pub fn set(&mut self, name: impl Into<String>, target: f64) {
        let key = name.into();
        if let Some(spring) = self.channels.get_mut(&key) {
            spring.retarget(target);
        } else if let Ok(spring) = SpringState::new(target, target, self.stiffness, self.damping) {
            self.channels.insert(key, spring);
        }
    }

    /// Initializes property `name` from `initial` moving toward `target`.
    pub fn animate_from_to(&mut self, name: impl Into<String>, initial: f64, target: f64) {
        if let Ok(spring) = SpringState::new(initial, target, self.stiffness, self.damping) {
            self.channels.insert(name.into(), spring);
        }
    }

    /// Steps every active property spring forward by `dt_secs`.
    pub fn step(&mut self, dt_secs: f64) {
        for spring in self.channels.values_mut() {
            spring.advance(dt_secs);
        }
    }

    /// Reads the current animated value of `name`.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<f64> {
        self.channels.get(name).map(|s| s.position())
    }

    /// Returns true when all property channels have settled.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.channels.values().all(|s| s.is_settled())
    }
}

/// Media-query gated animation scope (`anime.createScope`) supporting clean property revert.
#[derive(Debug, Clone)]
pub struct AnimationScope {
    min_width: Option<f32>,
    max_width: Option<f32>,
    require_reduced_motion: Option<bool>,
    baselines: BTreeMap<String, f64>,
    active_values: BTreeMap<String, f64>,
    active: bool,
}

impl Default for AnimationScope {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimationScope {
    /// Creates an unrestricted animation scope.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_width: None,
            max_width: None,
            require_reduced_motion: None,
            baselines: BTreeMap::new(),
            active_values: BTreeMap::new(),
            active: false,
        }
    }

    /// Restricts activation to viewports with `min_width..=max_width`.
    #[must_use]
    pub const fn with_width_range(
        mut self,
        min_width: Option<f32>,
        max_width: Option<f32>,
    ) -> Self {
        self.min_width = min_width;
        self.max_width = max_width;
        self
    }

    /// Restricts activation to a specific reduced-motion preference.
    #[must_use]
    pub const fn with_reduced_motion(mut self, required: bool) -> Self {
        self.require_reduced_motion = Some(required);
        self
    }

    /// Evaluates whether the scope matches the current viewport media environment.
    #[must_use]
    pub fn matches_media(&self, viewport_width: f32, reduced_motion: bool) -> bool {
        if let Some(min_w) = self.min_width
            && viewport_width < min_w
        {
            return false;
        }
        if let Some(max_w) = self.max_width
            && viewport_width > max_w
        {
            return false;
        }
        if let Some(req) = self.require_reduced_motion
            && reduced_motion != req
        {
            return false;
        }
        true
    }

    /// Records a property mutation inside this scope, snapshotting its `baseline` once.
    pub fn apply(&mut self, property: impl Into<String>, baseline: f64, animated: f64) {
        let key = property.into();
        self.baselines.entry(key.clone()).or_insert(baseline);
        self.active_values.insert(key, animated);
        self.active = true;
    }

    /// Reverts every property written inside this scope back to its original baseline.
    pub fn revert(&mut self) -> BTreeMap<String, f64> {
        self.active = false;
        self.active_values.clear();
        std::mem::take(&mut self.baselines)
    }

    /// Current scoped property value if active.
    #[must_use]
    pub fn value(&self, property: &str) -> Option<f64> {
        self.active
            .then(|| self.active_values.get(property).copied())
            .flatten()
    }
}

/// Automatic FLIP layout transition coordinator capturing pre-layout (`first`) and post-layout
/// (`last`) bounds for arbitrary scene nodes and governed by [`MotionPolicy`].
#[derive(Debug, Default)]
pub struct LayoutTransition {
    first: HashMap<NodeId, Rect>,
    last: HashMap<NodeId, Rect>,
    started_at: Option<Instant>,
    duration: Duration,
    easing: Easing,
}

impl LayoutTransition {
    /// Creates an empty automatic layout transition coordinator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records pre-layout node rectangles ("First" phase).
    pub fn capture_first(&mut self, rects: HashMap<NodeId, Rect>) {
        self.first = rects;
    }

    /// Diffs post-layout `last` bounds against previously captured `first` bounds and begins
    /// interpolating all moved/resized nodes under `policy`.
    pub fn commit_last(
        &mut self,
        last: HashMap<NodeId, Rect>,
        now: Instant,
        base_duration: Duration,
        easing: Easing,
        policy: MotionPolicy,
    ) -> usize {
        self.last = last;
        self.duration = policy.duration(base_duration);
        self.easing = easing;
        let moved = self
            .last
            .iter()
            .filter(|(id, rect)| self.first.get(id).is_some_and(|prev| prev != *rect))
            .count();
        if moved > 0 && !self.duration.is_zero() {
            self.started_at = Some(now);
        } else {
            self.started_at = None;
            self.first = self.last.clone();
        }
        moved
    }

    /// Samples the visual rectangle of `node` at `now`, clearing running state once settled.
    #[must_use]
    pub fn sample(&mut self, node: NodeId, now: Instant) -> Option<Rect> {
        let target = *self.last.get(&node)?;
        let Some(started) = self.started_at else {
            return Some(target);
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.duration {
            self.started_at = None;
            self.first = self.last.clone();
            return Some(target);
        }
        let origin = self.first.get(&node).copied().unwrap_or(target);
        let t = (elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0);
        let frac = self.easing.sample(t, elapsed) as f32;
        let a = origin.edges();
        let b = target.edges();
        let lerp = |x: f32, y: f32| x + (y - x) * frac;
        Rect::from_edges(
            lerp(a[0], b[0]),
            lerp(a[1], b[1]),
            lerp(a[2], b[2]),
            lerp(a[3], b[3]),
        )
        .or(Some(target))
    }

    /// Whether any node transition is currently active.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.started_at.is_some()
    }
}

/// Sampled ripple wave visual frame from [`BaseWave`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveFrame {
    progress: f32,
    scale: f32,
    opacity: f32,
}

impl WaveFrame {
    /// Normalized progress `0.0..=1.0`.
    #[must_use]
    pub const fn progress(self) -> f32 {
        self.progress
    }

    /// Expanding scale factor (`1.0..=1.25`).
    #[must_use]
    pub const fn scale(self) -> f32 {
        self.scale
    }

    /// Fading ring opacity (`0.45..=0.0`).
    #[must_use]
    pub const fn opacity(self) -> f32 {
        self.opacity
    }
}

/// Naive-style expanding focus/click ripple animation (`BaseWave`).
#[derive(Debug, Clone)]
pub struct BaseWave {
    duration: Duration,
    started_at: Option<Instant>,
}

impl BaseWave {
    /// Creates a wave animation with `duration`.
    #[must_use]
    pub const fn new(duration: Duration) -> Self {
        Self {
            duration,
            started_at: None,
        }
    }

    /// Triggers a new wave pulse at `now`, respecting `policy`.
    pub fn trigger(&mut self, now: Instant, policy: MotionPolicy) {
        let eff = policy.duration(self.duration);
        self.started_at = (!eff.is_zero()).then_some(now);
        self.duration = eff;
    }

    /// Samples the active wave frame, returning `None` when idle or finished.
    #[must_use]
    pub fn sample(&mut self, now: Instant) -> Option<WaveFrame> {
        let started = self.started_at?;
        let elapsed = now.saturating_duration_since(started);
        if self.duration.is_zero() || elapsed >= self.duration {
            self.started_at = None;
            return None;
        }
        let p = (elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0) as f32;
        let eased = 1.0 - (1.0 - p).powi(3);
        Some(WaveFrame {
            progress: p,
            scale: 1.0 + 0.25 * eased,
            opacity: 0.45 * (1.0 - eased),
        })
    }
}

/// Smooth height-folding accordion/panel transition (`CollapseTransition`).
#[derive(Debug, Clone)]
pub struct CollapseTransition {
    expanded: bool,
    from_height: f32,
    current_height: f32,
    target_height: f32,
    duration: Duration,
    started_at: Option<Instant>,
}

impl CollapseTransition {
    /// Creates a collapse controller starting collapsed (`0.0`) or expanded (`initial_height`).
    #[must_use]
    pub fn new(expanded: bool, initial_height: f32) -> Self {
        let h = if expanded && initial_height.is_finite() {
            initial_height.max(0.0)
        } else {
            0.0
        };
        Self {
            expanded,
            from_height: h,
            current_height: h,
            target_height: h,
            duration: Duration::from_millis(220),
            started_at: None,
        }
    }

    /// Toggles open toward `full_height` (`expanded == true`) or closes toward `0.0`.
    pub fn set_expanded(
        &mut self,
        expanded: bool,
        full_height: f32,
        now: Instant,
        base_duration: Duration,
        policy: MotionPolicy,
    ) {
        let cur = self.sample_height(now);
        let target = if expanded && full_height.is_finite() {
            full_height.max(0.0)
        } else {
            0.0
        };
        self.expanded = expanded;
        self.from_height = cur;
        self.target_height = target;
        self.duration = policy.duration(base_duration);
        if self.duration.is_zero() || (cur - target).abs() <= f32::EPSILON {
            self.current_height = target;
            self.started_at = None;
        } else {
            self.started_at = Some(now);
        }
    }

    /// Samples current height in logical pixels at `now`.
    pub fn sample_height(&mut self, now: Instant) -> f32 {
        let Some(started) = self.started_at else {
            return self.current_height;
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.duration {
            self.current_height = self.target_height;
            self.started_at = None;
            return self.current_height;
        }
        let t = (elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0);
        let eased = Easing::OutCubic.sample(t, elapsed) as f32;
        self.current_height = self.from_height + (self.target_height - self.from_height) * eased;
        self.current_height
    }

    /// Returns whether content should remain mounted/visible (expanded or still animating shut).
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.expanded || self.started_at.is_some() || self.current_height > 0.0
    }
}

/// Request-animation-frame scalar number counter (`NumberAnimation`).
#[derive(Debug, Clone)]
pub struct NumberAnimation {
    from: f64,
    to: f64,
    precision: usize,
    duration: Duration,
    easing: Easing,
    started_at: Option<Instant>,
}

impl NumberAnimation {
    /// Creates a numeric tween from `from` to `to` formatted to `precision` decimal places.
    #[must_use]
    pub const fn new(
        from: f64,
        to: f64,
        duration: Duration,
        precision: usize,
        easing: Easing,
    ) -> Self {
        Self {
            from,
            to,
            precision,
            duration,
            easing,
            started_at: None,
        }
    }

    /// Starts the tween at `now` under `policy`.
    pub fn start(&mut self, now: Instant, policy: MotionPolicy) {
        self.duration = policy.duration(self.duration);
        self.started_at = Some(now);
    }

    /// Samples the numeric value at `now`.
    #[must_use]
    pub fn sample(&self, now: Instant) -> f64 {
        let Some(started) = self.started_at else {
            return self.from;
        };
        if self.duration.is_zero() {
            return self.to;
        }
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.duration {
            return self.to;
        }
        let t = (elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0);
        let frac = self.easing.sample(t, elapsed);
        self.from + (self.to - self.from) * frac
    }

    /// Formats the sampled value using fixed `precision` decimal digits.
    #[must_use]
    pub fn formatted(&self, now: Instant) -> String {
        format!("{:.*}", self.precision, self.sample(now))
    }
}

/// Sampled cross-fade + rotation frame from [`IconSwitchTransition`].
#[derive(Debug, Clone, PartialEq)]
pub struct IconSwitchFrame {
    outgoing: String,
    incoming: String,
    outgoing_opacity: f32,
    incoming_opacity: f32,
    rotation_deg: f32,
}

impl IconSwitchFrame {
    /// Previous icon identifier fading out.
    #[must_use]
    pub fn outgoing(&self) -> &str {
        &self.outgoing
    }

    /// New icon identifier fading in.
    #[must_use]
    pub fn incoming(&self) -> &str {
        &self.incoming
    }

    /// Outgoing icon alpha `0.0..=1.0`.
    #[must_use]
    pub const fn outgoing_opacity(&self) -> f32 {
        self.outgoing_opacity
    }

    /// Incoming icon alpha `0.0..=1.0`.
    #[must_use]
    pub const fn incoming_opacity(&self) -> f32 {
        self.incoming_opacity
    }

    /// Twist angle in degrees (`-90.0..=0.0`) applied to incoming glyph.
    #[must_use]
    pub const fn rotation_deg(&self) -> f32 {
        self.rotation_deg
    }
}

/// Smooth icon cross-fade and micro-rotation transition (`IconSwitchTransition`).
#[derive(Debug, Clone)]
pub struct IconSwitchTransition {
    outgoing: String,
    incoming: String,
    duration: Duration,
    started_at: Option<Instant>,
}

impl IconSwitchTransition {
    /// Creates an icon switch controller settled on `initial_icon`.
    #[must_use]
    pub fn new(initial_icon: impl Into<String>, duration: Duration) -> Self {
        let icon = initial_icon.into();
        Self {
            outgoing: icon.clone(),
            incoming: icon,
            duration,
            started_at: None,
        }
    }

    /// Transitions to `next_icon` at `now` under `policy`.
    pub fn switch_to(&mut self, next_icon: impl Into<String>, now: Instant, policy: MotionPolicy) {
        let next = next_icon.into();
        if next == self.incoming {
            return;
        }
        self.outgoing = std::mem::replace(&mut self.incoming, next);
        let eff = policy.duration(self.duration);
        self.duration = eff;
        self.started_at = (!eff.is_zero()).then_some(now);
    }

    /// Samples current cross-fade & rotation frame at `now`.
    #[must_use]
    pub fn sample(&mut self, now: Instant) -> IconSwitchFrame {
        let progress = match self.started_at {
            None => 1.0,
            Some(started) => {
                let elapsed = now.saturating_duration_since(started);
                if self.duration.is_zero() || elapsed >= self.duration {
                    self.started_at = None;
                    1.0
                } else {
                    (elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0) as f32
                }
            }
        };
        IconSwitchFrame {
            outgoing: self.outgoing.clone(),
            incoming: self.incoming.clone(),
            outgoing_opacity: 1.0 - progress,
            incoming_opacity: progress,
            rotation_deg: -90.0 * (1.0 - progress),
        }
    }
}

/// Granularity for [`split_text`] stagger choreography.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitMode {
    /// Split on newline boundaries.
    Lines,
    /// Split on whitespace word boundaries.
    Words,
    /// Split into individual Unicode scalar characters.
    Chars,
}

/// Origin index for stagger delay distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaggerFrom {
    /// Start at index 0.
    First,
    /// Start at the final element.
    Last,
    /// Radiate outward from the center element.
    Center,
    /// Radiate outward from a specific index.
    Index(usize),
}

/// Axis filter when distributing 2D grid stagger delays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaggerAxis {
    /// Use 1D linear distance or 2D Euclidean distance.
    Both,
    /// Distance along grid columns only.
    X,
    /// Distance along grid rows only.
    Y,
}

/// One tokenized segment produced by [`split_text`] with its computed stagger delay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitTextItem {
    text: String,
    index: usize,
    delay: Duration,
}

impl SplitTextItem {
    /// Token text slice.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Zero-based token index.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Assigned stagger start delay.
    #[must_use]
    pub const fn delay(&self) -> Duration {
        self.delay
    }
}

/// Splits `input` into lines/words/chars and assigns deterministic stagger delays supporting
/// `from` origin, optional 2D grid axis, and optional deterministic jitter `seed`.
#[must_use]
pub fn split_text(
    input: &str,
    mode: SplitMode,
    step: Duration,
    from: StaggerFrom,
    grid_cols: Option<usize>,
    axis: StaggerAxis,
    seed: Option<u64>,
) -> Vec<SplitTextItem> {
    let tokens: Vec<String> = match mode {
        SplitMode::Lines => input.lines().map(ToOwned::to_owned).collect(),
        SplitMode::Words => input.split_whitespace().map(ToOwned::to_owned).collect(),
        SplitMode::Chars => input.chars().map(|c| c.to_string()).collect(),
    };
    let count = tokens.len();
    if count == 0 {
        return Vec::new();
    }
    let origin = match from {
        StaggerFrom::First => 0.0_f64,
        StaggerFrom::Last => (count - 1) as f64,
        StaggerFrom::Center => (count - 1) as f64 * 0.5,
        StaggerFrom::Index(i) => i.min(count - 1) as f64,
    };
    tokens
        .into_iter()
        .enumerate()
        .map(|(idx, text)| {
            let dist = if let Some(cols) = grid_cols.filter(|&c| c > 0) {
                let ox = origin % cols as f64;
                let oy = (origin / cols as f64).floor();
                let x = (idx % cols) as f64;
                let y = (idx / cols) as f64;
                match axis {
                    StaggerAxis::X => (x - ox).abs(),
                    StaggerAxis::Y => (y - oy).abs(),
                    StaggerAxis::Both => ((x - ox).powi(2) + (y - oy).powi(2)).sqrt(),
                }
            } else {
                (idx as f64 - origin).abs()
            };
            let jitter = seed.map_or(0.0, |s| {
                let h = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add((idx as u64).wrapping_mul(1_442_695_040_888_963_407));
                ((h >> 33) as f64 / f64::from(u32::MAX)) * 0.25
            });
            let delay = Duration::from_secs_f64((step.as_secs_f64() * (dist + jitter)).max(0.0));
            SplitTextItem {
                text,
                index: idx,
                delay,
            }
        })
        .collect()
}

/// Deterministic progressive text scramble reveal animation (`TextScramble`).
#[derive(Debug, Clone)]
pub struct TextScramble {
    target: Vec<char>,
    charset: Vec<char>,
    seed: u64,
}

impl TextScramble {
    /// Creates a deterministic scramble reveal targeting `target`.
    #[must_use]
    pub fn new(target: &str, seed: u64) -> Self {
        Self {
            target: target.chars().collect(),
            charset: "!<>-_\\/[]{}=+*^?#ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
                .chars()
                .collect(),
            seed,
        }
    }

    /// Samples the revealed string at `progress` (`0.0` = fully scrambled, `1.0` = exact target).
    #[must_use]
    pub fn sample(&self, progress: f32) -> String {
        let p = progress.clamp(0.0, 1.0);
        let revealed = ((self.target.len() as f32) * p).floor() as usize;
        let step_bucket = (p * 100.0).round() as u64;
        self.target
            .iter()
            .enumerate()
            .map(|(i, &ch)| {
                if i < revealed || ch.is_whitespace() {
                    ch
                } else {
                    let h = self
                        .seed
                        .wrapping_add(step_bucket.wrapping_mul(31))
                        .wrapping_add((i as u64).wrapping_mul(131));
                    self.charset[(h as usize) % self.charset.len()]
                }
            })
            .collect()
    }
}

/// SVG stroke-drawing progress helper (`SvgDrawable`).
#[derive(Debug, Clone, Copy)]
pub struct SvgDrawable {
    path_length: f32,
}

impl SvgDrawable {
    /// Creates a drawable stroke helper for a path of total `path_length`.
    #[must_use]
    pub fn new(path_length: f32) -> Self {
        Self {
            path_length: if path_length.is_finite() && path_length > 0.0 {
                path_length
            } else {
                0.0
            },
        }
    }

    /// Computes `(stroke_dasharray, stroke_dashoffset)` for draw progress `[0.0..=1.0]`.
    #[must_use]
    pub fn dash_state(self, progress: f32) -> (f32, f32) {
        let p = progress.clamp(0.0, 1.0);
        (self.path_length, self.path_length * (1.0 - p))
    }
}

/// Resampling SVG polygon/path morpher (`SvgMorph`).
pub struct SvgMorph;

impl SvgMorph {
    /// Morphs between two polylines `from` and `to` at `t ∈ [0.0..=1.0]` by resampling both to
    /// `max(from.len(), to.len())` vertices.
    #[must_use]
    pub fn morph(from: &[Point], to: &[Point], t: f32) -> Vec<Point> {
        if from.is_empty() || to.is_empty() {
            return Vec::new();
        }
        let n = from.len().max(to.len());
        let a = resample_polyline(from, n);
        let b = resample_polyline(to, n);
        let clamped = f64::from(t.clamp(0.0, 1.0));
        a.into_iter()
            .zip(b)
            .map(|(p0, p1)| {
                let x = *p0.x() + (*p1.x() - *p0.x()) * clamped;
                let y = *p0.y() + (*p1.y() - *p0.y()) * clamped;
                Point::new(x, y)
            })
            .collect()
    }
}

fn resample_polyline(points: &[Point], target_len: usize) -> Vec<Point> {
    if points.len() == target_len || points.len() == 1 {
        return if points.len() == 1 {
            vec![points[0]; target_len]
        } else {
            points.to_vec()
        };
    }
    let last_src = (points.len() - 1) as f64;
    let last_dst = (target_len - 1).max(1) as f64;
    (0..target_len)
        .map(|i| {
            let pos = (i as f64 / last_dst) * last_src;
            let lo = (pos.floor() as usize).min(points.len() - 1);
            let hi = (lo + 1).min(points.len() - 1);
            let frac = pos - lo as f64;
            Point::new(
                *points[lo].x() + (*points[hi].x() - *points[lo].x()) * frac,
                *points[lo].y() + (*points[hi].y() - *points[lo].y()) * frac,
            )
        })
        .collect()
}

/// Parametric motion path sampling interpolated `(Point, heading_radians)` along a polyline.
#[derive(Debug, Clone)]
pub struct MotionPath {
    points: Vec<Point>,
    cumulative_lengths: Vec<f64>,
    total_length: f64,
}

impl MotionPath {
    /// Builds a motion path from ordered waypoints.
    #[must_use]
    pub fn new(points: Vec<Point>) -> Self {
        let mut cumulative = Vec::with_capacity(points.len());
        let mut total = 0.0_f64;
        if !points.is_empty() {
            cumulative.push(0.0);
            for pair in points.windows(2) {
                let dx = *pair[1].x() - *pair[0].x();
                let dy = *pair[1].y() - *pair[0].y();
                total += dx.hypot(dy);
                cumulative.push(total);
            }
        }
        Self {
            points,
            cumulative_lengths: cumulative,
            total_length: total,
        }
    }

    /// Total Euclidean arc length of the path.
    #[must_use]
    pub const fn total_length(&self) -> f64 {
        self.total_length
    }

    /// Samples `(position, tangent_angle_rad)` at normalized arc-length fraction `t ∈ [0.0..=1.0]`.
    #[must_use]
    pub fn sample(&self, t: f32) -> Option<(Point, f32)> {
        if self.points.is_empty() {
            return None;
        }
        if self.points.len() == 1 || self.total_length <= f64::EPSILON {
            return Some((self.points[0], 0.0));
        }
        let target_dist = f64::from(t.clamp(0.0, 1.0)) * self.total_length;
        let seg = self
            .cumulative_lengths
            .partition_point(|&d| d < target_dist)
            .clamp(1, self.points.len() - 1);
        let d0 = self.cumulative_lengths[seg - 1];
        let d1 = self.cumulative_lengths[seg];
        let frac = if (d1 - d0).abs() <= f64::EPSILON {
            0.0
        } else {
            ((target_dist - d0) / (d1 - d0)).clamp(0.0, 1.0)
        };
        let p0 = self.points[seg - 1];
        let p1 = self.points[seg];
        let dx = *p1.x() - *p0.x();
        let dy = *p1.y() - *p0.y();
        let pos = Point::new(*p0.x() + dx * frac, *p0.y() + dy * frac);
        Some((pos, dy.atan2(dx) as f32))
    }
}

/// High-level multi-touch & pointer gesture emitted by [`GestureRecognizer`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Single-pointer drag delta after exceeding the 8 DIP threshold.
    Pan {
        /// Horizontal delta in logical pixels.
        dx: f32,
        /// Vertical delta in logical pixels.
        dy: f32,
    },
    /// Two-finger rotation delta in radians.
    Rotate(f32),
    /// Two-finger pinch scale ratio (`> 1.0` zoom in, `< 1.0` zoom out).
    Pinch(f32),
    /// Release inertia velocity in logical pixels per second.
    Inertia {
        /// Horizontal release velocity.
        vx: f32,
        /// Vertical release velocity.
        vy: f32,
    },
    /// Stationary press held past the long-press threshold (triggers context menu / secondary action).
    LongPress(Point),
}

#[derive(Debug, Clone, Copy)]
struct ActiveContact {
    start: Point,
    last: Point,
    pressed_at: Instant,
    last_time: Instant,
    dragging: bool,
    long_press_emitted: bool,
    vx: f32,
    vy: f32,
}

/// Multi-touch gesture recognizer implementing 8 DIP drag activation, two-finger pinch & rotate,
/// long-press detection, and inertial release velocity estimation.
#[derive(Debug, Clone)]
pub struct GestureRecognizer {
    drag_threshold: f32,
    long_press_delay: Duration,
    contacts: BTreeMap<u64, ActiveContact>,
    prev_two_finger_dist: Option<f32>,
    prev_two_finger_angle: Option<f32>,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureRecognizer {
    /// Creates a gesture recognizer with standard 8 DIP drag threshold and 500ms long-press delay.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            drag_threshold: 8.0,
            long_press_delay: Duration::from_millis(500),
            contacts: BTreeMap::new(),
            prev_two_finger_dist: None,
            prev_two_finger_angle: None,
        }
    }

    /// Registers a pointer/touch contact down at `point` and `now`.
    pub fn pointer_down(&mut self, pointer_id: u64, point: Point, now: Instant) {
        self.contacts.insert(
            pointer_id,
            ActiveContact {
                start: point,
                last: point,
                pressed_at: now,
                last_time: now,
                dragging: false,
                long_press_emitted: false,
                vx: 0.0,
                vy: 0.0,
            },
        );
        self.refresh_two_finger_baseline();
    }

    /// Processes pointer movement, returning any recognized pan, pinch, or rotation gestures.
    pub fn pointer_move(&mut self, pointer_id: u64, point: Point, now: Instant) -> Vec<Gesture> {
        let mut out = Vec::new();
        let contact_count = self.contacts.len();
        let Some(contact) = self.contacts.get_mut(&pointer_id) else {
            return out;
        };
        let dx = (*point.x() - *contact.last.x()) as f32;
        let dy = (*point.y() - *contact.last.y()) as f32;
        let dt = now
            .saturating_duration_since(contact.last_time)
            .as_secs_f32();
        if dt > 1e-4 {
            contact.vx = dx / dt;
            contact.vy = dy / dt;
        }
        contact.last = point;
        contact.last_time = now;

        if contact_count == 1 {
            let total_dx = (*point.x() - *contact.start.x()) as f32;
            let total_dy = (*point.y() - *contact.start.y()) as f32;
            if !contact.dragging && total_dx.hypot(total_dy) >= self.drag_threshold {
                contact.dragging = true;
            }
            if contact.dragging {
                out.push(Gesture::Pan { dx, dy });
            }
        } else if contact_count >= 2
            && let Some((dist, angle)) = self.two_finger_metrics()
        {
            if let Some(prev_dist) = self.prev_two_finger_dist
                && prev_dist > 1e-3
            {
                let ratio = dist / prev_dist;
                if (ratio - 1.0).abs() > 1e-4 {
                    out.push(Gesture::Pinch(ratio));
                }
            }
            if let Some(prev_angle) = self.prev_two_finger_angle {
                let delta_angle = normalize_angle_delta(angle - prev_angle);
                if delta_angle.abs() > 1e-4 {
                    out.push(Gesture::Rotate(delta_angle));
                }
            }
            self.prev_two_finger_dist = Some(dist);
            self.prev_two_finger_angle = Some(angle);
        }
        out
    }

    /// Evaluates stationary contacts for long-press activation at `now`.
    pub fn tick(&mut self, now: Instant) -> Option<Gesture> {
        if self.contacts.len() != 1 {
            return None;
        }
        let contact = self.contacts.values_mut().next()?;
        if !contact.dragging
            && !contact.long_press_emitted
            && now.saturating_duration_since(contact.pressed_at) >= self.long_press_delay
        {
            contact.long_press_emitted = true;
            return Some(Gesture::LongPress(contact.last));
        }
        None
    }

    /// Ends a pointer contact, emitting [`Gesture::Inertia`] if it was actively dragging with speed.
    pub fn pointer_up(&mut self, pointer_id: u64) -> Option<Gesture> {
        let removed = self.contacts.remove(&pointer_id)?;
        self.refresh_two_finger_baseline();
        if removed.dragging && removed.vx.hypot(removed.vy) >= 20.0 {
            Some(Gesture::Inertia {
                vx: removed.vx,
                vy: removed.vy,
            })
        } else {
            None
        }
    }

    fn refresh_two_finger_baseline(&mut self) {
        if let Some((dist, angle)) = self.two_finger_metrics() {
            self.prev_two_finger_dist = Some(dist);
            self.prev_two_finger_angle = Some(angle);
        } else {
            self.prev_two_finger_dist = None;
            self.prev_two_finger_angle = None;
        }
    }

    fn two_finger_metrics(&self) -> Option<(f32, f32)> {
        let mut iter = self.contacts.values();
        let a = iter.next()?.last;
        let b = iter.next()?.last;
        let dx = (*b.x() - *a.x()) as f32;
        let dy = (*b.y() - *a.y()) as f32;
        Some((dx.hypot(dy), dy.atan2(dx)))
    }
}

fn normalize_angle_delta(mut rad: f32) -> f32 {
    while rad > std::f32::consts::PI {
        rad -= std::f32::consts::TAU;
    }
    while rad < -std::f32::consts::PI {
        rad += std::f32::consts::TAU;
    }
    rad
}
