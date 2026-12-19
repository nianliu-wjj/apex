//! Navigation and keyboard-accessible command surfaces.

use std::rc::Rc;

use crate::components::widgets::inputs::TabsModel;
use crate::components::widgets::{WidgetSize, flow};
use crate::components::{AccessibilityState, ColorToken, Element, Material, UiConfig};

/// Selectable horizontal strip for tools, sections, or mutually exclusive options.
pub fn selector_bar(
    model: &TabsModel,
    config: &UiConfig,
    on_activate: impl Fn(usize) + 'static,
) -> Element {
    flow(selection_buttons(model, config, on_activate, true), 4.0)
}

/// A horizontal selector coupled with the current content panel.
pub fn pivot(
    model: &TabsModel,
    panel: Element,
    config: &UiConfig,
    on_activate: impl Fn(usize) + 'static,
) -> Element {
    Element::column([selector_bar(model, config, on_activate), panel]).gap(8.0)
}

/// Side navigation coupled with the current destination panel.
pub fn navigation_view(
    model: &TabsModel,
    panel: Element,
    config: &UiConfig,
    on_activate: impl Fn(usize) + 'static,
) -> Element {
    Element::row([
        Element::column(selection_buttons(model, config, on_activate, false))
            .gap(4.0)
            .padding(4.0)
            .background_token(ColorToken::Sidebar)
            .ring_token(ColorToken::SidebarBorder, 1.0),
        panel,
    ])
    .gap(8.0)
}

fn selection_buttons(
    model: &TabsModel,
    config: &UiConfig,
    on_activate: impl Fn(usize) + 'static,
    underline: bool,
) -> impl Iterator<Item = Element> {
    let on_activate = Rc::new(on_activate);
    let padding = WidgetSize::Sm.padding(config.density());
    model.entries().map(move |(index, tab, selected)| {
        let on_activate = Rc::clone(&on_activate);
        let button = Element::button(tab.label(), move || on_activate(index))
            .key(tab.id())
            .padding(padding)
            .disabled(tab.is_disabled())
            .accessibility_state(AccessibilityState::Selected(selected));
        if underline {
            let mut indicator = Element::row([]).height(3.0).radius(1.5);
            if selected {
                indicator = indicator.background_token(ColorToken::Focus);
            }
            Element::column([button.quiet_button(selected), indicator])
        } else {
            button.sidebar_button(selected)
        }
    })
}

/// Stable identity and visible label for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandItem<'a> {
    id: &'a str,
    label: &'a str,
}

impl<'a> CommandItem<'a> {
    /// Uses a unique, stable identifier within the command surface.
    #[must_use]
    pub const fn new(id: &'a str, label: &'a str) -> Self {
        Self { id, label }
    }
}

/// Wraps commands into a toolbar. All actions use standard focusable buttons.
pub fn command_bar(commands: &[CommandItem<'_>], run: impl Fn(usize) + 'static) -> Element {
    flow(command_buttons(commands, "", run), 4.0)
}

/// Builds a searchable palette. The host owns query, visibility, and shortcut handling.
/// Results keep their original command indices. Tab and Enter use normal button navigation.
pub fn command_palette(
    search_label: &str,
    query: &str,
    commands: &[CommandItem<'_>],
    on_query: impl Fn(String) + 'static,
    run: impl Fn(usize) + 'static,
) -> Element {
    Element::column(
        std::iter::once(Element::text_input(search_label, query, on_query))
            .chain(command_buttons(commands, query, run)),
    )
    .gap(4.0)
    .padding(8.0)
    .radius(8.0)
    .material(Material::Acrylic)
}

fn command_buttons<'a>(
    commands: &'a [CommandItem<'a>],
    query: &str,
    run: impl Fn(usize) + 'static,
) -> impl Iterator<Item = Element> + 'a {
    let search = query.trim().to_lowercase();
    let run = Rc::new(run);
    commands
        .iter()
        .enumerate()
        .filter_map(move |(index, item)| {
            if !search.is_empty() && !item.label.to_lowercase().contains(&search) {
                return None;
            }
            let run = Rc::clone(&run);
            Some(
                Element::button(item.label, move || run(index))
                    .key(item.id)
                    .quiet_button(false),
            )
        })
}
