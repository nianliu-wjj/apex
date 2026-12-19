//! Optional declarative authoring layer (GAP-ANALYSIS-V2 §18.1): dependency [`Property`]
//! definitions, [`Binding`] (`Constant` / `OneWay` / `TwoWay` / `Computed`) backed by
//! `apex-reactive`'s [`ValueStore`] priority cascade, hierarchical [`ResourceDictionary`]
//! lookup, and [`ControlTemplate`] / [`ContentPresenter`] composition compiling down to
//! standard [`Element`] trees.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use apex::core::Color;
use apex::reactive::{
    Computed, Owner, Reactive, ReactiveError, Signal, TwoWayHandle, ValueEntryId, ValuePriority,
    ValueStore, link_two_way,
};

use crate::components::{Element, Role};

/// Stable key identifying a named dependency property.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PropertyKey(Rc<str>);

impl PropertyKey {
    /// Creates a dependency property key from a static or owned name.
    #[must_use]
    pub fn new(name: impl Into<Rc<str>>) -> Self {
        Self(name.into())
    }

    /// Property name string.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }
}

/// Typed dependency property descriptor specifying default value and inheritance behavior.
#[derive(Debug, Clone)]
pub struct Property<T: Clone> {
    key: PropertyKey,
    default: T,
    inherits: bool,
}

impl<T: Clone> Property<T> {
    /// Defines a new dependency property with `name` and fallback `default`.
    #[must_use]
    pub fn new(name: impl Into<Rc<str>>, default: T) -> Self {
        Self {
            key: PropertyKey::new(name),
            default,
            inherits: false,
        }
    }

    /// Marks whether descendant elements inherit this property when unset locally.
    #[must_use]
    pub const fn inherits(mut self, inherits: bool) -> Self {
        self.inherits = inherits;
        self
    }

    /// Property key.
    #[must_use]
    pub const fn key(&self) -> &PropertyKey {
        &self.key
    }

    /// Fallback default value.
    #[must_use]
    pub fn default_value(&self) -> T {
        self.default.clone()
    }

    /// Whether the property inherits from parent scopes.
    #[must_use]
    pub const fn is_inheritable(&self) -> bool {
        self.inherits
    }
}

/// Declarative data binding linking a control property to a constant or reactive source.
#[derive(Clone)]
pub enum Binding<T: Clone + PartialEq + 'static> {
    /// Static immutable value.
    Constant(T),
    /// One-way reactive read from a [`Signal`].
    OneWay(Signal<T>),
    /// Bidirectional reactive binding to a [`Signal`].
    TwoWay(Signal<T>),
    /// One-way reactive read from a derived [`Computed`].
    Derived(Computed<T>),
}

impl<T: Clone + PartialEq + 'static> Binding<T> {
    /// Reads the current bound value (tracking dependencies inside reactive effects/computeds).
    ///
    /// # Errors
    /// Propagates [`ReactiveError`] if a [`Binding::Derived`] computed cycle is encountered.
    pub fn try_read(&self) -> Result<T, ReactiveError> {
        match self {
            Self::Constant(v) => Ok(v.clone()),
            Self::OneWay(sig) | Self::TwoWay(sig) => Ok(sig.get()),
            Self::Derived(comp) => comp.get(),
        }
    }

    /// Reads the current bound value, returning `fallback` if a derived computed fails.
    #[must_use]
    pub fn read_or(&self, fallback: T) -> T {
        self.try_read().unwrap_or(fallback)
    }

    /// Reads the current bound value, falling back to `T::default()` on computed error.
    #[must_use]
    pub fn read(&self) -> T
    where
        T: Default,
    {
        self.try_read().unwrap_or_default()
    }

    /// Writes `value` back to the source when this binding is [`Binding::TwoWay`].
    /// Returns `true` if the write was accepted, `false` for read-only bindings.
    pub fn write(&self, value: T) -> bool {
        match self {
            Self::TwoWay(sig) => {
                sig.set(value);
                true
            }
            Self::Constant(_) | Self::OneWay(_) | Self::Derived(_) => false,
        }
    }

    /// Returns whether this binding supports two-way writes back to its source signal.
    #[must_use]
    pub const fn is_two_way(&self) -> bool {
        matches!(self, Self::TwoWay(_))
    }

    /// Connects a [`Binding::TwoWay`] source bidirectionally with `target_signal` inside `owner`.
    #[must_use]
    pub fn bind_two_way(
        &self,
        graph: &Reactive,
        owner: &Owner,
        target_signal: Signal<T>,
    ) -> Option<TwoWayHandle> {
        if let Self::TwoWay(source) = self {
            Some(link_two_way(graph, owner, source.clone(), target_signal))
        } else {
            None
        }
    }
}

/// Lightweight dependency property container tracking explicit overrides cleanly alongside inheritance.
#[derive(Debug, Clone)]
pub struct PropertySlot<T: Clone> {
    property: Property<T>,
    store: ValueStore<T>,
    inherited: Option<T>,
    entry_priorities: HashMap<ValueEntryId, ValuePriority>,
}

impl<T: Clone> PropertySlot<T> {
    /// Creates a dependency property slot with `property` metadata and default value.
    #[must_use]
    pub fn new(property: Property<T>) -> Self {
        let default = property.default_value();
        Self {
            property,
            store: ValueStore::new(default),
            inherited: None,
            entry_priorities: HashMap::new(),
        }
    }

    /// Sets the ancestor-inherited value (applied only if `property.is_inheritable()` and no explicit tier exists).
    pub fn set_inherited(&mut self, value: Option<T>) {
        if self.property.is_inheritable() {
            self.inherited = value;
        }
    }

    /// Inserts a layered value at `priority` (Local, Animation, Style, Binding, Theme).
    pub fn set_at(&mut self, priority: ValuePriority, value: T, frame_id: u64) -> ValueEntryId {
        let id = self.store.set(priority, value, frame_id);
        self.entry_priorities.insert(id, priority);
        id
    }

    /// Removes an entry previously returned by [`Self::set_at`].
    pub fn remove_entry(&mut self, id: ValueEntryId) -> bool {
        if self.store.remove(id) {
            self.entry_priorities.remove(&id);
            true
        } else {
            false
        }
    }

    /// Clears all entries stored at `priority` (e.g., removing `ValuePriority::Animation` once settled).
    pub fn clear_priority(&mut self, priority: ValuePriority) {
        self.store.clear_priority(priority);
        self.entry_priorities.retain(|_, p| *p != priority);
    }

    /// Resolves the effective value respecting `Animation > Local > Binding > Style > Theme > Inherited > Default`.
    #[must_use]
    pub fn effective(&self) -> T {
        if !self.entry_priorities.is_empty() {
            self.store.effective().clone()
        } else if let Some(inherited) = &self.inherited {
            inherited.clone()
        } else {
            self.property.default_value()
        }
    }

    /// Underlying property descriptor.
    #[must_use]
    pub const fn property(&self) -> &Property<T> {
        &self.property
    }
}

/// Key indexing entries in a [`ResourceDictionary`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceKey(Rc<str>);

impl ResourceKey {
    /// Creates a resource lookup key.
    #[must_use]
    pub fn new(name: impl Into<Rc<str>>) -> Self {
        Self(name.into())
    }

    /// Key string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Typed resource value stored inside a [`ResourceDictionary`].
#[derive(Clone)]
pub enum ResourceValue {
    /// Solid sRGB color token.
    Color(Color),
    /// Dimension / spacing / radius scalar.
    Scalar(f32),
    /// String resource (font family, label, asset path).
    Text(Rc<str>),
    /// Boolean flag.
    Bool(bool),
    /// Elevation tier index (`0..=4`).
    Elevation(usize),
    /// Arbitrary shared application resource.
    Custom(Rc<dyn Any>),
}

/// Hierarchical `O(1)` resource dictionary supporting parent scope chaining and dictionary merging.
#[derive(Clone, Default)]
pub struct ResourceDictionary {
    entries: HashMap<ResourceKey, ResourceValue>,
    parent: Option<Rc<ResourceDictionary>>,
}

impl ResourceDictionary {
    /// Creates an empty root resource dictionary.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a child dictionary that falls back to `parent` on lookup miss.
    #[must_use]
    pub fn with_parent(parent: Rc<Self>) -> Self {
        Self {
            entries: HashMap::new(),
            parent: Some(parent),
        }
    }

    /// Inserts or replaces a named resource entry.
    pub fn insert(&mut self, key: impl Into<Rc<str>>, value: ResourceValue) {
        self.entries.insert(ResourceKey::new(key), value);
    }

    /// Looks up `key` in `O(1)` locally, walking parent dictionaries if absent.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ResourceValue> {
        if let Some(val) = self.entries.get(&ResourceKey::new(key)) {
            return Some(val);
        }
        let mut cursor = self.parent.as_deref();
        while let Some(dict) = cursor {
            if let Some(val) = dict.entries.get(&ResourceKey::new(key)) {
                return Some(val);
            }
            cursor = dict.parent.as_deref();
        }
        None
    }

    /// Resolves a color resource if present and typed as [`ResourceValue::Color`].
    #[must_use]
    pub fn color(&self, key: &str) -> Option<Color> {
        match self.get(key) {
            Some(ResourceValue::Color(c)) => Some(*c),
            _ => None,
        }
    }

    /// Resolves a scalar resource if present and typed as [`ResourceValue::Scalar`].
    #[must_use]
    pub fn scalar(&self, key: &str) -> Option<f32> {
        match self.get(key) {
            Some(ResourceValue::Scalar(v)) => Some(*v),
            _ => None,
        }
    }

    /// Resolves a text resource if present and typed as [`ResourceValue::Text`].
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(ResourceValue::Text(s)) => Some(s),
            _ => None,
        }
    }

    /// Merges all local entries from `other` into `self` (overwriting matching keys).
    pub fn merge_from(&mut self, other: &Self) {
        for (k, v) in &other.entries {
            self.entries.insert(k.clone(), v.clone());
        }
    }

    /// Number of entries defined directly on this dictionary level.
    #[must_use]
    pub fn local_len(&self) -> usize {
        self.entries.len()
    }
}

/// Named structural part contract declared by a [`ControlTemplate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplatePart {
    name: Rc<str>,
    role: Role,
    required: bool,
}

impl TemplatePart {
    /// Declares a named template part (e.g. `"PART_ContentHost"`).
    #[must_use]
    pub fn new(name: impl Into<Rc<str>>, role: Role, required: bool) -> Self {
        Self {
            name: name.into(),
            role,
            required,
        }
    }

    /// Part name identifier.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Expected semantic role of the template part.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Whether instantiating the control requires this part to exist.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.required
    }
}

/// Content insertion marker resolved by [`ControlTemplate::instantiate`].
pub struct ContentPresenter {
    content: Element,
    padding: f32,
}

impl ContentPresenter {
    /// Wraps `content` to be injected at the template's presenter slot.
    #[must_use]
    pub const fn new(content: Element) -> Self {
        Self {
            content,
            padding: 0.0,
        }
    }

    /// Optional inner padding applied around the presented content.
    #[must_use]
    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = if padding.is_finite() && padding >= 0.0 {
            padding
        } else {
            0.0
        };
        self
    }

    /// Compiles the presenter into a concrete [`Element`].
    pub fn into_element(self) -> Element {
        if self.padding > 0.0 {
            Element::column([self.content]).padding(self.padding)
        } else {
            self.content
        }
    }
}

type TemplateBuilder = Rc<dyn Fn(&ResourceDictionary, ContentPresenter) -> Element>;

/// Reusable declarative control template compiling down to the same retained [`Element`] tree
/// as the functional DSL.
#[derive(Clone)]
pub struct ControlTemplate {
    id: Rc<str>,
    parts: Vec<TemplatePart>,
    build: TemplateBuilder,
}

impl ControlTemplate {
    /// Creates a reusable control template with declared `parts` and an element builder.
    #[must_use]
    pub fn new(
        id: impl Into<Rc<str>>,
        parts: Vec<TemplatePart>,
        build: impl Fn(&ResourceDictionary, ContentPresenter) -> Element + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            parts,
            build: Rc::new(build),
        }
    }

    /// Template identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Declared structural template parts.
    #[must_use]
    pub fn parts(&self) -> &[TemplatePart] {
        &self.parts
    }

    /// Instantiates this template around `content`, resolving visual tokens from `resources`.
    pub fn instantiate(&self, content: Element, resources: &ResourceDictionary) -> Element {
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.components.authoring",
            template_id = self.id.as_ref(),
            parts = self.parts.len(),
            "instantiating control template"
        );
        (self.build)(resources, ContentPresenter::new(content))
    }
}

impl Element {
    /// Applies a [`ControlTemplate`] around `self` using `resources`, producing an identical
    /// retained [`Element`] tree to hand-authored functional composition.
    pub fn with_template(self, template: &ControlTemplate, resources: &ResourceDictionary) -> Self {
        template.instantiate(self, resources)
    }

    /// Binds a text/button element's label from a declarative [`Binding<String>`].
    pub fn bind_text(binding: &Binding<String>) -> Self {
        Self::text(binding.read())
    }
}
