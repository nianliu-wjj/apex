/// Cumulative counters for one desktop or headless window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStats {
    frames: u64,
    gpu_submissions: u64,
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

    pub(crate) fn record(&mut self, gpu: bool) {
        self.frames = self.frames.saturating_add(1);
        self.gpu_submissions = self.gpu_submissions.saturating_add(u64::from(gpu));
    }
}
