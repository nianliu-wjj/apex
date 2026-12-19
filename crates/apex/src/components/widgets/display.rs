//! Display and feedback widgets: Text, Icon, Image, Avatar, Badge, Alert, Kbd, Skeleton, Spinner, Progress, Empty.

use std::rc::Rc;

use apex::core::Rgba;

use crate::components::widgets::{BaseState, ResolvedRecipe, Variant, WidgetSize};
use crate::components::{ColorToken, Element, Role, UiConfig};

/// Renders themed body or heading text (`Text`).
pub fn text_view(content: impl Into<String>, size: WidgetSize, config: &UiConfig) -> Element {
    Element::text(content.into())
        .font_size(size.font_size())
        .foreground_token(ColorToken::Text)
        .theme(config.theme())
}

/// Renders a symbolic glyph or icon label (`Icon`) in a fixed square box.
pub fn icon(glyph: impl Into<String>, size_px: f32, config: &UiConfig) -> Element {
    let clamped = size_px.clamp(12.0, 96.0);
    Element::column([Element::text(glyph.into())
        .font_size((clamped * 0.75).max(10.0))
        .foreground_token(ColorToken::Text)])
    .width(clamped)
    .height(clamped)
    .theme(config.theme())
}

/// Renders an image placeholder or framed media slot (`Image`) with explicit dimensions and alt label.
pub fn image_box(alt: impl Into<String>, width: f32, height: f32, config: &UiConfig) -> Element {
    Element::column([Element::text(alt.into()).foreground_token(ColorToken::OnDisabled)])
        .width(width.max(16.0))
        .height(height.max(16.0))
        .padding(4.0)
        .radius(config.tokens().radius_sm())
        .background_token(ColorToken::Disabled)
        .clip(true)
}

/// Renders a circular monogram avatar (`Avatar`) derived from a display name.
pub fn avatar(name: &str, diameter: f32, config: &UiConfig) -> Element {
    let initials: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let label = if initials.is_empty() {
        String::from("?")
    } else {
        initials
    };
    let size = diameter.clamp(20.0, 96.0);
    Element::column([Element::text(label)
        .font_size((size * 0.4).max(10.0))
        .foreground_token(ColorToken::OnAction)])
    .width(size)
    .height(size)
    .padding(size * 0.2)
    .radius(size * 0.5)
    .background_token(ColorToken::Action)
    .theme(config.theme())
    .clip(true)
}

/// Renders a compact status pill (`Badge`).
pub fn badge(label: impl Into<String>, variant: Variant, config: &UiConfig) -> Element {
    let recipe = ResolvedRecipe::resolve(config, variant, BaseState::new());
    Element::row([Element::text(label.into())
        .font_size(config.tokens().font_size_sm())
        .foreground(recipe.foreground())])
    .padding(4.0 * config.density().scale())
    .radius(recipe.radius())
    .background(recipe.background())
}

/// Renders a prominent contextual banner (`Alert`) with title and description.
pub fn alert(
    title: impl Into<String>,
    description: impl Into<String>,
    variant: Variant,
    config: &UiConfig,
) -> Element {
    let recipe = ResolvedRecipe::resolve(config, variant, BaseState::new());
    Element::column([
        Element::text(title.into())
            .font_size(config.tokens().font_size_md())
            .foreground(recipe.foreground()),
        Element::text(description.into())
            .font_size(config.tokens().font_size_sm())
            .foreground(recipe.foreground()),
    ])
    .padding(config.tokens().spacing(1.25, config.density()))
    .gap(4.0)
    .radius(config.tokens().radius_md())
    .background(recipe.background())
}

/// Renders a keyboard shortcut keycap (`Kbd`).
pub fn kbd(shortcut: impl Into<String>, config: &UiConfig) -> Element {
    Element::row([Element::text(shortcut.into())
        .font_size(config.tokens().font_size_sm())
        .foreground_token(ColorToken::Text)])
    .padding(4.0)
    .radius(config.tokens().radius_sm())
    .background_token(ColorToken::Surface)
}

/// Renders a loading placeholder block (`Skeleton`).
pub fn skeleton(width: f32, height: f32, config: &UiConfig) -> Element {
    Element::column([])
        .width(width.max(8.0))
        .height(height.max(8.0))
        .radius(config.tokens().radius_sm())
        .background_token(ColorToken::Disabled)
}

/// A decorative loading placeholder with an optional, time-based highlight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shimmer {
    active: bool,
    phase: f32,
}

impl Shimmer {
    /// Starts with a phase offset in turns. Finite offsets wrap; non-finite offsets are zero.
    #[must_use]
    pub fn new(active: bool, phase: f32) -> Self {
        let phase = if phase.is_finite() {
            phase.rem_euclid(1.0)
        } else {
            0.0
        };
        Self { active, phase }
    }

    /// Renders a themed skeleton. Inactive and reduced-motion placeholders stay static.
    pub fn view(self, width: f32, height: f32, config: &UiConfig) -> Element {
        let mut element = skeleton(width, height, config).with_role(Role::Presentation);
        element.paint.shimmer_phase =
            (self.active && !config.reduced_motion()).then_some(self.phase);
        element
    }
}

/// Renders an activity indicator (`Spinner`) respecting reduced-motion settings.
pub fn spinner(label: impl Into<String>, phase: u8, config: &UiConfig) -> Element {
    const FRAMES: [&str; 4] = ["|", "/", "-", "\\"];
    let glyph = if config.reduced_motion() {
        "..."
    } else {
        FRAMES[(phase as usize) % FRAMES.len()]
    };
    Element::row([
        Element::text(glyph).foreground_token(ColorToken::Action),
        Element::text(label.into()).foreground_token(ColorToken::Text),
    ])
    .gap(6.0)
}

/// Renders a horizontal determinate progress bar (`Progress`) for `ratio` clamped to `0.0..=1.0`.
pub fn progress(ratio: f32, width: f32, height: f32, config: &UiConfig) -> Element {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let track_w = width.max(24.0);
    let track_h = height.max(6.0);
    let fill_w = (track_w * clamped).max(0.0);
    let fill_color: Rgba = config.theme().color(ColorToken::Action).into();
    let track = Element::column([])
        .width(track_w)
        .height(track_h)
        .radius(track_h * 0.5)
        .background_token(ColorToken::Disabled);
    let bar = Element::column([])
        .width(fill_w)
        .height(track_h)
        .radius(track_h * 0.5)
        .background(fill_color);
    Element::stack([track, bar]).width(track_w).height(track_h)
}

/// Renders an empty-data placeholder (`Empty`) with title, detail, and optional action element.
pub fn empty_state(
    title: impl Into<String>,
    detail: impl Into<String>,
    action: Option<Element>,
    config: &UiConfig,
) -> Element {
    let mut children = vec![
        Element::text(title.into())
            .font_size(config.tokens().font_size_lg())
            .foreground_token(ColorToken::Text),
        Element::text(detail.into())
            .font_size(config.tokens().font_size_sm())
            .foreground_token(ColorToken::OnDisabled),
    ];
    if let Some(btn) = action {
        children.push(btn);
    }
    Element::column(children)
        .padding(config.tokens().spacing(2.0, config.density()))
        .gap(8.0)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface)
}

/// Renders a selectable tag chip (`Chip`) that toggles emphasis when `selected` is true.
pub fn chip(
    label: impl Into<String>,
    selected: bool,
    config: &UiConfig,
    on_click: impl Fn() + 'static,
) -> Element {
    let variant = if selected {
        Variant::Primary
    } else {
        Variant::Secondary
    };
    let recipe = ResolvedRecipe::resolve(config, variant, BaseState::new().with_selected(selected));
    Element::button(label.into(), on_click)
        .font_size(config.tokens().font_size_sm())
        .padding(4.0 * config.density().scale())
        .radius(config.tokens().radius_lg())
        .background(recipe.background())
        .foreground(recipe.foreground())
}

/// Renders a structured list row (`ListItem`) with primary title and secondary subtitle.
pub fn list_item(
    title: impl Into<String>,
    subtitle: impl Into<String>,
    config: &UiConfig,
) -> Element {
    item_surface(
        [
            Element::text(title.into())
                .font_size(config.tokens().font_size_md())
                .foreground_token(ColorToken::Text),
            Element::text(subtitle.into())
                .font_size(config.tokens().font_size_sm())
                .foreground_token(ColorToken::OnDisabled),
        ],
        config,
    )
}

/// Composes a heading, an optional description and a content element as a detail row.
/// The row itself is not an action; interactive content keeps its own semantics.
///
/// ```
/// use apex::components::{UiConfig, widgets::{Thing, key_value}};
///
/// let config = UiConfig::default();
/// let row = Thing::new("Display")
///     .with_description("Active monitor")
///     .with_content(key_value("Refresh rate", "180 Hz", &config), false)
///     .view(&config);
/// ```
pub struct Thing {
    title: Rc<str>,
    description: Option<Rc<str>>,
    leading: Option<Element>,
    content: Option<Element>,
    content_indented: bool,
}

impl Thing {
    /// Creates a detail row with a heading. Other sections are initially absent.
    #[must_use]
    pub fn new(title: impl Into<Rc<str>>) -> Self {
        Self {
            title: title.into(),
            description: None,
            leading: None,
            content: None,
            content_indented: false,
        }
    }

    /// Sets secondary text. A blank description is omitted from layout and semantics.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<Rc<str>>) -> Self {
        let description = description.into();
        self.description = (!description.trim().is_empty()).then_some(description);
        self
    }

    /// Sets a leading element. Use [`Role::Presentation`] for decorative content.
    #[must_use]
    pub fn with_leading(mut self, leading: Element) -> Self {
        self.leading = Some(leading);
        self
    }

    /// Sets the content. When indented it aligns with the heading, not the leading element.
    #[must_use]
    pub fn with_content(mut self, content: Element, indented: bool) -> Self {
        self.content = Some(content);
        self.content_indented = indented;
        self
    }

    /// Renders the detail row with the existing list-item surface.
    pub fn view(self, config: &UiConfig) -> Element {
        let tokens = config.tokens();
        let title = Element::text(self.title)
            .with_role(Role::Heading)
            .font_size(tokens.font_size_md())
            .foreground_token(ColorToken::Text);
        let description = self.description.map(|text| {
            Element::text(text)
                .font_size(tokens.font_size_sm())
                .foreground_token(ColorToken::TextSecondary)
        });
        let (indented, full_width) = if self.content_indented {
            (self.content, None)
        } else {
            (None, self.content)
        };
        let header =
            Element::column([title].into_iter().chain(description).chain(indented)).gap(2.0);
        let header = if let Some(mut leading) = self.leading {
            leading.style.flex_shrink = 0.0;
            Element::row([leading, header]).gap(tokens.spacing(1.0, config.density()))
        } else {
            header
        };
        item_surface([header].into_iter().chain(full_width), config).theme(config.theme())
    }
}

fn item_surface(children: impl IntoIterator<Item = Element>, config: &UiConfig) -> Element {
    Element::column(children)
        .padding(config.tokens().spacing(0.75, config.density()))
        .gap(2.0)
        .radius(config.tokens().radius_sm())
        .background_token(ColorToken::Surface)
}

/// Renders a horizontal key-value summary row (`KeyValue`).
pub fn key_value(key: impl Into<String>, value: impl Into<String>, config: &UiConfig) -> Element {
    Element::row([
        Element::text(key.into())
            .font_size(config.tokens().font_size_sm())
            .foreground_token(ColorToken::OnDisabled),
        Element::text(value.into())
            .font_size(config.tokens().font_size_sm())
            .foreground_token(ColorToken::Text),
    ])
    .gap(config.tokens().spacing(1.0, config.density()))
    .padding(4.0)
}
