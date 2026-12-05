use std::time::Duration;

use apex_render::GpuFrame;

/// Cumulative counters for one desktop or headless window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStats {
    frames: u64,
    gpu_submissions: u64,
    last_gpu_frame: Option<GpuFrame>,
    last_frame_time: Duration,
    last_render_time: Duration,
}

impl FrameStats {
    /// Frames successfully presented or rendered offscreen.
    #[must_use]
    pub const fn frames(self) -> u64 {
        self.frames
    }

    /// Commands submitted to the GPU, excluding all software frames.
    #[must_use]
    pub const fn gpu_submissions(self) -> u64 {
        self.gpu_submissions
    }

    /// GPU measurements from the latest frame, or `None` for software.
    #[must_use]
    pub const fn last_gpu_frame(self) -> Option<GpuFrame> {
        self.last_gpu_frame
    }

    /// Elapsed UI-thread time from redraw entry through presentation. Includes work in
    /// the scheduled frame callback, but not earlier input handling or idle time.
    /// For headless rendering this is the draw time.
    #[must_use]
    pub const fn last_frame_time(self) -> Duration {
        self.last_frame_time
    }

    /// UI-thread elapsed time of the last successful draw, including acquire and present.
    /// Does not include input dispatch or idle time between redraws.
    #[must_use]
    pub const fn last_render_time(self) -> Duration {
        self.last_render_time
    }

    pub(crate) fn record(
        &mut self,
        gpu: Option<GpuFrame>,
        frame_time: Duration,
        render_time: Duration,
    ) {
        debug_assert!(render_time <= frame_time);
        self.last_frame_time = frame_time;
        self.last_render_time = render_time;
        self.last_gpu_frame = gpu;
        self.frames = self.frames.saturating_add(1);
        self.gpu_submissions = self
            .gpu_submissions
            .saturating_add(u64::from(gpu.is_some()));
    }
}
