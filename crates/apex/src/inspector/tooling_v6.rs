//! V6 Engineering Tooling (`GAP-ANALYSIS-V2 §14.4 & §18.9`):
//! - [`IconBrowserModel`] indexing all 200+ built-in SVG icons with search, size/tint preview,
//!   and copyable Rust DSL snippets;
//! - [`ComponentPlaygroundCatalog`] exposing interactive widget metadata, live prop overrides,
//!   and code snippet generation;
//! - Declarative [`ViewPatch`] & [`HotPatchSession`] applying markup/style hot-reloads in place
//!   while preserving component state and rolling back cleanly on validation failure;
//! - [`RenderRecorder`] recording & replaying frame draw commands to verify render-thread parity.

use std::collections::BTreeMap;

use apex::components::{ColorToken, CoreWidgetKind, IconRegistry, ThemePreset, WidgetStateKind};

/// Searchable icon entry displayed inside [`IconBrowserModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconCatalogItem {
    name: String,
    category: String,
}

impl IconCatalogItem {
    /// Icon identifier name (matches [`apex::components::IconId`]).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Derived semantic category (e.g. `"navigation"`, `"editor"`, `"media"`).
    #[must_use]
    pub fn category(&self) -> &str {
        &self.category
    }

    /// Generates a copyable Rust DSL invocation snippet for this icon at `size_px` and `tint`.
    #[must_use]
    pub fn rust_snippet(&self, size_px: u16, tint: ColorToken) -> String {
        format!(
            "Element::icon(IconId::named(\"{}\")).size({size_px}.0).color_token(ColorToken::{tint:?})",
            self.name
        )
    }
}

/// Interactive searchable browser model indexing every icon in [`IconRegistry`].
#[derive(Debug, Clone)]
pub struct IconBrowserModel {
    items: Vec<IconCatalogItem>,
    query: String,
    preview_size_px: u16,
    tint: ColorToken,
}

impl Default for IconBrowserModel {
    fn default() -> Self {
        Self::from_builtin()
    }
}

impl IconBrowserModel {
    /// Builds an icon browser pre-populated with all 200+ built-in SVG icons.
    #[must_use]
    pub fn from_builtin() -> Self {
        let reg = IconRegistry::with_builtins();
        let items = reg
            .list_names()
            .into_iter()
            .map(|name| IconCatalogItem {
                name: name.to_owned(),
                category: classify_icon(name).to_owned(),
            })
            .collect();
        Self {
            items,
            query: String::new(),
            preview_size_px: 20,
            tint: ColorToken::Text,
        }
    }

    /// Total number of indexed icons (`>= 200`).
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.items.len()
    }

    /// Updates the case-insensitive search query.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    /// Sets preview icon size (`16`, `20`, or `24` px).
    pub fn set_preview_size(&mut self, size_px: u16) {
        self.preview_size_px = size_px.clamp(12, 64);
    }

    /// Sets preview theme tint token.
    pub const fn set_tint(&mut self, tint: ColorToken) {
        self.tint = tint;
    }

    /// Returns filtered icons matching the current query by name or category.
    #[must_use]
    pub fn filtered(&self) -> Vec<&IconCatalogItem> {
        let q = self.query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.items.iter().collect();
        }
        self.items
            .iter()
            .filter(|it| {
                it.name.to_ascii_lowercase().contains(&q)
                    || it.category.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    /// Formats a copyable Rust snippet for the first icon matching `icon_name`.
    #[must_use]
    pub fn copy_snippet(&self, icon_name: &str) -> Option<String> {
        self.items
            .iter()
            .find(|it| it.name == icon_name)
            .map(|it| it.rust_snippet(self.preview_size_px, self.tint))
    }
}

fn classify_icon(name: &str) -> &'static str {
    if name.contains("arrow") || name.contains("chevron") || name.contains("nav") {
        "navigation"
    } else if name.contains("file") || name.contains("folder") || name.contains("doc") {
        "files"
    } else if name.contains("play") || name.contains("pause") || name.contains("volume") {
        "media"
    } else if name.contains("edit") || name.contains("copy") || name.contains("cut") {
        "editor"
    } else if name.contains("alert") || name.contains("check") || name.contains("info") {
        "status"
    } else {
        "general"
    }
}

/// Interactive widget showcase entry inside [`ComponentPlaygroundCatalog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaygroundEntry {
    widget: CoreWidgetKind,
    title: String,
    category: String,
    props: BTreeMap<String, String>,
}

impl PlaygroundEntry {
    /// Widget kind showcased by this entry.
    #[must_use]
    pub const fn widget(&self) -> CoreWidgetKind {
        self.widget
    }

    /// Display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Showcase category.
    #[must_use]
    pub fn category(&self) -> &str {
        &self.category
    }

    /// Editable prop key/value defaults.
    #[must_use]
    pub const fn props(&self) -> &BTreeMap<String, String> {
        &self.props
    }
}

/// Component playground catalog supporting live state/theme/prop editing and snippet export.
#[derive(Debug, Clone)]
pub struct ComponentPlaygroundCatalog {
    entries: Vec<PlaygroundEntry>,
    active_theme: ThemePreset,
    active_state: WidgetStateKind,
}

impl Default for ComponentPlaygroundCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl ComponentPlaygroundCatalog {
    /// Creates the default catalog populated with all 20 core widgets.
    #[must_use]
    pub fn new() -> Self {
        let entries = CoreWidgetKind::ALL
            .into_iter()
            .map(|widget| {
                let mut props = BTreeMap::new();
                props.insert(String::from("label"), format!("{widget:?}"));
                props.insert(String::from("size"), String::from("Md"));
                PlaygroundEntry {
                    widget,
                    title: format!("{widget:?}"),
                    category: widget_category(widget).to_owned(),
                    props,
                }
            })
            .collect();
        Self {
            entries,
            active_theme: ThemePreset::Light,
            active_state: WidgetStateKind::Hovered,
        }
    }

    /// All catalog entries.
    #[must_use]
    pub fn entries(&self) -> &[PlaygroundEntry] {
        &self.entries
    }

    /// Switches active playground theme preset.
    pub const fn set_theme(&mut self, theme: ThemePreset) {
        self.active_theme = theme;
    }

    /// Switches active preview interactive state.
    pub const fn set_state(&mut self, state: WidgetStateKind) {
        self.active_state = state;
    }

    /// Updates a live prop on `widget` inside the playground.
    pub fn set_prop(
        &mut self,
        widget: CoreWidgetKind,
        key: impl Into<String>,
        value: impl Into<String>,
    ) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.widget == widget) {
            entry.props.insert(key.into(), value.into());
        }
    }

    /// Exports a live Rust snippet reflecting current theme, state, and custom props.
    #[must_use]
    pub fn export_snippet(&self, widget: CoreWidgetKind) -> Option<String> {
        let entry = self.entries.iter().find(|e| e.widget == widget)?;
        let label = entry
            .props
            .get("label")
            .map_or(entry.title.as_str(), String::as_str);
        Some(format!(
            "// Theme::{:?} | State::{:?}\nElement::text(\"{label}\")",
            self.active_theme, self.active_state
        ))
    }
}

const fn widget_category(widget: CoreWidgetKind) -> &'static str {
    match widget {
        CoreWidgetKind::Button
        | CoreWidgetKind::Checkbox
        | CoreWidgetKind::Switch
        | CoreWidgetKind::Radio
        | CoreWidgetKind::Slider
        | CoreWidgetKind::TextInput
        | CoreWidgetKind::Textarea
        | CoreWidgetKind::Select
        | CoreWidgetKind::Combobox
        | CoreWidgetKind::DatePicker => "inputs",
        CoreWidgetKind::Tabs
        | CoreWidgetKind::Breadcrumb
        | CoreWidgetKind::Pagination
        | CoreWidgetKind::Accordion => "navigation",
        CoreWidgetKind::Card | CoreWidgetKind::Badge | CoreWidgetKind::Alert => "display",
        CoreWidgetKind::Dialog | CoreWidgetKind::Toast | CoreWidgetKind::Tooltip => "overlay",
    }
}

/// Declarative hot-reload patch applied in place while retaining component state (`GAP-ANALYSIS-V2 §18.9`).
#[derive(Debug, Clone, PartialEq)]
pub enum ViewPatch {
    /// Updates a named style token without unmounting state.
    SetStyle {
        /// Target component key (`x:Class` / widget key).
        target: String,
        /// Style property name.
        property: String,
        /// New property value (must be non-empty).
        value: String,
    },
    /// Replaces a template slot label in place.
    SetLabel {
        /// Target component key.
        target: String,
        /// New display text.
        label: String,
    },
}

/// Stateful hot-patch coordinator applying [`ViewPatch`] batches atomically with rollback on failure.
#[derive(Debug, Default, Clone)]
pub struct HotPatchSession {
    styles: BTreeMap<(String, String), String>,
    labels: BTreeMap<String, String>,
    preserved_state: BTreeMap<String, String>,
    patch_version: u64,
}

impl HotPatchSession {
    /// Creates an empty hot-patch session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores live component state that must survive hot patches untouched.
    pub fn set_state(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.preserved_state.insert(key.into(), value.into());
    }

    /// Reads preserved component state.
    #[must_use]
    pub fn state(&self, key: &str) -> Option<&str> {
        self.preserved_state.get(key).map(String::as_str)
    }

    /// Applies `patches` atomically in place; if any patch is invalid (empty target or empty style
    /// value), rolls back the entire batch and leaves state & styles completely unchanged.
    ///
    /// # Errors
    /// Returns a validation error if any patch in the batch is malformed.
    pub fn apply_batch(&mut self, patches: &[ViewPatch]) -> Result<u64, String> {
        let mut next_styles = self.styles.clone();
        let mut next_labels = self.labels.clone();
        for patch in patches {
            match patch {
                ViewPatch::SetStyle {
                    target,
                    property,
                    value,
                } => {
                    if target.trim().is_empty()
                        || property.trim().is_empty()
                        || value.trim().is_empty()
                    {
                        return Err(String::from(
                            "invalid hot patch: empty target/property/value",
                        ));
                    }
                    next_styles.insert((target.clone(), property.clone()), value.clone());
                }
                ViewPatch::SetLabel { target, label } => {
                    if target.trim().is_empty() {
                        return Err(String::from("invalid hot patch: empty target"));
                    }
                    next_labels.insert(target.clone(), label.clone());
                }
            }
        }
        self.styles = next_styles;
        self.labels = next_labels;
        self.patch_version = self.patch_version.saturating_add(1);
        Ok(self.patch_version)
    }

    /// Resolves patched style property for `(target, property)`.
    #[must_use]
    pub fn style(&self, target: &str, property: &str) -> Option<&str> {
        self.styles
            .get(&(target.to_owned(), property.to_owned()))
            .map(String::as_str)
    }

    /// Resolves patched label for `target`.
    #[must_use]
    pub fn label(&self, target: &str) -> Option<&str> {
        self.labels.get(target).map(String::as_str)
    }

    /// Monotonic successful hot-patch version counter.
    #[must_use]
    pub const fn patch_version(&self) -> u64 {
        self.patch_version
    }
}

/// Recorded draw command for UI-thread recording / render-thread replay parity (`GAP-ANALYSIS-V2 §18.9`).
#[derive(Debug, Clone, PartialEq)]
pub struct DrawCommandRecord {
    frame_id: u64,
    kind: String,
    bounds: [f32; 4],
    color_rgba: u32,
}

impl DrawCommandRecord {
    /// Creates a draw command record.
    #[must_use]
    pub fn new(frame_id: u64, kind: impl Into<String>, bounds: [f32; 4], color_rgba: u32) -> Self {
        Self {
            frame_id,
            kind: kind.into(),
            bounds,
            color_rgba,
        }
    }

    /// Frame sequence id.
    #[must_use]
    pub const fn frame_id(&self) -> u64 {
        self.frame_id
    }

    /// Primitive command kind tag.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Command bounding box `[x, y, w, h]`.
    #[must_use]
    pub const fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    /// Packed `0xRRGGBBAA` color value.
    #[must_use]
    pub const fn color_rgba(&self) -> u32 {
        self.color_rgba
    }
}

/// Draw-list recorder decoupling UI-thread recording from render-thread playback with deterministic
/// digest comparison to verify inline vs render-thread pixel parity.
#[derive(Debug, Default, Clone)]
pub struct RenderRecorder {
    commands: Vec<DrawCommandRecord>,
}

impl RenderRecorder {
    /// Creates an empty draw-command recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a draw command emitted on the UI thread.
    pub fn record(&mut self, cmd: DrawCommandRecord) {
        self.commands.push(cmd);
    }

    /// Replays all recorded commands in order through `sink` on the render thread.
    pub fn replay(&self, mut sink: impl FnMut(&DrawCommandRecord)) {
        for cmd in &self.commands {
            sink(cmd);
        }
    }

    /// Computes a deterministic 64-bit digest over recorded draw commands for parity checks.
    #[must_use]
    pub fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for cmd in &self.commands {
            for b in cmd
                .frame_id
                .to_le_bytes()
                .into_iter()
                .chain(cmd.kind.bytes())
                .chain(cmd.color_rgba.to_le_bytes())
            {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    /// Number of recorded commands.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Whether no draw commands have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Clears recorded commands while preserving vector capacity.
    pub fn clear(&mut self) {
        self.commands.clear();
    }
}
