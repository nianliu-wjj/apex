use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::{Rc, Weak};

use apex::core::NodeId;
use apex::reactive::{Computed, Owner, Reactive, Signal};

use crate::components::{Element, UiError};

/// Diagnostic record passed to an [`Element::error_boundary`] fallback when a child component
/// returns an error or panics during rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentFailure {
    message: String,
    is_panic: bool,
}

impl ComponentFailure {
    /// Human-readable error or panic message captured by the error boundary.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns `true` if this failure originated from a Rust panic caught via `catch_unwind`.
    #[must_use]
    pub const fn is_panic(&self) -> bool {
        self.is_panic
    }
}

fn extract_panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(msg) = payload.downcast_ref::<&str>() {
        (*msg).to_owned()
    } else if let Some(msg) = payload.downcast_ref::<String>() {
        msg.clone()
    } else {
        String::from("component panicked without a string message")
    }
}

/// Converts a component's return value into a description or a typed render error.
pub trait IntoView {
    /// Converts the return value.
    /// # Errors
    /// Returns a component render failure, if present.
    fn into_view(self) -> Result<Element, UiError>;
}

impl IntoView for Element {
    fn into_view(self) -> Result<Self, UiError> {
        Ok(self)
    }
}

impl IntoView for Result<Element, UiError> {
    fn into_view(self) -> Self {
        self
    }
}

/// Context for one render of a mounted component instance. Call hooks in the same
/// order and with the same types on each render; put conditional state in a child.
pub struct Cx<'a> {
    scope: &'a Scope,
    cursor: &'a Cell<usize>,
    lifecycle: &'a RefCell<Lifecycle>,
}

impl Cx<'_> {
    /// Retains a signal initialized only on the first render of this slot.
    /// # Errors
    /// Returns [`UiError::HookOrder`] if the hook kind, type or order changed.
    pub fn use_signal<T: 'static>(&mut self, initial: T) -> Result<Signal<T>, UiError> {
        self.hook(|graph| graph.signal(initial))
    }

    /// Retains a computed value. The initializer captures stable signal handles, not changing props.
    /// # Errors
    /// Returns [`UiError::HookOrder`] if the hook kind, type or order changed.
    pub fn use_computed<T: 'static>(
        &mut self,
        read: impl Fn() -> T + 'static,
    ) -> Result<Computed<T>, UiError> {
        self.hook(|graph| graph.computed(read))
    }

    /// Runs a callback after the initial successful build, before projection to the scene.
    pub fn on_mount(&mut self, callback: impl FnOnce() + 'static) {
        if !self.scope.built.get() {
            self.lifecycle.borrow_mut().ready.push(Box::new(callback));
        }
    }

    /// Runs a callback after a subsequent successful build, before projection to the scene.
    pub fn on_update(&mut self, callback: impl FnOnce() + 'static) {
        if self.scope.built.get() {
            self.lifecycle.borrow_mut().ready.push(Box::new(callback));
        }
    }

    /// Registers cleanup on initial build. Descendant owners clean up first.
    pub fn on_unmount(&mut self, callback: impl FnOnce() + 'static) {
        if !self.scope.built.get() {
            self.lifecycle.borrow_mut().cleanup.push(Box::new(callback));
        }
    }

    /// Provides a typed context value to this render and descendant components.
    pub fn provide<T: 'static>(&mut self, value: T) {
        self.scope
            .values
            .borrow_mut()
            .insert(TypeId::of::<T>(), Rc::new(value));
    }

    /// Reads the nearest value of this type, including a local provider if present.
    /// Provide a [`Signal<T>`] when consumers should track independent changes.
    #[must_use]
    pub fn inject<T: 'static>(&self) -> Option<Rc<T>> {
        self.scope.lookup()
    }

    fn hook<T: Clone + 'static>(
        &mut self,
        initialize: impl FnOnce(&Reactive) -> T,
    ) -> Result<T, UiError> {
        let index = self.cursor.get();
        self.cursor.set(index + 1);
        let mut hooks = self.scope.hooks.borrow_mut();
        if let Some(value) = hooks.get(index) {
            return value
                .downcast_ref::<T>()
                .cloned()
                .ok_or(UiError::HookOrder(index));
        }
        if self.scope.built.get() {
            return Err(UiError::HookOrder(index));
        }
        let value = initialize(&self.scope.graph);
        hooks.push(Box::new(value.clone()));
        Ok(value)
    }
}

#[derive(Default)]
struct Lifecycle {
    ready: Vec<Box<dyn FnOnce()>>,
    cleanup: Vec<Box<dyn FnOnce()>>,
}

type Render = dyn Fn(Cx<'_>) -> Result<Element, UiError>;

#[derive(Clone)]
pub(crate) struct Build {
    pub(crate) kind: TypeId,
    render: Rc<Render>,
}

impl Build {
    pub(crate) fn new<F, V>(view: F) -> Self
    where
        F: Fn(Cx<'_>) -> V + 'static,
        V: IntoView,
    {
        Self {
            kind: TypeId::of::<F>(),
            render: Rc::new(move |cx| view(cx).into_view()),
        }
    }

    /// Wraps a component render function inside a panic & error isolation boundary.
    pub(crate) fn error_boundary<F, V, B>(view: F, fallback: B) -> Self
    where
        F: Fn(Cx<'_>) -> V + 'static,
        V: IntoView,
        B: Fn(&ComponentFailure) -> Element + 'static,
    {
        Self {
            kind: TypeId::of::<(F, B)>(),
            render: Rc::new(move |cx| {
                // 使用 catch_unwind 隔离组件渲染期 panic，同时捕获常规 UiError，防止拖垮整窗。
                match catch_unwind(AssertUnwindSafe(|| view(cx).into_view())) {
                    Ok(Ok(element)) => Ok(element),
                    Ok(Err(error)) => {
                        let failure = ComponentFailure {
                            message: error.to_string(),
                            is_panic: false,
                        };
                        #[cfg(feature = "logging")]
                        apex::log::error!(
                            target: "apex.components",
                            error = %failure.message,
                            "error boundary caught component render error"
                        );
                        Ok(fallback(&failure))
                    }
                    Err(payload) => {
                        let failure = ComponentFailure {
                            message: extract_panic_message(payload),
                            is_panic: true,
                        };
                        #[cfg(feature = "logging")]
                        apex::log::error!(
                            target: "apex.components",
                            panic = %failure.message,
                            "error boundary isolated component panic"
                        );
                        Ok(fallback(&failure))
                    }
                }
            }),
        }
    }
}

impl PartialEq for Build {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.render, &other.render)
    }
}

type Queued = (u64, Result<Element, UiError>);
pub(crate) type Updates = Rc<RefCell<BTreeMap<(usize, NodeId), Queued>>>;

pub(crate) struct Scope {
    view: Signal<Build>,
    pub(crate) version: Cell<u64>,
    pub(crate) kind: TypeId,
    owner: Rc<Owner>,
    parent: Weak<Self>,
    graph: Reactive,
    built: Cell<bool>,
    hooks: RefCell<Vec<Box<dyn Any>>>,
    values: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
}

impl Scope {
    pub(crate) fn mount(
        graph: &Reactive,
        owner: Rc<Owner>,
        parent: Weak<Self>,
        build: Build,
        updates: &Updates,
        position: (usize, NodeId),
    ) -> Rc<Self> {
        let kind = build.kind;
        let view = graph.signal(build);
        let scope = Rc::new(Self {
            view,
            version: Cell::new(0),
            kind,
            owner,
            parent,
            graph: graph.clone(),
            built: Cell::new(false),
            hooks: RefCell::default(),
            values: RefCell::default(),
        });
        let queued = Rc::downgrade(updates);
        graph.effect(&scope.owner, {
            let scope = Rc::downgrade(&scope);
            move || {
                if let (Some(scope), Some(queued)) = (scope.upgrade(), queued.upgrade()) {
                    let version = scope.version.get();
                    let description = scope.build();
                    let previous = queued.borrow_mut().insert(position, (version, description));
                    drop(previous);
                }
            }
        });
        scope
    }

    pub(crate) fn replace(&self, build: Build) {
        self.version.set(self.version.get().wrapping_add(1));
        self.view.set(build);
    }

    fn build(&self) -> Result<Element, UiError> {
        self.values.take();
        let cursor = Cell::new(0);
        let lifecycle = RefCell::default();
        let view = (self.view.get().render)(Cx {
            scope: self,
            cursor: &cursor,
            lifecycle: &lifecycle,
        })?;
        if self.hooks.borrow().len() != cursor.get() {
            return Err(UiError::HookOrder(cursor.get()));
        }
        self.built.set(true);
        let lifecycle = lifecycle.into_inner();
        for cleanup in lifecycle.cleanup {
            self.owner.on_cleanup(cleanup);
        }
        for ready in lifecycle.ready {
            ready();
        }
        Ok(view)
    }

    fn lookup<T: 'static>(&self) -> Option<Rc<T>> {
        self.values
            .borrow()
            .get(&TypeId::of::<T>())
            .cloned()
            .and_then(|value| value.downcast().ok())
            .or_else(|| self.parent.upgrade()?.lookup())
    }
}
