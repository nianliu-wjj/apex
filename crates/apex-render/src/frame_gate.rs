use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

pub(crate) const MAX_IN_FLIGHT: u32 = 2;

#[derive(Default)]
pub(crate) struct FrameGate {
    in_flight: Arc<AtomicU32>,
    submitted: AtomicU64,
    completed: Arc<AtomicU64>,
}

impl FrameGate {
    pub(crate) fn ready(&self, reconfigure: bool) -> bool {
        let pending = self.in_flight.load(Ordering::Acquire);
        if reconfigure {
            pending == 0
        } else {
            pending < MAX_IN_FLIGHT
        }
    }

    /// Highest monotonic frame sequence confirmed finished by the GPU queue.
    pub(crate) fn completed_frame(&self) -> u64 {
        self.completed.load(Ordering::Acquire)
    }

    /// Allocates the next monotonic frame sequence number for a new submission.
    pub(crate) fn next_frame_seq(&self) -> u64 {
        self.submitted.fetch_add(1, Ordering::AcqRel) + 1
    }

    #[cfg(test)]
    pub(crate) fn fence(&self) -> impl FnOnce() + Send + 'static {
        self.fence_for(self.next_frame_seq())
    }

    pub(crate) fn fence_for(&self, frame_seq: u64) -> impl FnOnce() + Send + 'static {
        let count = Arc::clone(&self.in_flight);
        let completed = Arc::clone(&self.completed);
        count.fetch_add(1, Ordering::AcqRel);
        move || {
            completed.fetch_max(frame_seq, Ordering::AcqRel);
            count.fetch_sub(1, Ordering::AcqRel);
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
