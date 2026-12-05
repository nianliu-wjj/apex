//! GPU device-loss recovery state machine (`docs/APEX.md` §5A.7) and surface presentation options
//! supporting transparent premultiplied surfaces and unthrottled high-refresh (immediate or mailbox when supported) modes.

/// Composite alpha mode requested for a wgpu presentation surface.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceAlphaMode {
    /// Standard opaque window background.
    #[default]
    Opaque,
    /// Premultiplied transparent window background (for frameless/notch/HUD surfaces).
    Premultiplied,
}

/// Configuration controlling presentation alpha mode and vsync throttling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceOptions {
    alpha: SurfaceAlphaMode,
    vsync: bool,
}

impl Default for SurfaceOptions {
    fn default() -> Self {
        Self {
            alpha: SurfaceAlphaMode::Opaque,
            vsync: true,
        }
    }
}

impl SurfaceOptions {
    /// Selects opaque or premultiplied transparent compositing.
    #[must_use]
    pub const fn with_alpha(mut self, alpha: SurfaceAlphaMode) -> Self {
        self.alpha = alpha;
        self
    }

    /// Enables (`Fifo`) or disables (immediate or mailbox when supported) vertical sync for 120–180 Hz rendering.
    #[must_use]
    pub const fn with_vsync(mut self, vsync: bool) -> Self {
        self.vsync = vsync;
        self
    }

    /// Configured composite alpha mode.
    #[must_use]
    pub const fn alpha(self) -> SurfaceAlphaMode {
        self.alpha
    }

    /// Whether vertical sync (`PresentMode::Fifo`) is enabled.
    #[must_use]
    pub const fn vsync(self) -> bool {
        self.vsync
    }
}

/// Lifecycle state of the graphics device (`Active -> Lost -> Recovering -> SoftwareFallback`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GpuRecoveryState {
    /// Graphics device and surface are healthy.
    #[default]
    Active,
    /// Device loss observed; all further GPU submissions must halt immediately.
    Lost,
    /// Rebuilding adapter, device, surface, pipelines, and texture residency.
    Recovering,
    /// Recovery failed; frame presentation degraded cleanly to the CPU software backend.
    SoftwareFallback,
}

/// Explicit state machine managing GPU device-loss recovery and software degradation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GpuRecoveryMachine {
    state: GpuRecoveryState,
    recovery_attempts: u32,
}

impl GpuRecoveryMachine {
    /// Initializes the machine in [`GpuRecoveryState::Active`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: GpuRecoveryState::Active,
            recovery_attempts: 0,
        }
    }

    /// Current GPU lifecycle state.
    #[must_use]
    pub const fn state(self) -> GpuRecoveryState {
        self.state
    }

    /// Total number of recovery attempts initiated since startup.
    #[must_use]
    pub const fn recovery_attempts(self) -> u32 {
        self.recovery_attempts
    }

    /// Records a device-lost notification.
    pub fn on_device_lost(&mut self) {
        self.state = GpuRecoveryState::Lost;
    }

    /// Enters recovery mode and increments the attempt counter.
    pub fn begin_recovery(&mut self) {
        self.state = GpuRecoveryState::Recovering;
        self.recovery_attempts = self.recovery_attempts.saturating_add(1);
    }

    /// Marks recovery succeeded and restores [`GpuRecoveryState::Active`].
    pub fn on_recovered(&mut self) {
        self.state = GpuRecoveryState::Active;
    }

    /// Marks recovery failed and degrades cleanly to [`GpuRecoveryState::SoftwareFallback`].
    pub fn on_recovery_failed(&mut self) {
        self.state = GpuRecoveryState::SoftwareFallback;
    }

    /// Promotes back to [`GpuRecoveryState::Active`] after a later GPU retry succeeds.
    pub fn on_retry_success(&mut self) {
        self.state = GpuRecoveryState::Active;
    }
}
