use std::rc::Rc;

use crate::components::Element;

/// Typed, cloneable input to a retained component. Derive it with `#[derive(Clone, Props)]`.
///
/// ```
/// use apex::components::{Cx, Element, Event, Props, Slot, component};
/// #[derive(Clone, Props)]
/// struct TileProps {
///     label: &'static str,
///     on_pick: Event<&'static str>,
///     footer: Slot<()>,
/// }
/// #[component]
/// fn Tile(props: TileProps, _cx: Cx<'_>) -> Element {
///     Element::column([
///         Element::button(props.label, move || props.on_pick.emit(props.label)),
///         props.footer.render(()),
///     ])
/// }
/// let _ = Tile(TileProps {
///     label: "Item",
///     on_pick: Event::new(|_label| {}),
///     footer: Slot::new(|()| Element::text("Details")),
/// });
/// ```
pub trait Props: Clone + 'static {}

/// A handler for a typed value emitted by a child component.
pub struct Event<T>(Rc<dyn Fn(T)>);

impl<T> Clone for Event<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> Event<T> {
    /// Captures a parent-supplied callback.
    pub fn new(handler: impl Fn(T) + 'static) -> Self {
        Self(Rc::new(handler))
    }

    /// Sends the value to the callback synchronously.
    pub fn emit(&self, value: T) {
        (self.0)(value);
    }
}

/// Parent-authored content inserted by a component, with typed slot arguments.
/// Use separate fields on the props struct for named slots.
pub struct Slot<T>(Rc<dyn Fn(T) -> Element>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> Slot<T> {
    /// Captures content in the caller's Rust scope.
    pub fn new(build: impl Fn(T) -> Element + 'static) -> Self {
        Self(Rc::new(build))
    }

    /// Builds slot content with arguments provided by the receiving component.
    pub fn render(&self, args: T) -> Element {
        (self.0)(args)
    }
}
