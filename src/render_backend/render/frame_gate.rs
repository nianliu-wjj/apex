use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// 应用层允许同时在途的提交数。
///
/// 该值与交换链深度是两套独立队列：DXGI 侧由 `desired_maximum_frame_latency` 决定缓冲数，
/// 这里是渲染线程**还没有把 fence 回调执行完**的帧数。若应用层比交换链更窄，它就会在
/// 交换链还有空槽时提前返回 `Retry`，把本可平滑提交的帧推到下一个刷新周期。
/// 因此上限取 3，与三缓冲级交换链（`frame_latency >= 2`）配合时不再成为新的瓶颈；
/// 双缓冲下真正的约束仍来自交换链本身，而不是这里。
pub(crate) const MAX_IN_FLIGHT: u32 = 3;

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
        assert!(gate.ready(false));
        let third = gate.fence();
        // 三个在途提交后触发背压。
        assert!(!gate.ready(false));
        first();
        assert!(gate.ready(false));
        assert!(!gate.ready(true));
        second();
        assert!(gate.ready(false));
        third();
        assert!(gate.ready(true));
    }
}
