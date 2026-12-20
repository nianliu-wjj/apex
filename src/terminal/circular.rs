//! Fixed-capacity O(1) circular ring buffer used for bounded terminal scrollback.

/// Bounded ring buffer that overwrites the oldest entry in O(1) once capacity is reached.
#[derive(Debug, Clone)]
pub struct CircularList<T> {
    items: Vec<Option<T>>,
    capacity: usize,
    start: usize,
    len: usize,
}

impl<T> CircularList<T> {
    /// Creates a ring buffer with at most `capacity` slots (`0` disables retention).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let mut items = Vec::with_capacity(capacity);
        items.resize_with(capacity, || None);
        Self {
            items,
            capacity,
            start: 0,
            len: 0,
        }
    }

    /// Maximum number of retained elements.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Current number of stored elements.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the ring buffer is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Appends `value` to the back, evicting the oldest element when full.
    pub fn push(&mut self, value: T) -> Option<T> {
        if self.capacity == 0 {
            return Some(value);
        }
        if self.len < self.capacity {
            let slot = (self.start + self.len) % self.capacity;
            self.items[slot] = Some(value);
            self.len += 1;
            None
        } else {
            let slot = self.start;
            let evicted = self.items[slot].replace(value);
            self.start = (self.start + 1) % self.capacity;
            evicted
        }
    }

    /// Returns a reference to the `index`-th logical element (`0` is oldest).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len || self.capacity == 0 {
            return None;
        }
        let slot = (self.start + index) % self.capacity;
        self.items[slot].as_ref()
    }

    /// Clears all stored elements while retaining allocated ring slots.
    pub fn clear(&mut self) {
        for slot in &mut self.items {
            *slot = None;
        }
        self.start = 0;
        self.len = 0;
    }
}
