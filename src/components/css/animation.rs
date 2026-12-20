//! CSS `@keyframes` animation rules and time-based property interpolation.

use std::collections::BTreeMap;

use apex::core::{Color, Rgba};
use apex_macros::{AllArgsConstructor, Getter, Setter};

use crate::components::css::stylesheet::CssValue;

/// Playback direction for a CSS `@keyframes` animation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum AnimationDirection {
    /// Plays `0% -> 100%` each iteration.
    #[default]
    Normal,
    /// Plays `100% -> 0%` each iteration.
    Reverse,
    /// Alternates forward on even iterations and backward on odd iterations.
    Alternate,
}

/// One parsed keyframe stop (`from` / `0%` .. `50%` .. `to` / `100%`).
#[derive(Debug, Clone, PartialEq, Getter, AllArgsConstructor)]
pub struct KeyframeStop {
    offset: f32,
    declarations: BTreeMap<String, CssValue>,
}

/// Parsed `@keyframes <name> { ... }` rule containing sorted stops.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct KeyframesRule {
    name: String,
    stops: Vec<KeyframeStop>,
}

/// Resolved animation timing descriptor attached to a styled element via `animation: ...`.
#[derive(Debug, Clone, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct CssAnimationSpec {
    name: String,
    duration_ms: f32,
    delay_ms: f32,
    iteration_count: f32,
    direction: AnimationDirection,
}

impl CssAnimationSpec {
    /// Parses a CSS `animation` shorthand (`"pulse 1000ms infinite alternate"`).
    #[must_use]
    pub fn parse_shorthand(raw: &str) -> Option<Self> {
        let mut name: Option<String> = None;
        let mut duration_ms = 0.0_f32;
        let mut delay_ms = 0.0_f32;
        let mut seen_duration = false;
        let mut iteration_count = 1.0_f32;
        let mut direction = AnimationDirection::Normal;

        for token in raw.split_whitespace() {
            let lower = token.to_ascii_lowercase();
            if lower == "infinite" {
                iteration_count = f32::INFINITY;
            } else if lower == "normal" {
                direction = AnimationDirection::Normal;
            } else if lower == "reverse" {
                direction = AnimationDirection::Reverse;
            } else if lower == "alternate" {
                direction = AnimationDirection::Alternate;
            } else if let Some(ms) = parse_time_ms(&lower) {
                if !seen_duration {
                    duration_ms = ms;
                    seen_duration = true;
                } else {
                    delay_ms = ms;
                }
            } else if let Ok(iters) = lower.parse::<f32>()
                && iters.is_finite()
                && iters >= 0.0
            {
                iteration_count = iters;
            } else if name.is_none()
                && !matches!(
                    lower.as_str(),
                    "linear"
                        | "ease"
                        | "ease-in"
                        | "ease-out"
                        | "ease-in-out"
                        | "forwards"
                        | "both"
                )
            {
                name = Some(token.to_owned());
            }
        }
        Some(Self::with_all(
            name?,
            duration_ms,
            delay_ms,
            iteration_count,
            direction,
        ))
    }
}

impl KeyframesRule {
    /// Constructs a sorted [`KeyframesRule`] from `name` and raw `stops`.
    #[must_use]
    pub fn new(name: impl Into<String>, mut stops: Vec<KeyframeStop>) -> Self {
        stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        Self {
            name: name.into(),
            stops,
        }
    }

    /// Evaluates interpolated CSS properties at `elapsed_ms` for `spec`.
    ///
    /// When `reduced_motion` is `true`, immediately snaps to the final keyframe (`1.0`) with zero
    /// motion so animations honor OS accessibility preferences cleanly.
    #[must_use]
    pub fn sample(
        &self,
        elapsed_ms: f32,
        spec: &CssAnimationSpec,
        reduced_motion: bool,
    ) -> BTreeMap<String, CssValue> {
        if self.stops.is_empty() {
            return BTreeMap::new();
        }
        let progress = if reduced_motion || *spec.duration_ms() <= 0.0 {
            1.0
        } else {
            let active = (elapsed_ms - *spec.delay_ms()).max(0.0);
            let raw_iter = active / *spec.duration_ms();
            let clamped = if spec.iteration_count().is_finite() {
                raw_iter.min(*spec.iteration_count())
            } else {
                raw_iter
            };
            let iter_idx = clamped.floor() as u64;
            let frac = if spec.iteration_count().is_finite()
                && clamped >= *spec.iteration_count()
                && *spec.iteration_count() > 0.0
            {
                1.0
            } else {
                clamped.fract()
            };
            match *spec.direction() {
                AnimationDirection::Normal => frac,
                AnimationDirection::Reverse => 1.0 - frac,
                AnimationDirection::Alternate => {
                    if iter_idx.is_multiple_of(2) {
                        frac
                    } else {
                        1.0 - frac
                    }
                }
            }
        };

        // 定位包含当前进度的相邻两个关键帧区间并按类型线性插值。
        let mut prev = &self.stops[0];
        let mut next = &self.stops[self.stops.len() - 1];
        for stop in &self.stops {
            if stop.offset <= progress {
                prev = stop;
            }
            if stop.offset >= progress {
                next = stop;
                break;
            }
        }
        let span = (next.offset - prev.offset).max(0.0);
        let local_t = if span <= f32::EPSILON {
            1.0
        } else {
            ((progress - prev.offset) / span).clamp(0.0, 1.0)
        };

        let mut out = prev.declarations.clone();
        for (prop, target) in &next.declarations {
            let val = match prev.declarations.get(prop) {
                Some(start) => interpolate_css_value(start, target, local_t),
                None => target.clone(),
            };
            out.insert(prop.clone(), val);
        }
        out
    }
}

fn interpolate_css_value(from: &CssValue, to: &CssValue, t: f32) -> CssValue {
    match (from, to) {
        (CssValue::Length(a), CssValue::Length(b)) => CssValue::Length(a + (b - a) * t),
        (CssValue::Number(a), CssValue::Number(b)) => CssValue::Number(a + (b - a) * t),
        (CssValue::Color(a), CssValue::Color(b)) => {
            let lerp_u8 = |x: u8, y: u8| -> u8 {
                (f32::from(x) + (f32::from(y) - f32::from(x)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            let color = Color::rgb(
                lerp_u8(*a.color().red(), *b.color().red()),
                lerp_u8(*a.color().green(), *b.color().green()),
                lerp_u8(*a.color().blue(), *b.color().blue()),
            );
            CssValue::Color(Rgba::new(color, lerp_u8(*a.alpha(), *b.alpha())))
        }
        _ => {
            if t < 0.5 {
                from.clone()
            } else {
                to.clone()
            }
        }
    }
}

fn parse_time_ms(token: &str) -> Option<f32> {
    if let Some(ms) = token.strip_suffix("ms") {
        ms.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
    } else if let Some(s) = token.strip_suffix('s') {
        s.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v * 1000.0)
    } else {
        None
    }
}
