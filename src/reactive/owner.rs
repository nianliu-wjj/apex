use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// A scope that disposes its effects, child scopes and cleanup callbacks on drop.
#[derive(Default)]
pub struct Owner {
    scope: Rc<Scope>,
    parent: Option<(Weak<Scope>, u64)>,
}

#[derive(Default)]
struct Scope {
    disposed: Cell<bool>,
    children: RefCell<BTreeMap<u64, Weak<Scope>>>,
    next_child: Cell<u64>,
    cleanups: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl Owner {
    /// Creates a child scope that may be disposed independently.
    #[must_use]
    pub fn child(&self) -> Self {
        let mut child = Self::default();
        if self.scope.disposed.get() {
            child.dispose();
            return child;
        }
        let id = self.scope.next_child.get();
        self.scope.next_child.set(id.wrapping_add(1));
        self.scope
            .children
            .borrow_mut()
            .insert(id, Rc::downgrade(&child.scope));
        child.parent = Some((Rc::downgrade(&self.scope), id));
        child
    }

    /// Registers a callback for disposal, or runs it now if the scope is already disposed.
    pub fn on_cleanup(&self, callback: impl FnOnce() + 'static) {
        if self.scope.disposed.get() {
            callback();
        } else {
            self.scope.cleanups.borrow_mut().push(Box::new(callback));
        }
    }

    /// Disposes descendants first, then runs this scope's cleanups in reverse registration order.
    pub fn dispose(&self) {
        if let Some((parent, id)) = &self.parent
            && let Some(parent) = parent.upgrade()
        {
            parent.children.borrow_mut().remove(id);
        }
        self.scope.dispose();
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.dispose();
    }
}

impl Scope {
    fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        for child in self
            .children
            .take()
            .into_values()
            .rev()
            .filter_map(|scope| scope.upgrade())
        {
            child.dispose();
        }
        for cleanup in self.cleanups.take().into_iter().rev() {
            cleanup();
        }
    }
}
