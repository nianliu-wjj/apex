use std::time::{Duration, Instant};

use apex::core::{NodeId, Point};

use crate::components::{Element, Ui, UiError};

/// Lifecycle phase of a routed touch contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    /// Contact pressed down on the surface.
    Started,
    /// Contact moved while touching.
    Moved,
    /// Contact lifted cleanly.
    Ended,
    /// Contact cancelled by the OS or focus loss.
    Cancelled,
}

/// 压感指针采样点（对齐 GPUI `mouse_pressure` / 触控笔压感笔画映射，见 §6.8.3 v1.5）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerSample {
    pressure: f32,
    phase: TouchPhase,
}

impl PointerSample {
    /// 归一化压力值（`0.0..=1.0`）。
    #[must_use]
    pub const fn pressure(&self) -> f32 {
        self.pressure
    }

    /// 指针接触生命周期阶段。
    #[must_use]
    pub const fn phase(&self) -> TouchPhase {
        self.phase
    }

    /// 创建并自动钳制压感采样点（过滤 NaN/无穷大）。
    #[must_use]
    pub fn new(pressure: f32, phase: TouchPhase) -> Self {
        let clamped = if pressure.is_finite() {
            pressure.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            pressure: clamped,
            phase,
        }
    }

    /// 将压感线性映射到目标笔画宽度区间 `[min_width, max_width]`。
    #[must_use]
    pub fn stroke_width(self, min_width: f32, max_width: f32) -> f32 {
        let lo = min_width.min(max_width).max(0.0);
        let hi = min_width.max(max_width).max(lo);
        lo + (hi - lo) * self.pressure
    }
}

/// Configurable multi-click recognizer (default 500 ms window, 4 logical px radius).
#[derive(Debug, Clone, Copy)]
pub struct ClickTracker {
    max_interval: Duration,
    max_distance: f64,
    last_position: Option<Point>,
    last_time: Option<Instant>,
    count: u8,
}

impl Default for ClickTracker {
    fn default() -> Self {
        Self::new(Duration::from_millis(500), 4.0)
    }
}

impl ClickTracker {
    /// Creates a click recognizer with custom interval and movement tolerance in logical pixels.
    #[must_use]
    pub const fn new(max_interval: Duration, max_distance: f64) -> Self {
        Self {
            max_interval,
            max_distance,
            last_position: None,
            last_time: None,
            count: 0,
        }
    }

    /// Registers a primary pointer press at `position` and `now`, returning the sequential click
    /// count (`1` single click, `2` double click, `3` triple click, ...).
    pub fn register_down(&mut self, position: Point, now: Instant) -> u8 {
        let within_window = self
            .last_time
            .is_some_and(|prev| now.saturating_duration_since(prev) <= self.max_interval);
        let within_distance = self.last_position.is_some_and(|prev| {
            let dx = *position.x() - *prev.x();
            let dy = *position.y() - *prev.y();
            (dx * dx + dy * dy).sqrt() <= self.max_distance
        });
        self.count = if within_window && within_distance {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.last_position = Some(position);
        self.last_time = Some(now);
        self.count
    }

    /// Resets any pending multi-click chain (for example on window blur).
    pub fn reset(&mut self) {
        self.last_position = None;
        self.last_time = None;
        self.count = 0;
    }
}

/// Primary, auxiliary, and touch pointer input in window-logical coordinates, supplied via [`Ui::pointer_input`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum PointerInput {
    /// Motion; position is absent when the cursor leaves the window.
    Move,
    /// Primary press. `extend` retains the caret anchor when clicking a text field.
    Down {
        /// Whether to extend the active selection.
        extend: bool,
    },
    /// Primary release, delivered to the original press target while it is mounted.
    Up,
    /// Secondary (typically right) mouse button press.
    SecondaryDown,
    /// Secondary (typically right) mouse button release.
    SecondaryUp,
    /// Middle mouse button press.
    MiddleDown,
    /// Middle mouse button release.
    MiddleUp,
    /// Multi-touch contact event routed with its contact identifier and lifecycle phase.
    Touch {
        /// Stable OS touch contact identifier.
        id: u64,
        /// Touch lifecycle phase.
        phase: TouchPhase,
    },
    /// End the current press without activation, for example on window deactivation.
    Cancel,
    /// Scroll by a signed distance in logical pixels; positive reveals content below.
    Scroll(f32),
    /// Scroll on both axes in logical pixels; positive reveals content to the right or below.
    ScrollXY(Point),
}

/// One routed pointer notification. The position may be absent even during capture.
pub struct PointerEvent {
    input: PointerInput,
    position: Option<Point>,
    target: NodeId,
    current: NodeId,
    stopped: bool,
    prevented: bool,
}

impl PointerEvent {
    /// Pointer operation being delivered.
    #[must_use]
    pub const fn input(&self) -> PointerInput {
        self.input
    }

    /// Current window-logical pointer position, if available.
    #[must_use]
    pub const fn position(&self) -> Option<Point> {
        self.position
    }

    /// Resolved target for this dispatch, including any implicit capture.
    #[must_use]
    pub const fn target(&self) -> NodeId {
        self.target
    }

    /// Node whose callback is currently running.
    #[must_use]
    pub const fn current_target(&self) -> NodeId {
        self.current
    }

    /// Skip all remaining callbacks without stopping the default behavior.
    pub const fn stop_propagation(&mut self) {
        self.stopped = true;
    }

    /// Skip default focus/activation/scroll behavior without stopping propagation.
    pub const fn prevent_default(&mut self) {
        self.prevented = true;
    }
}

type Handler = Box<dyn Fn(&mut PointerEvent)>;

#[derive(Default)]
pub(crate) struct Handlers {
    capture: Option<Handler>,
    target: Option<Handler>,
    bubble: Option<Handler>,
    pub(crate) file_drag: Option<crate::components::drag::FileHandler>,
}

#[derive(Clone, Copy)]
pub(crate) struct Press {
    target: NodeId,
    allow_activation: bool,
}

impl Element {
    /// Listens to a descendant's pointer event on the way from the root to the target.
    pub fn on_capture(mut self, handler: impl Fn(&mut PointerEvent) + 'static) -> Self {
        self.handlers.capture = Some(Box::new(handler));
        self
    }

    /// Listens when this element is the pointer target.
    pub fn on_pointer(mut self, handler: impl Fn(&mut PointerEvent) + 'static) -> Self {
        self.handlers.target = Some(Box::new(handler));
        self
    }

    /// Listens to a descendant's pointer event on the way back toward the root.
    pub fn on_bubble(mut self, handler: impl Fn(&mut PointerEvent) + 'static) -> Self {
        self.handlers.bubble = Some(Box::new(handler));
        self
    }
}

impl Ui {
    /// Dispatches an input operation through ancestor capture, target and ancestor bubble.
    /// Returns whether to synchronize (a callback ran or UI state changed).
    /// # Errors
    /// Returns an error if the text geometry needed to place the caret cannot be shaped.
    pub fn pointer_input(
        &mut self,
        input: PointerInput,
        position: Option<Point>,
    ) -> Result<bool, UiError> {
        self.reset_outside_press();
        let hit = position.and_then(|point| self.hit_test(point));
        let captured = self.press.map(|press| press.target);
        let target = match input {
            PointerInput::Move | PointerInput::Up => captured.or(hit),
            PointerInput::Cancel => captured,
            _ => hit,
        };
        let (invoked, prevented) = target.map_or((false, false), |target| {
            self.route_pointer(input, position, target)
        });
        let changed = match input {
            PointerInput::Down { extend } => {
                self.press = hit.map(|target| Press {
                    target,
                    allow_activation: !prevented,
                });
                !prevented && self.focus_at(position, extend)?
            }
            PointerInput::Up => {
                let press = self.press.take();
                !prevented
                    && press.is_some_and(|press| {
                        let clicked_hit = press.allow_activation && hit == Some(press.target);
                        if clicked_hit
                            && self
                                .nodes
                                .get(&press.target)
                                .is_some_and(|node| !node.disabled)
                        {
                            let clicks = self.last_click_count.max(1);
                            self.frame_clicks.insert(press.target, clicks);
                        }
                        clicked_hit
                            && self.toggle_tree_item_selection(press.target).map_or_else(
                                || self.activate(press.target),
                                |selected| selected | self.toggle_tree_branch(press.target),
                            )
                    })
            }
            PointerInput::Cancel => {
                self.press = None;
                false
            }
            PointerInput::Scroll(delta) => {
                if !prevented && let Some(t) = target {
                    *self.frame_scrolls.entry(t).or_insert(0.0) += delta;
                }
                !prevented && position.is_some_and(|point| self.scroll_by(point, delta))
            }
            PointerInput::ScrollXY(delta) => {
                if !prevented && let Some(t) = target {
                    *self.frame_scrolls.entry(t).or_insert(0.0) += *delta.y() as f32;
                }
                !prevented && position.is_some_and(|point| self.scroll_by_axes(point, delta))
            }
            PointerInput::Move
                if self.press.is_some_and(|press| press.allow_activation) && !prevented =>
            {
                if let Some((id, point)) = self
                    .focused
                    .filter(|&id| {
                        self.role(id) == Some(crate::components::Role::CodeEditor)
                            && captured.is_some_and(|target| {
                                target == id
                                    || self.nodes.get(&target).and_then(|node| node.parent)
                                        == Some(id)
                            })
                    })
                    .zip(position)
                {
                    self.place_editor_caret(id, point, true)?
                } else {
                    false
                }
            }
            PointerInput::Move
            | PointerInput::SecondaryDown
            | PointerInput::SecondaryUp
            | PointerInput::MiddleDown
            | PointerInput::MiddleUp
            | PointerInput::Touch { .. } => false,
        };
        let mouse_changed = !matches!(input, PointerInput::Touch { .. })
            && self.pointer_style(position, self.press.map(|press| press.target));
        Ok(invoked | changed | mouse_changed)
    }

    pub(crate) fn reset_outside_press(&mut self) {
        if self
            .press
            .is_some_and(|press| !self.allows_pointer(press.target))
        {
            self.clear_press();
        }
    }

    pub(crate) fn clear_press(&mut self) {
        self.press = None;
        self.pointer.capture = None;
    }

    fn route_pointer(
        &self,
        input: PointerInput,
        position: Option<Point>,
        target: NodeId,
    ) -> (bool, bool) {
        let mut ancestors = Vec::new();
        let trap = self.focus_trap();
        let mut next = self
            .nodes
            .get(&target)
            .and_then(|node| node.parent)
            .filter(|_| Some(target) != trap);
        while let Some(id) = next {
            let Some(node) = self.nodes.get(&id) else {
                break;
            };
            ancestors.push((id, &node.handlers));
            next = node.parent.filter(|_| Some(id) != trap);
        }
        let phases = ancestors
            .iter()
            .rev()
            .map(|(id, handlers)| (*id, handlers.capture.as_ref()))
            .chain(std::iter::once((
                target,
                self.nodes
                    .get(&target)
                    .and_then(|node| node.handlers.target.as_ref()),
            )))
            .chain(
                ancestors
                    .iter()
                    .map(|(id, handlers)| (*id, handlers.bubble.as_ref())),
            );
        let mut event = PointerEvent {
            input,
            position,
            target,
            current: target,
            stopped: false,
            prevented: false,
        };
        let mut invoked = false;
        for (id, handler) in phases {
            if let Some(handler) = handler {
                event.current = id;
                handler(&mut event);
                invoked = true;
                if event.stopped {
                    break;
                }
            }
        }
        (invoked, event.prevented)
    }
}
