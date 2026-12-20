//! Invalid draw dimensions/scales preserve the previous opaque framebuffer.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize};
use apex_base::scene::DamageTracker;
use apex_render::software::{Framebuffer, FramebufferError};

#[test]
fn rejected_draws_preserve_previous_pixels() -> Result<(), FramebufferError> {
    let mut framebuffer = Framebuffer::default();
    let size = PhysicalSize::new(2, 2);
    let color = Color::rgb(1, 2, 3);
    framebuffer.clear(size, color)?;
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::from_bits(1)] {
        assert!(matches!(
            framebuffer.draw(size, color, scale, &[]),
            Err(FramebufferError::Scale(_))
        ));
        assert!(matches!(
            framebuffer.draw_transparent(size, scale, &[]),
            Err(FramebufferError::Scale(_))
        ));
        assert_eq!(framebuffer.size(), size);
        assert_eq!(framebuffer.pixels(), &[0x010203; 4]);
    }
    let huge = PhysicalSize::new(u32::MAX, u32::MAX);
    assert!(matches!(
        framebuffer.clear(huge, color),
        Err(FramebufferError::Extent(_))
    ));
    assert!(matches!(
        framebuffer.draw_transparent(huge, 1.0, &[]),
        Err(FramebufferError::Extent(_))
    ));
    assert_eq!(framebuffer.pixels(), &[0x010203; 4]);
    let zero = PhysicalSize::new(0, 0);
    framebuffer.draw(zero, color, 1.0, &[])?;
    framebuffer.draw_damage(zero, color, 1.0, &[], &DamageTracker::default())?;
    assert!(framebuffer.pixels().is_empty());
    assert!(framebuffer.draw_transparent(zero, 1.0, &[])?.is_empty());
    Ok(())
}
