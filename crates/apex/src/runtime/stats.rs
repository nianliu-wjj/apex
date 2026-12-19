use std::time::Duration;

#[cfg(feature = "gpu")]
use apex::render::GpuFrame;

/// CPU time spent synchronizing a view since the previous presentation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, apex_macros::Getter)]
pub struct ViewSyncTiming {
    /// Reactive effects, including root view builders.
    pub(crate) build: Duration,
    /// Reconcile and evaluate updates in retained component scopes.
    pub(crate) reconcile: Duration,
    /// Layout and projected bounds refresh.
    pub(crate) layout: Duration,
    /// Projecting changed visuals into the scene.
    pub(crate) paint: Duration,
}

impl ViewSyncTiming {
    /// Total measured view work, excluding uninstrumented runtime overhead.
    #[must_use]
    pub fn total(self) -> Duration {
        self.build + self.reconcile + self.layout + self.paint
    }
}

/// Cumulative counters for one desktop or headless window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStats {
    frames: u64,
    gpu_submissions: u64,
    #[cfg(feature = "gpu")]
    last_gpu_frame: Option<GpuFrame>,
    last_frame_time: Duration,
    last_render_time: Duration,
    view_sync: ViewSyncTiming,
    paint_list: Duration,
    prepare: Duration,
    present: Duration,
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
    ///
    /// 仅在编译了 `gpu` feature 时存在；无 GPU 后端的构建没有该访问器。
    #[cfg(feature = "gpu")]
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

    /// View synchronization time, including any updates before redraw entry.
    #[must_use]
    pub const fn view_sync(self) -> ViewSyncTiming {
        self.view_sync
    }

    /// Time collecting the paint list before renderer entry.
    #[must_use]
    pub const fn paint_list(self) -> Duration {
        self.paint_list
    }

    /// CPU time preparing GPU resources or rasterizing the software framebuffer.
    #[must_use]
    pub const fn prepare(self) -> Duration {
        self.prepare
    }

    /// CPU time acquiring and presenting buffers; excludes GPU execution.
    #[must_use]
    pub const fn present(self) -> Duration {
        self.present
    }

    pub(crate) fn set_view_sync(&mut self, timing: ViewSyncTiming) {
        self.view_sync = timing;
    }

    pub(crate) fn set_render_stages(
        &mut self,
        paint_list: Duration,
        prepare: Duration,
        present: Duration,
    ) {
        self.paint_list = paint_list;
        self.prepare = prepare;
        self.present = present;
    }

    #[cfg(feature = "gpu")]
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

    /// 无 GPU 后端时的记录入口：只累加帧数，不涉及 GPU 提交。
    #[cfg(not(feature = "gpu"))]
    pub(crate) fn record(&mut self, _gpu: Option<()>, frame_time: Duration, render_time: Duration) {
        debug_assert!(render_time <= frame_time);
        self.last_frame_time = frame_time;
        self.last_render_time = render_time;
        self.frames = self.frames.saturating_add(1);
    }
}

#[cfg(test)]
#[path = "stats_tests.rs"]
mod tests;
