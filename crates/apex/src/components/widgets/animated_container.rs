//! Implicit transitions of a retained container's authored frame.

use std::time::{Duration, Instant};

use apex::core::{NodeId, Rgba};
use apex::layout::{Size, Style, style_helpers::length};

use crate::components::element::PaintStyle;
use crate::components::theme::ColorSource;
use crate::components::{CubicBezier, Element, Event, MotionTokens, Ui, UiError};

const FRAME_STEP: Duration = Duration::from_nanos(5_555_555);

/// A clipped column that animates changes to its logical size, translation, background, and
/// group opacity. The initial frame does not animate. Keep the same key to retain child state.
/// Wrap it in a separate [`super::SharedElement`] when both widgets control placement.
#[must_use]
pub struct AnimatedContainer {
    target: Frame,
    duration: Duration,
    curve: CubicBezier,
    on_finish: Option<Event<()>>,
}

impl AnimatedContainer {
    /// Sets the target width and height (subject to parent layout) and background color.
    /// Negative and non-finite sizes become zero. Uses the standard motion token by default.
    pub fn new(size: [f32; 2], background: impl Into<Rgba>) -> Self {
        let motion = MotionTokens::defaults();
        Self {
            target: Frame {
                size: size.map(|value| {
                    if value.is_finite() {
                        value.max(0.0)
                    } else {
                        0.0
                    }
                }),
                translation: [0.0; 2],
                background: background.into(),
                opacity: 1.0,
            },
            duration: motion.normal(),
            curve: motion.standard(),
            on_finish: None,
        }
    }

    /// Offsets paint, hit testing and semantic bounds without changing sibling layout.
    pub fn with_translation(mut self, translation: [f32; 2]) -> Self {
        self.target.translation = translation.map(|v| if v.is_finite() { v } else { 0.0 });
        self
    }

    /// Sets the whole group's opacity (clamped to 0–1, non-finite values treated as 1).
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.target.opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Sets timing for the next property change. Zero duration snaps any in-flight transition.
    pub const fn with_timing(mut self, duration: Duration, curve: CubicBezier) -> Self {
        self.duration = duration;
        self.curve = curve;
        self
    }

    /// Receives one event when the latest target is applied, including a reduced-motion snap.
    /// Superseded targets and unmounted transitions do not emit an event.
    pub fn on_finish(mut self, event: Event<()>) -> Self {
        self.on_finish = Some(event);
        self
    }

    /// Builds a non-focusable semantic group with its children in ordinary column flow.
    pub fn view(self, children: impl IntoIterator<Item = Element>) -> Element {
        let mut group = Element::column(children).clip(true);
        group.animated_container = Some(Box::new(self));
        group
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Frame {
    size: [f32; 2],
    translation: [f32; 2],
    background: Rgba,
    opacity: f32,
}

impl Frame {
    fn apply_size(self, style: &mut Style) {
        style.size = Size {
            width: length(self.size[0]),
            height: length(self.size[1]),
        };
    }

    fn apply_paint(self, paint: &mut PaintStyle) {
        paint.background = Some(ColorSource::Literal(self.background));
        let layer = paint
            .layer_spec
            .unwrap_or_default()
            .with_opacity(self.opacity);
        paint.layer_spec = (layer != Default::default()).then_some(layer);
    }

    fn interpolate(self, to: Self, t: f64) -> Self {
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        let position = |a: [f32; 2], b: [f32; 2]| {
            std::array::from_fn(|i| lerp(f64::from(a[i]), f64::from(b[i])) as f32)
        };
        let background = if self.background == to.background {
            self.background
        } else {
            Rgba::new(
                self.background.color().mix_oklab(*to.background.color(), t),
                lerp(
                    f64::from(*self.background.alpha()),
                    f64::from(*to.background.alpha()),
                )
                .round() as u8,
            )
        };
        Self {
            size: position(self.size, to.size),
            translation: position(self.translation, to.translation),
            background,
            opacity: lerp(f64::from(self.opacity), f64::from(to.opacity)) as f32,
        }
    }
}

pub(crate) struct ContainerTrack {
    spec: Box<AnimatedContainer>,
    current: Frame,
    destination: Frame,
    leg: Option<Leg>,
}

struct Leg {
    from: Frame,
    start: Instant,
    end: Instant,
    curve: CubicBezier,
}

impl ContainerTrack {
    pub(crate) fn new(spec: Box<AnimatedContainer>) -> Self {
        let current = spec.target;
        Self {
            spec,
            current,
            destination: current,
            leg: None,
        }
    }

    pub(crate) fn stage(&mut self, spec: Box<AnimatedContainer>) {
        self.spec = spec;
    }

    pub(crate) fn apply(&self, element: &mut Element) -> [f32; 2] {
        self.current.apply_size(&mut element.style);
        self.current.apply_paint(&mut element.paint);
        self.current.translation
    }

    pub(crate) fn deadline(&self, now: Instant) -> Option<Instant> {
        self.leg.as_ref().map(|leg| {
            now.checked_add(FRAME_STEP)
                .map_or(leg.end, |next| next.min(leg.end))
        })
    }

    fn sample(&mut self, now: Instant, reduced_motion: bool) -> bool {
        let changed = self.destination != self.spec.target;
        if !changed && self.leg.is_none() {
            return false;
        }
        if reduced_motion || self.spec.duration.is_zero() {
            self.destination = self.spec.target;
            self.current = self.destination;
            self.leg = None;
            return true;
        }
        if let Some(leg) = &self.leg {
            if now >= leg.end {
                self.current = self.destination;
                self.leg = None;
            } else if now > leg.start {
                let t = (now - leg.start).as_secs_f64() / (leg.end - leg.start).as_secs_f64();
                let eased = leg.curve.sample(t);
                let t = if eased.is_finite() {
                    eased.clamp(0.0, 1.0)
                } else {
                    t
                };
                self.current = leg.from.interpolate(self.destination, t);
            }
        }
        if changed {
            self.destination = self.spec.target;
            self.leg = now
                .checked_add(self.spec.duration)
                .filter(|_| self.current != self.destination)
                .map(|end| Leg {
                    from: self.current,
                    start: now,
                    end,
                    curve: self.spec.curve,
                });
            if self.leg.is_none() {
                self.current = self.destination;
            }
        }
        self.leg.is_none()
    }
}

impl Ui {
    pub(crate) fn sample_animated_containers(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(NodeId, Event<()>)>, UiError> {
        let mut finished = Vec::new();
        for (&id, track) in &mut self.container_tracks {
            let previous = track.current;
            if track.sample(now, self.preferences.reduced_motion())
                && let Some(event) = &track.spec.on_finish
            {
                finished.push((id, event.clone()));
            }
            let frame = track.current;
            if frame == previous {
                continue;
            }
            let node = self.nodes.get_mut(&id).ok_or(UiError::Missing(id))?;
            if frame.size != previous.size {
                frame.apply_size(&mut node.style);
                self.layout.set_style(id, node.style.clone())?;
                self.layout_dirty = true;
            }
            if frame.background != previous.background || frame.opacity != previous.opacity {
                frame.apply_paint(&mut node.paint);
                self.paint_dirty.insert(id);
            }
            if frame.translation != previous.translation {
                node.visual_translation = frame.translation;
                self.transform_dirty.insert(id);
            }
        }
        Ok(finished)
    }
}
