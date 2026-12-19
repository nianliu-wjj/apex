//! Reactive [`Store`] facade built directly on `apex-reactive::Signal` (no second reactive graph).

use std::any::Any;
use std::collections::BTreeMap;
use std::rc::Rc;

use apex::reactive::{Computed, Reactive, Signal};

/// Plugin hook notified whenever a [`Store`] commits a mutation.
pub trait StorePlugin {
    /// Unique plugin identifier.
    fn id(&self) -> &str;
    /// Invoked after a store mutation completes with the store name and mutation label.
    fn on_mutation(&self, store_name: &str, action: &str);
}

/// Typed reactive application store wrapping an `apex-reactive::Signal<S>` with batch mutations,
/// derived selectors, and plugin hooks.
pub struct Store<S: Clone + PartialEq + 'static> {
    name: String,
    graph: Reactive,
    state: Signal<S>,
    plugins: Vec<Rc<dyn StorePlugin>>,
}

impl<S: Clone + PartialEq + 'static> Store<S> {
    /// Creates a store backed by `graph`.
    #[must_use]
    pub fn new(graph: Reactive, name: impl Into<String>, initial: S) -> Self {
        let state = graph.signal(initial);
        Self {
            name: name.into(),
            graph,
            state,
            plugins: Vec::new(),
        }
    }

    /// Registers a [`StorePlugin`] notified on every mutation.
    pub fn add_plugin(&mut self, plugin: Rc<dyn StorePlugin>) {
        self.plugins.push(plugin);
    }

    /// Store identifier name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Reads the current state snapshot, tracking reactive dependencies when inside an effect/computed.
    #[must_use]
    pub fn get(&self) -> S {
        self.state.get()
    }

    /// Mutates the store inside a reactive batch and notifies registered plugins.
    pub fn mutate(&self, action: &str, f: impl FnOnce(&mut S)) {
        self.graph.batch(|| {
            self.state.update(f);
        });
        for plugin in &self.plugins {
            plugin.on_mutation(&self.name, action);
        }
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.app.store",
            store = self.name.as_str(),
            action = action,
            "store mutated"
        );
    }

    /// Builds a derived reactive selector (`Computed<R>`) that only recomputes on relevant changes.
    #[must_use]
    pub fn select<R: Clone + PartialEq + 'static>(
        &self,
        projector: impl Fn(&S) -> R + 'static,
    ) -> Computed<R> {
        let sig = self.state.clone();
        self.graph.computed(move || {
            let snapshot = sig.get();
            projector(&snapshot)
        })
    }
}

/// Central registry allowing feature modules to register and resolve named stores.
#[derive(Default)]
pub struct StoreRegistry {
    stores: BTreeMap<String, Rc<dyn Any>>,
}

impl StoreRegistry {
    /// Creates an empty store registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a shared store handle under its name.
    pub fn register<S: Clone + PartialEq + 'static>(&mut self, store: Rc<Store<S>>) {
        self.stores.insert(store.name().to_owned(), store);
    }

    /// Resolves a registered store by name and expected state type `S`.
    #[must_use]
    pub fn get<S: Clone + PartialEq + 'static>(&self, name: &str) -> Option<Rc<Store<S>>> {
        let entry = self.stores.get(name)?;
        Rc::clone(entry).downcast::<Store<S>>().ok()
    }
}
