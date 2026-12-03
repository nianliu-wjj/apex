//! Software framebuffer behavior without a display.

use apex_core::{Color, PhysicalSize};
use apex_software::{Framebuffer, FramebufferError};

#[test]
fn zero_and_failed_resizes_keep_consistent_extent_and_storage() -> Result<(), FramebufferError> {
    let mut frame = Framebuffer::default();
    let size = PhysicalSize {
        width: 3,
        height: 2,
    };
    let color = Color {
        red: 12,
        green: 34,
        blue: 56,
    };
    frame.clear(size, color)?;
    assert_eq!(frame.pixels(), &[0x000c_2238; 6]);
    assert!(matches!(
        frame.clear(
            PhysicalSize {
                width: u32::MAX,
                height: u32::MAX
            },
            color
        ),
        Err(FramebufferError::Extent(_))
    ));
    assert_eq!(frame.size(), size);
    assert_eq!(frame.pixels(), &[0x000c_2238; 6]);
    frame.clear(PhysicalSize::default(), color)?;
    assert!(frame.pixels().is_empty());
    Ok(())
}
