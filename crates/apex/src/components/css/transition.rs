//! CSS `transition-*` / `duration-*` / `delay-*` / `ease-*` utilities.
//!
//! 自动过渡作用在节点自身的透明度、translate/scale、背景/前景/边框颜色上。
//! 渐变背景与子节点不参与过渡；ClassName 变化或交互态切换后从当前采样值重定向。

use apex::core::Rgba;

use std::time::{Duration, Instant};

/// Easing subset covering Tailwind `ease-linear|in|out|in-out`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TransitionEasing {
    /// Constant velocity.
    Linear,
    /// Accelerating.
    In,
    /// Decelerating.
    Out,
    /// Accelerate then decelerate (Tailwind default).
    #[default]
    InOut,
}

impl TransitionEasing {
    fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::In => t * t,
            Self::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOut => t * t * (3.0 - 2.0 * t),
        }
    }
}

/// One parsed transition utility contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionOp {
    /// `transition-none`.
    None,
    /// `transition` / `transition-all`.
    All,
    /// `transition-colors`.
    Colors,
    /// `transition-opacity`.
    Opacity,
    /// `transition-transform`.
    Transform,
    /// `duration-*` in milliseconds.
    Duration(f32),
    /// `delay-*` in milliseconds.
    Delay(f32),
    /// `ease-*`.
    Easing(TransitionEasing),
}

/// Resolved transition timing and animated property set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionSpec {
    colors: bool,
    opacity: bool,
    transform: bool,
    duration: Duration,
    delay: Duration,
    easing: TransitionEasing,
}

impl Default for TransitionSpec {
    fn default() -> Self {
        Self {
            colors: false,
            opacity: false,
            transform: false,
            duration: Duration::from_millis(150),
            delay: Duration::ZERO,
            easing: TransitionEasing::InOut,
        }
    }
}

impl TransitionSpec {
    /// 是否至少启用了一条通道（`transition-none` 时全为假）。
    #[must_use]
    pub const fn has_transition(self) -> bool {
        self.colors || self.opacity || self.transform
    }

    /// 是否过渡颜色通道。
    #[must_use]
    pub const fn colors(self) -> bool {
        self.colors
    }

    /// 是否过渡透明度。
    #[must_use]
    pub const fn opacity(self) -> bool {
        self.opacity
    }

    /// 是否过渡变换。
    #[must_use]
    pub const fn transform(self) -> bool {
        self.transform
    }

    /// Merges one utility contribution.
    pub fn apply_op(&mut self, op: TransitionOp) {
        match op {
            TransitionOp::None => {
                self.colors = false;
                self.opacity = false;
                self.transform = false;
            }
            TransitionOp::All => {
                self.colors = true;
                self.opacity = true;
                self.transform = true;
            }
            TransitionOp::Colors => self.colors = true,
            TransitionOp::Opacity => self.opacity = true,
            TransitionOp::Transform => self.transform = true,
            TransitionOp::Duration(ms) => self.duration = millis(ms),
            TransitionOp::Delay(ms) => self.delay = millis(ms),
            TransitionOp::Easing(easing) => self.easing = easing,
        }
    }

    /// Whether any animatable property is enabled.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.colors || self.opacity || self.transform
    }
}

fn millis(ms: f32) -> Duration {
    Duration::from_secs_f32((ms.max(0.0) / 1000.0).min(60.0))
}

/// Raw property targets sampled from the current resolved style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionTargets {
    opacity: f32,
    translate_x: f32,
    translate_y: f32,
    scale_x: f32,
    scale_y: f32,
    background: Option<Rgba>,
    foreground: Rgba,
    border: Option<Rgba>,
}

impl TransitionTargets {
    /// 用全部通道构造一组过渡目标。
    #[must_use]
    pub const fn new(
        opacity: f32,
        translate: [f32; 2],
        scale: [f32; 2],
        background: Option<Rgba>,
        foreground: Rgba,
        border: Option<Rgba>,
    ) -> Self {
        Self {
            opacity,
            translate_x: translate[0],
            translate_y: translate[1],
            scale_x: scale[0],
            scale_y: scale[1],
            background,
            foreground,
            border,
        }
    }

    /// Group opacity。
    #[must_use]
    pub const fn opacity(self) -> f32 {
        self.opacity
    }

    /// x 方向平移（像素）。
    #[must_use]
    pub const fn translate_x(self) -> f32 {
        self.translate_x
    }

    /// y 方向平移（像素）。
    #[must_use]
    pub const fn translate_y(self) -> f32 {
        self.translate_y
    }

    /// x 方向缩放。
    #[must_use]
    pub const fn scale_x(self) -> f32 {
        self.scale_x
    }

    /// y 方向缩放。
    #[must_use]
    pub const fn scale_y(self) -> f32 {
        self.scale_y
    }

    /// 实色背景目标；渐变或无背景为 `None`。
    #[must_use]
    pub const fn background(self) -> Option<Rgba> {
        self.background
    }

    /// 前景色目标。
    #[must_use]
    pub const fn foreground(self) -> Rgba {
        self.foreground
    }

    /// 边框色目标；无边框为 `None`。
    #[must_use]
    pub const fn border(self) -> Option<Rgba> {
        self.border
    }
}

/// Animated values substituted into paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionSample {
    opacity: f32,
    translate_x: f32,
    translate_y: f32,
    scale_x: f32,
    scale_y: f32,
    background: Option<Rgba>,
    foreground: Rgba,
    border: Option<Rgba>,
}

impl TransitionSample {
    /// Group opacity。
    #[must_use]
    pub const fn opacity(self) -> f32 {
        self.opacity
    }

    /// x 方向平移（像素）。
    #[must_use]
    pub const fn translate_x(self) -> f32 {
        self.translate_x
    }

    /// y 方向平移（像素）。
    #[must_use]
    pub const fn translate_y(self) -> f32 {
        self.translate_y
    }

    /// x 方向缩放。
    #[must_use]
    pub const fn scale_x(self) -> f32 {
        self.scale_x
    }

    /// y 方向缩放。
    #[must_use]
    pub const fn scale_y(self) -> f32 {
        self.scale_y
    }

    /// 仍存在时的背景色。
    #[must_use]
    pub const fn background(self) -> Option<Rgba> {
        self.background
    }

    /// 前景色。
    #[must_use]
    pub const fn foreground(self) -> Rgba {
        self.foreground
    }

    /// 仍存在时的边框色。
    #[must_use]
    pub const fn border(self) -> Option<Rgba> {
        self.border
    }
}

const NUMERIC: usize = 5;
const BACKGROUND: usize = 5;
const FOREGROUND: usize = 9;
const BORDER: usize = 13;
const CHANNELS: usize = 17;

/// Per-node automatic transition state.
#[derive(Debug, Clone)]
pub struct CssTransitionState {
    spec: TransitionSpec,
    current: [f32; CHANNELS],
    target: [f32; CHANNELS],
    from: [f32; CHANNELS],
    initialized: bool,
    started: Option<Instant>,
}

impl Default for CssTransitionState {
    fn default() -> Self {
        Self {
            spec: TransitionSpec::default(),
            current: [0.0; CHANNELS],
            target: [0.0; CHANNELS],
            from: [0.0; CHANNELS],
            initialized: false,
            started: None,
        }
    }
}

impl CssTransitionState {
    /// 是否仍在插值中。
    ///
    /// `advance` 结束时会把 `started` 置空，因此这里只需看该字段。
    #[must_use]
    pub const fn is_advancing(&self) -> bool {
        self.started.is_some()
    }

    /// Advances the state to `now` with new targets/spec and returns the sampled values.
    pub fn advance(
        &mut self,
        targets: &TransitionTargets,
        spec: TransitionSpec,
        now: Instant,
        reduced_motion: bool,
    ) -> TransitionSample {
        self.spec = spec;
        let targets = encode(targets);
        let background = targets.background.is_some();
        let border = targets.border.is_some();
        if !self.initialized {
            self.current = targets.values;
            self.target = targets.values;
            self.from = targets.values;
            self.initialized = true;
            return decode(self, &targets);
        }
        let mut next_target = targets.values;
        // 目标消失时保留当前通道值与存在标记，避免渐变/无边框状态触发脏动画。
        if !background {
            next_target[BACKGROUND..FOREGROUND]
                .copy_from_slice(&self.target[BACKGROUND..FOREGROUND]);
        }
        if !border {
            next_target[BORDER..].copy_from_slice(&self.target[BORDER..]);
        }
        let changed =
            (0..CHANNELS).any(|i| allowed(self.spec, i) && next_target[i] != self.target[i]);
        self.target = next_target;
        // 未启用的属性立即吸附到目标值。
        for index in 0..CHANNELS {
            if !allowed(self.spec, index) {
                self.current[index] = self.target[index];
            }
        }
        if changed {
            if !reduced_motion && !self.spec.duration.is_zero() {
                self.from = self.current;
                self.started = Some(now);
            } else {
                self.current = self.target;
                self.started = None;
            }
        }
        self.tick(now);
        decode(self, &targets)
    }

    /// Deadline of the in-flight transition.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let started = self.started?;
        Some(started + self.spec.delay + self.spec.duration)
    }

    fn tick(&mut self, now: Instant) {
        let Some(started) = self.started else {
            return;
        };
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= self.spec.delay + self.spec.duration {
            self.current = self.target;
            self.started = None;
            return;
        }
        let progress = if elapsed < self.spec.delay || self.spec.duration.is_zero() {
            0.0
        } else {
            let raw = (elapsed - self.spec.delay).as_secs_f32() / self.spec.duration.as_secs_f32();
            self.spec.easing.sample(raw)
        };
        for index in 0..CHANNELS {
            if allowed(self.spec, index) {
                self.current[index] =
                    self.from[index] + (self.target[index] - self.from[index]) * progress;
            } else {
                self.current[index] = self.target[index];
            }
        }
    }
}

struct Encoded {
    values: [f32; CHANNELS],
    background: Option<()>,
    border: Option<()>,
}

fn encode(targets: &TransitionTargets) -> Encoded {
    let mut values = [0.0; CHANNELS];
    values[0] = targets.opacity;
    values[1] = targets.translate_x;
    values[2] = targets.translate_y;
    values[3] = targets.scale_x;
    values[4] = targets.scale_y;
    if let Some(color) = targets.background {
        write_color(&mut values, BACKGROUND, color);
    }
    write_color(&mut values, FOREGROUND, targets.foreground);
    if let Some(color) = targets.border {
        write_color(&mut values, BORDER, color);
    }
    Encoded {
        values,
        background: targets.background.map(|_| ()),
        border: targets.border.map(|_| ()),
    }
}

fn write_color(values: &mut [f32; CHANNELS], offset: usize, color: Rgba) {
    values[offset] = f32::from(*color.color().red());
    values[offset + 1] = f32::from(*color.color().green());
    values[offset + 2] = f32::from(*color.color().blue());
    values[offset + 3] = f32::from(*color.alpha());
}

fn read_color(values: &[f32; CHANNELS], offset: usize) -> Rgba {
    let channel = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    Rgba::new(
        apex::core::Color::rgb(
            channel(values[offset]),
            channel(values[offset + 1]),
            channel(values[offset + 2]),
        ),
        channel(values[offset + 3]),
    )
}

fn decode(state: &CssTransitionState, targets: &Encoded) -> TransitionSample {
    TransitionSample {
        opacity: state.current[0],
        translate_x: state.current[1],
        translate_y: state.current[2],
        scale_x: state.current[3],
        scale_y: state.current[4],
        background: targets
            .background
            .map(|()| read_color(&state.current, BACKGROUND)),
        foreground: read_color(&state.current, FOREGROUND),
        border: targets.border.map(|()| read_color(&state.current, BORDER)),
    }
}

fn allowed(spec: TransitionSpec, channel: usize) -> bool {
    match channel {
        0 => spec.opacity,
        1..NUMERIC => spec.transform,
        _ => spec.colors,
    }
}

/// Parses one transition utility.
#[must_use]
pub fn parse_transition_utility(raw: &str) -> Option<TransitionOp> {
    match raw {
        "transition-none" => return Some(TransitionOp::None),
        "transition" | "transition-all" => return Some(TransitionOp::All),
        "transition-colors" => return Some(TransitionOp::Colors),
        "transition-opacity" => return Some(TransitionOp::Opacity),
        "transition-transform" => return Some(TransitionOp::Transform),
        "ease-linear" => return Some(TransitionOp::Easing(TransitionEasing::Linear)),
        "ease-in" => return Some(TransitionOp::Easing(TransitionEasing::In)),
        "ease-out" => return Some(TransitionOp::Easing(TransitionEasing::Out)),
        "ease-in-out" => return Some(TransitionOp::Easing(TransitionEasing::InOut)),
        _ => {}
    }
    if let Some(v) = raw.strip_prefix("duration-")
        && let Some(ms) = milliseconds(v)
    {
        return Some(TransitionOp::Duration(ms));
    }
    if let Some(v) = raw.strip_prefix("delay-")
        && let Some(ms) = milliseconds(v)
    {
        return Some(TransitionOp::Delay(ms));
    }
    None
}

fn milliseconds(raw: &str) -> Option<f32> {
    let value = match raw {
        "75" => 75.0,
        "100" => 100.0,
        "150" => 150.0,
        "200" => 200.0,
        "300" => 300.0,
        "500" => 500.0,
        "700" => 700.0,
        "1000" => 1000.0,
        _ => {
            let inner = raw.strip_prefix('[')?.strip_suffix(']')?;
            inner.strip_suffix("ms")?.parse::<f32>().ok()?
        }
    };
    (value >= 0.0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex::core::Color;

    fn targets(opacity: f32) -> TransitionTargets {
        TransitionTargets::new(
            opacity,
            [0.0, 0.0],
            [1.0, 1.0],
            Some(Color::rgb(255, 0, 0).into()),
            Color::rgb(0, 0, 0).into(),
            None,
        )
    }

    fn enabled() -> TransitionSpec {
        let mut spec = TransitionSpec::default();
        spec.apply_op(TransitionOp::All);
        spec
    }

    #[test]
    fn utilities_parse_duration_delay_and_easing() {
        assert_eq!(
            parse_transition_utility("transition"),
            Some(TransitionOp::All)
        );
        assert_eq!(
            parse_transition_utility("transition-colors"),
            Some(TransitionOp::Colors)
        );
        assert_eq!(
            parse_transition_utility("duration-[250ms]"),
            Some(TransitionOp::Duration(250.0))
        );
        assert_eq!(
            parse_transition_utility("delay-75"),
            Some(TransitionOp::Delay(75.0))
        );
        assert_eq!(
            parse_transition_utility("ease-in"),
            Some(TransitionOp::Easing(TransitionEasing::In))
        );
        assert_eq!(parse_transition_utility("duration-bogus"), None);

        let mut spec = TransitionSpec::default();
        spec.apply_op(TransitionOp::Duration(200.0));
        spec.apply_op(TransitionOp::Delay(50.0));
        assert!(!spec.is_enabled());
        spec.apply_op(TransitionOp::Opacity);
        assert!(spec.is_enabled());
    }

    #[test]
    fn opacity_animates_from_current_value_and_settles_on_deadline() {
        let start = Instant::now();
        let mut state = CssTransitionState::default();
        let first = state.advance(&targets(1.0), enabled(), start, false);
        assert_eq!(first.opacity, 1.0);
        assert!(state.deadline().is_none());

        let spec = enabled();
        state.advance(
            &targets(0.0),
            spec,
            start + Duration::from_millis(10),
            false,
        );
        assert!(state.deadline().is_some());
        let mid = state.advance(
            &targets(0.0),
            spec,
            start + Duration::from_millis(85),
            false,
        );
        // InOut 缓动在 50% 时给出 0.5 进度。
        assert!((mid.opacity - 0.5).abs() < 0.01, "{}", mid.opacity);

        let end = state.advance(
            &targets(0.0),
            spec,
            start + Duration::from_millis(160),
            false,
        );
        assert_eq!(end.opacity, 0.0);
        assert!(state.deadline().is_none());

        let reduced = state.advance(
            &targets(1.0),
            spec,
            start + Duration::from_millis(160),
            true,
        );
        assert_eq!(reduced.opacity, 1.0);
    }

    #[test]
    fn colors_interpolate_and_respect_property_flags() -> Result<(), Box<dyn std::error::Error>> {
        let start = Instant::now();
        let mut spec = TransitionSpec::default();
        spec.apply_op(TransitionOp::Colors);
        spec.apply_op(TransitionOp::Easing(TransitionEasing::Linear));
        let mut state = CssTransitionState::default();
        state.advance(&targets(1.0), spec, start, false);
        let mut changed = targets(1.0);
        changed.background = Some(Color::rgb(0, 0, 255).into());
        state.advance(&changed, spec, start + Duration::from_millis(10), false);
        let half = state.advance(&changed, spec, start + Duration::from_millis(85), false);
        let blue = half.background.ok_or("background")?;
        assert_eq!(*blue.color().red(), 128);

        // opacity 未启用：目标变化立即吸附。
        let mut disabled = targets(1.0);
        disabled.opacity = 0.2;
        let sample = state.advance(&disabled, spec, start + Duration::from_millis(300), false);
        assert_eq!(sample.opacity, 0.2, "{state:?}");
        Ok(())
    }
}
