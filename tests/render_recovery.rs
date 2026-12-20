//! Device loss, repeated recovery and presentation options.

extern crate apex as apex_render;
use apex_render::render::{GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions};

#[test]
fn recovery_counts_attempts_and_supports_success_failure_and_later_retry() {
    let mut machine = GpuRecoveryMachine::new();
    assert_eq!(machine, GpuRecoveryMachine::default());
    assert_eq!(machine.state(), GpuRecoveryState::Active);
    assert_eq!(machine.recovery_attempts(), 0);
    machine.on_device_lost();
    assert_eq!(machine.state(), GpuRecoveryState::Lost);
    machine.begin_recovery();
    assert_eq!(machine.state(), GpuRecoveryState::Recovering);
    assert_eq!(machine.recovery_attempts(), 1);
    machine.on_recovered();
    assert_eq!(machine.state(), GpuRecoveryState::Active);
    machine.on_device_lost();
    machine.begin_recovery();
    machine.on_recovery_failed();
    assert_eq!(machine.state(), GpuRecoveryState::SoftwareFallback);
    machine.on_retry_success();
    assert_eq!(machine.state(), GpuRecoveryState::Active);
    assert_eq!(machine.recovery_attempts(), 2);
}

#[test]
fn surface_options_preserve_independent_alpha_and_vsync_settings() {
    let defaults = SurfaceOptions::default();
    assert_eq!(defaults.alpha(), SurfaceAlphaMode::Opaque);
    assert!(defaults.vsync());
    let transparent = defaults
        .with_alpha(SurfaceAlphaMode::Premultiplied)
        .with_vsync(false);
    assert_eq!(transparent.alpha(), SurfaceAlphaMode::Premultiplied);
    assert!(!transparent.vsync());
    assert_eq!(
        transparent
            .with_alpha(SurfaceAlphaMode::Opaque)
            .with_vsync(true),
        defaults
    );
}
