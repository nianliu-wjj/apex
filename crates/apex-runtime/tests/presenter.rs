//! Renderer selection defaults and preservation of underlying failure causes.

use apex_render::GpuError;
use apex_runtime::{Backend, RenderError, UiError};
use apex_software::FramebufferError;
use std::error::Error;

#[test]
fn presentation_errors_preserve_gpu_ui_and_framebuffer_causes() {
    assert_eq!(Backend::default(), Backend::Auto);
    for error in [
        RenderError::from(GpuError::UnsupportedFormat),
        RenderError::from(UiError::EffectBudget),
        RenderError::from(FramebufferError::Scale(0.0)),
    ] {
        assert!(error.source().is_some());
    }
    let error = RenderError::BufferLength {
        actual: 3,
        expected: 4,
    };
    assert!(error.to_string().contains("3 pixels, expected 4"));
    assert!(error.source().is_none());
}
