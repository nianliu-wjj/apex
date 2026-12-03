use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) const MAX_IN_FLIGHT: u32 = 2;

#[derive(Default)]
pub(crate) struct FrameGate(Arc<AtomicU32>);

impl FrameGate {
    pub(crate) fn ready(&self, reconfigure: bool) -> bool {
        let pending = self.0.load(Ordering::Relaxed);
        if reconfigure {
            pending == 0
        } else {
            pending < MAX_IN_FLIGHT
        }
    }

    pub(crate) fn fence(&self) -> impl FnOnce() + Send + 'static {
        let count = Arc::clone(&self.0);
        count.fetch_add(1, Ordering::Relaxed);
        move || {
            count.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FrameGate;

    #[test]
    fn fences_limit_submissions_and_require_idle_before_reconfigure() {
        let gate = FrameGate::default();
        assert!(gate.ready(true));
        let first = gate.fence();
        assert!(gate.ready(false));
        assert!(!gate.ready(true));
        let second = gate.fence();
        assert!(!gate.ready(false));
        first();
        assert!(gate.ready(false));
        assert!(!gate.ready(true));
        second();
        assert!(gate.ready(true));
    }
}
