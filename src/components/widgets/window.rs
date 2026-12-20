//! Client-drawn title bar, with host-owned window actions.

use std::rc::Rc;

use crate::components::{Element, Material, PointerInput};

/// Action requested by the title bar. A host may route close through its own lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarAction {
    /// Start a native drag during the pointer press.
    Drag,
    /// Minimize the window.
    Minimize,
    /// Maximize or restore the window.
    ToggleMaximize,
    /// Ask the host to close the window.
    Close,
}

/// Creates a tinted window title bar; hide custom controls when using native ones.
/// Supply localized, accessible names for minimize, maximize/restore, and close.
pub fn title_bar(
    title: &str,
    controls: Option<[&str; 3]>,
    on_action: impl Fn(TitleBarAction) + 'static,
) -> Element {
    let on_action = Rc::new(on_action);
    let drag = Rc::clone(&on_action);
    let label = Element::text(title)
        .layout(apex::layout::Style {
            flex_grow: 1.0,
            ..Default::default()
        })
        .padding(8.0)
        .on_pointer(move |event| {
            if matches!(event.input(), PointerInput::Down { .. }) {
                drag(TitleBarAction::Drag);
            }
        });
    let actions = [
        TitleBarAction::Minimize,
        TitleBarAction::ToggleMaximize,
        TitleBarAction::Close,
    ];
    let buttons = controls
        .into_iter()
        .flatten()
        .zip(actions)
        .map(|(label, action)| {
            let on_action = Rc::clone(&on_action);
            Element::button(label, move || on_action(action))
        });
    Element::row(std::iter::once(label).chain(buttons))
        .gap(4.0)
        .material(Material::Mica)
}
