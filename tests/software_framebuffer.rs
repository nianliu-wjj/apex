//! Software framebuffer behavior without a display.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize};
use apex_render::software::{Framebuffer, FramebufferError};

#[test]
fn zero_and_failed_resizes_keep_consistent_extent_and_storage() -> Result<(), FramebufferError> {
    let mut frame = Framebuffer::default();
    let size = PhysicalSize::new(3, 2);
    let color = Color::rgb(12, 34, 56);
    frame.clear(size, color)?;
    assert_eq!(frame.pixels(), &[0x000c_2238; 6]);
    assert!(matches!(
        frame.clear(PhysicalSize::new(u32::MAX, u32::MAX), color),
        Err(FramebufferError::Extent(_))
    ));
    assert_eq!(frame.size(), size);
    assert_eq!(frame.pixels(), &[0x000c_2238; 6]);
    frame.clear(PhysicalSize::default(), color)?;
    assert!(frame.pixels().is_empty());
    Ok(())
}
