//! Renderer selection defaults and preservation of underlying failure causes.
//!
//! GPU 相关用例只在编译了 `gpu` feature 时存在：没有 wgpu 的构建里
//! `apex::render::GpuError` 根本不存在，而 UI / 帧缓冲错误路径与后端无关。

use apex::runtime::{Backend, RenderError, UiError};
use apex::software::FramebufferError;
use std::error::Error;

/// GPU 错误被保留为 `RenderError::Gpu` 的 source。
#[cfg(feature = "gpu")]
#[test]
fn presentation_errors_preserve_gpu_ui_and_framebuffer_causes() {
    assert_eq!(Backend::default(), Backend::Auto);
    for error in [
        RenderError::from(apex::render::GpuError::UnsupportedFormat),
        RenderError::from(UiError::EffectBudget),
        RenderError::from(FramebufferError::Scale(0.0)),
    ] {
        assert!(error.source().is_some());
    }
}

/// 无 GPU 后端的构建同样要保留 UI 与帧缓冲错误的 source 链。
#[cfg(not(feature = "gpu"))]
#[test]
fn presentation_errors_preserve_ui_and_framebuffer_causes() {
    assert_eq!(Backend::default(), Backend::Auto);
    for error in [
        RenderError::from(UiError::EffectBudget),
        RenderError::from(FramebufferError::Scale(0.0)),
    ] {
        assert!(error.source().is_some());
    }
}

#[test]
fn buffer_length_error_reports_both_extents() {
    let error = RenderError::BufferLength {
        actual: 3,
        expected: 4,
    };
    assert!(error.to_string().contains("3 pixels, expected 4"));
    assert!(error.source().is_none());
}
