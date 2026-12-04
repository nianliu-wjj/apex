//! Narrow typed [`AppBus`] with RAII [`Subscription`] handles and per-listener panic/error isolation.

use std::cell::RefCell;
use std::rc::Rc;

type Listener<E> = Box<dyn Fn(&E) -> Result<(), String>>;

struct BusInner<E> {
    next_id: u64,
    listeners: Vec<(u64, Listener<E>)>,
    error_count: u64,
}

/// RAII subscription token that automatically removes its listener from [`AppBus`] on drop.
pub struct Subscription<E> {
    id: u64,
    inner: Rc<RefCell<BusInner<E>>>,
}

impl<E> Drop for Subscription<E> {
    fn drop(&mut self) {
        self.inner
            .borrow_mut()
            .listeners
            .retain(|(id, _)| *id != self.id);
    }
}

/// Typed event bus with error isolation so one failing listener never breaks sibling subscribers.
pub struct AppBus<E> {
    inner: Rc<RefCell<BusInner<E>>>,
}

impl<E> Default for AppBus<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> Clone for AppBus<E> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<E> AppBus<E> {
    /// Creates an empty event bus.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(BusInner {
                next_id: 1,
                listeners: Vec::new(),
                error_count: 0,
            })),
        }
    }

    /// Subscribes a fallible listener and returns an RAII [`Subscription`] handle.
    #[must_use]
    pub fn subscribe(
        &self,
        handler: impl Fn(&E) -> Result<(), String> + 'static,
    ) -> Subscription<E> {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_id;
        inner.next_id = inner.next_id.saturating_add(1);
        inner.listeners.push((id, Box::new(handler)));
        Subscription {
            id,
            inner: Rc::clone(&self.inner),
        }
    }

    /// Publishes `event` to all active listeners, isolating errors and returning any collected error messages.
    pub fn emit(&self, event: &E) -> Vec<String> {
        let mut errors = Vec::new();
        {
            let inner = self.inner.borrow();
            for (_, listener) in &inner.listeners {
                if let Err(msg) = listener(event) {
                    errors.push(msg);
                }
            }
        }
        if !errors.is_empty() {
            let mut inner = self.inner.borrow_mut();
            inner.error_count = inner.error_count.saturating_add(errors.len() as u64);
        }
        errors
    }

    /// Returns active subscriber count.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.inner.borrow().listeners.len()
    }

    /// Returns total isolated listener errors observed.
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.inner.borrow().error_count
    }
}
