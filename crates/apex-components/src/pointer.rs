use apex_core::{NodeId, Point};

use crate::{Element, Ui, UiError};

/// Primary pointer input in window-logical coordinates, supplied via [`Ui::pointer_input`].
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
    pub(crate) file_drag: Option<crate::drag::FileHandler>,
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
                        press.allow_activation
                            && hit == Some(press.target)
                            && self.activate(press.target)
                    })
            }
            PointerInput::Cancel => {
                self.press = None;
                false
            }
            PointerInput::Scroll(delta) => {
                !prevented && position.is_some_and(|point| self.scroll_by(point, delta))
            }
            PointerInput::ScrollXY(delta) => {
                !prevented && position.is_some_and(|point| self.scroll_by_axes(point, delta))
            }
            PointerInput::Move => false,
        };
        Ok(invoked | changed | self.pointer_style(position, self.press.map(|press| press.target)))
    }

    pub(crate) fn reset_outside_press(&mut self) {
        if self
            .press
            .is_some_and(|press| !self.allows_input(press.target))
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
